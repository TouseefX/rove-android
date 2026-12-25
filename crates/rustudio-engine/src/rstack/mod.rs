//! rstack — the seams of the rove-android × r-engine / r-interface hybrid client.
//!
//! This module makes the converged design in `docs/DESIGN-rstack-hybrid.md`
//! concrete and machine-checked. It encodes the cross-cutting contracts that
//! the rest of the integration must obey, as real Rust types with tests, *before*
//! any r-engine / r-interface code is vendored in:
//!
//! * the thread-boundary rule (§4.3): every value that crosses a thread
//!   boundary is owned, plain data — `Send`, never `Rc` or
//!   `Str(Rc<[u8]>)` (the journal types enforcing it live in the
//!   `rustudio-bridge` crate, their §4.0 owner);
//! * the single-owner-per-behaviour rule (§4.0): a checked registry mapping
//!   every behaviour to exactly one owning component;
//! * the signed-in-session security boundary (§4.5): identity/capability
//!   separation with per-instance host-call allowlists and the negative
//!   isolation tests that must pass as part of the port;
//! * the physics return path and solver selection (D4, §4.1);
//! * the `RunContext::Client` + `ClientProfile` bootstrap and the `Msg`
//!   vocabulary of the rove→r-engine bridge (D1, D2, §4.2);
//! * scene extraction (§4.2): the version-keyed pull contract, re-exported
//!   from `rustudio-scene-frame` (shared with the Spike B host).
//! * the rove→`Msg` bridge translator (§7 step 4, D2) lives with the
//!   journals in the `rustudio-bridge` crate.
//!
//! It depends only on `std`, `serde` and `log`, so it adds nothing to the lock
//! and compiles under `--locked` before the external engines arrive.

#![warn(clippy::unwrap_used)]
#![warn(missing_debug_implementations)]
#![warn(rust_2018_idioms)]
#![warn(missing_docs)]

pub mod bootstrap;
pub mod ownership;
pub mod physics;
pub mod scene;
pub mod security;

pub use bootstrap::{ClientProfile, ClientProfilePreset, Msg, OwnedValue, RunContext};
pub use ownership::{Behaviour, Owner, OwnerRegistry};
pub use physics::{
    frame_order, DirtySet, FramePhase, PhysicsReturnPath, PhysicsWorld, Solver, SolverChoice,
    SolverSource, WriteBack,
};
pub use scene::{extract_scene, DomView, SceneDelta, SceneExtractor, SceneFrame};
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

// Compile-time enforcement of the §4.3 boundary rule for the id types that
// cross threads as owned plain data. (The journal types themselves live in
// rustudio-bridge, their §4.0 owner.)
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<EngineInstanceId>();
    assert_send::<InstanceId>();
};

#[cfg(test)]
mod tests {
    use super::*;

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
