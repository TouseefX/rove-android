//! rstack — the seams of the rove-android × r-engine / r-interface hybrid client.
//!
//! This module makes the converged design in `docs/DESIGN-rstack-hybrid.md`
//! concrete and machine-checked. It encodes the cross-cutting contracts that
//! the rest of the integration must obey, as real Rust types with tests, *before*
//! any r-engine / r-interface code is vendored in:
//!
//! * the thread-boundary rule (§4.3): every value that crosses a thread
//!   boundary is owned, plain data — `Send`, never `Rc` or
//!   `Str(Rc<[u8]>)`;
//! * the single-owner-per-behaviour rule (§4.0): a checked registry mapping
//!   every behaviour to exactly one owning component;
//! * the signed-in-session security boundary (§4.5): identity/capability
//!   separation with per-instance host-call allowlists and the negative
//!   isolation tests that must pass as part of the port;
//! * the physics return path and solver selection (D4, §4.1);
//! * the `RunContext::Client` + `ClientProfile` bootstrap and the `Msg`
//!   vocabulary of the rove→r-engine bridge (D1, D2, §4.2).
//! * the rove→`Msg` bridge translator (§7 step 4, D2): rove journal
//!   records decoded, id-mapped, and translated to `Msg` under a per-frame
//!   budget (`bridge.rs`).
//!
//! It depends only on `std`, `serde` and `log`, so it adds nothing to the lock
//! and compiles under `--locked` before the external engines arrive.

#![warn(clippy::unwrap_used)]
#![warn(missing_debug_implementations)]
#![warn(rust_2018_idioms)]
#![warn(missing_docs)]

pub mod bootstrap;
pub mod bridge;
pub mod ownership;
pub mod physics;
pub mod security;

use std::fmt;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

pub use bootstrap::{ClientProfile, ClientProfilePreset, Msg, OwnedValue, RunContext};
pub use bridge::{
    decode, owned_value, translate, translate_batch, DecodedAction, Ids, TranslateError,
    TranslateStats, ROOT_ID,
};
pub use ownership::{Behaviour, Owner, OwnerRegistry};
pub use physics::{
    frame_order, DirtySet, FramePhase, PhysicsReturnPath, PhysicsWorld, Solver, SolverChoice,
    SolverSource, WriteBack,
};
pub use security::{
    exposes_session_secret, Capabilities, Capability, HostCall, HostCallAllowlist, Identity,
    RstackEngineInstance, SignedInSession,
};

/// Stable, owned identifier for a DataModel instance, shared across threads as
/// plain data. The hybrid runs the UniversalApp shell and a joined game in
/// *separate* engine instances (§4.5); this id is how isolation is enforced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct EngineInstanceId(pub u64);

/// Owned identifier for a replicated instance (part, folder, …) in a DataModel.
///
/// Carried across the network/journal boundary as owned data only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct InstanceId(pub u64);

/// A frame of owned, plain data crossing a thread boundary.
///
/// `T` must be `Send`: the design's boundary rule (§4.3) forbids `Rc` and
/// `Str(Rc<[u8]>)` — `Msg`/`Value` are `!Send` and are constructed only on the
/// engine thread, never on a network or render thread.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoundaryFrame<T> {
    /// Monotonic sequence number, so a consumer can detect drops/reordering.
    pub seq: u64,
    /// The owned payload. Never references engine-thread-local state.
    pub payload: T,
}

impl<T: Send> BoundaryFrame<T> {
    /// Builds a frame. The `T: Send` bound is the boundary rule (§4.3).
    pub fn new(seq: u64, payload: T) -> Self {
        Self { seq, payload }
    }
}

/// Why a journal operation could not complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalError {
    /// The other half was dropped.
    Closed,
    /// The journal was full and the frame was not enqueued (back-pressure).
    Full,
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JournalError::Closed => write!(f, "journal closed (other half dropped)"),
            JournalError::Full => write!(f, "journal full (frame dropped)"),
        }
    }
}

impl std::error::Error for JournalError {}

/// A bounded, journalled hand-off between two threads (§4.3).
///
/// One side holds the [`JournalSender`] half and pushes owned frames; the other
/// holds the [`JournalReceiver`] half and drains them. Back-pressure is bounded:
/// a full journal reports the drop via [`JournalError::Full`] instead of
/// stalling the engine frame — exactly the fork's journalling pattern the
/// bridge reuses (§7 step 4: bounded journal with a per-frame apply budget).
pub struct BoundedJournal<T> {
    tx: SyncSender<BoundaryFrame<T>>,
    rx: Receiver<BoundaryFrame<T>>,
    capacity: usize,
}

impl<T: Send> BoundedJournal<T> {
    /// Creates a journal that holds at most `capacity` frames.
    pub fn new(capacity: usize) -> Self {
        let (tx, rx) = sync_channel(capacity);
        Self { tx, rx, capacity }
    }

    /// The configured capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Splits into the push and drain halves for two different threads.
    pub fn split(self) -> (JournalSender<T>, JournalReceiver<T>) {
        (
            JournalSender {
                inner: self.tx,
                capacity: self.capacity,
            },
            JournalReceiver { inner: self.rx },
        )
    }
}

impl<T> fmt::Debug for BoundedJournal<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BoundedJournal")
            .field("capacity", &self.capacity)
            .finish_non_exhaustive()
    }
}

/// The push side of a [`BoundedJournal`].
pub struct JournalSender<T> {
    inner: SyncSender<BoundaryFrame<T>>,
    capacity: usize,
}

impl<T: Send> JournalSender<T> {
    /// Blocks until space is available. Callers must budget this so a full
    /// journal cannot stall a frame (§4.3 / §7 step 4).
    pub fn push(&self, frame: BoundaryFrame<T>) -> Result<(), JournalError> {
        self.inner.send(frame).map_err(|_| JournalError::Closed)
    }

    /// Non-blocking push; reports a drop instead of stalling.
    pub fn try_push(&self, frame: BoundaryFrame<T>) -> Result<(), JournalError> {
        self.inner.try_send(frame).map_err(|e| match e {
            std::sync::mpsc::TrySendError::Full(_) => JournalError::Full,
            std::sync::mpsc::TrySendError::Disconnected(_) => JournalError::Closed,
        })
    }

    /// The configured capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

impl<T> fmt::Debug for JournalSender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JournalSender")
            .field("capacity", &self.capacity)
            .finish()
    }
}

/// The drain side of a [`BoundedJournal`].
pub struct JournalReceiver<T> {
    inner: Receiver<BoundaryFrame<T>>,
}

impl<T: Send> JournalReceiver<T> {
    /// Blocks until the next frame is available.
    pub fn pop(&self) -> Result<BoundaryFrame<T>, JournalError> {
        self.inner.recv().map_err(|_| JournalError::Closed)
    }

    /// Non-blocking drain; `None` when empty.
    pub fn try_pop(&self) -> Option<BoundaryFrame<T>> {
        self.inner.try_recv().ok()
    }
}

impl<T> fmt::Debug for JournalReceiver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JournalReceiver").finish_non_exhaustive()
    }
}

// Compile-time enforcement of the §4.3 boundary rule: the boundary only ever
// carries `Send` (owned, plain) data, never `Rc` / `Str(Rc<[u8]>)`.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<BoundaryFrame<u64>>();
    assert_send::<EngineInstanceId>();
    assert_send::<InstanceId>();
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_round_trips_owned_frames() {
        let journal: BoundedJournal<u64> = BoundedJournal::new(2);
        let (tx, rx) = journal.split();
        assert_eq!(tx.capacity(), 2);
        tx.push(BoundaryFrame::new(0, 10)).expect("first frame fits");
        tx.push(BoundaryFrame::new(1, 20)).expect("second frame fits");
        // Third frame hits the bound: back-pressure reports a drop, never panics.
        assert_eq!(tx.try_push(BoundaryFrame::new(2, 30)), Err(JournalError::Full));
        assert_eq!(rx.pop().expect("frame 0").payload, 10);
        assert_eq!(rx.pop().expect("frame 1").payload, 20);
        assert_eq!(rx.try_pop(), None);
    }

    #[test]
    fn instance_ids_order_and_hash() {
        let a = EngineInstanceId(1);
        let b = EngineInstanceId(2);
        assert!(a < b);
        assert_ne!(a, b);
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(a);
        set.insert(b);
        assert_eq!(set.len(), 2);
    }
}
