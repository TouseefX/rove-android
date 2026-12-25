//! Physics return path (D4, §4.1) and the scheduler phase ordering (§3).
//!
//! r-engine owns the physics *contract*; rustudio-physics owns the *dynamics* on
//! its rapier backend (D4). This module fixes the return-path contract the
//! bridge must obey: at `Phase::Simulation` the dirty set is synced out to the
//! world, the world is stepped, and the write-back is delivered to two audiences
//! — the DOM/engine state and the network — in the exact frame order r-engine's
//! scheduler owns.

use super::InstanceId;

/// Physics solver backend (D4, §4.1 / §5 D4).
///
/// `Rapier` is the hybrid's authoritative backend: Spike A reproduced Studio free
/// flight and impulse response within take-to-take variance on rapier, while the
/// default `Studio` port carries a sleep/wake bug (−2.4525 studs/s) and
/// `StudioNextGen` has no contact implementation at all (bodies fall through
/// geometry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Solver {
    /// The ported Studio solver (the fork's default; parity-CI only until fixed).
    Studio,
    /// The next-gen Studio solver (no contact implementation yet).
    StudioNextGen,
    /// rustudio-physics's rapier3d/parry3d backend — the hybrid's choice (D4).
    Rapier,
}

impl Solver {
    /// Parses the `RUSTUDIO_SOLVER` value. `None` or an unknown value maps to
    /// `None` so the caller falls back to the saved setting / hybrid default.
    pub fn from_env_str(s: Option<&str>) -> Option<Self> {
        match s?.trim().to_ascii_lowercase().as_str() {
            "studio" => Some(Self::Studio),
            "studio-nextgen" => Some(Self::StudioNextGen),
            "rapier" => Some(Self::Rapier),
            _ => None,
        }
    }
}

/// Where a solver choice came from, for diagnostics (D4: env → saved → default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolverSource {
    /// From the `RUSTUDIO_SOLVER` environment variable.
    Env,
    /// From the persisted `solver` setting.
    Saved,
    /// The hybrid's default (rapier) when nothing else applies.
    HybridDefault,
}

/// The resolved solver selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolverChoice {
    /// The chosen backend.
    pub solver: Solver,
    /// Where the choice came from.
    pub source: SolverSource,
}

impl SolverChoice {
    /// Resolves the backend the way the hybrid does (D4): an explicit
    /// `RUSTUDIO_SOLVER` wins, then the persisted `solver` setting, then the
    /// hybrid default (rapier).
    pub fn resolve(env: Option<&str>, saved: Option<Solver>) -> Self {
        if let Some(s) = Solver::from_env_str(env) {
            return Self {
                solver: s,
                source: SolverSource::Env,
            };
        }
        if let Some(s) = saved {
            return Self {
                solver: s,
                source: SolverSource::Saved,
            };
        }
        Self {
            solver: Solver::Rapier,
            source: SolverSource::HybridDefault,
        }
    }
}

/// Scheduler phase, in the exact frame order r-engine's scheduler owns (§3, §6).
///
/// The host only acts at the named points and never reorders them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePhase {
    /// Frame start: wait() resumptions → inbound journal drained → `Msg`
    /// constructed and `replicate::apply` runs here (before PreAnimation).
    ReceivePoint,
    /// The simulation step (early, before Heartbeat): sync-out → step → write-back.
    Simulation,
    /// Heartbeat: scripts observe post-physics state, as on a real client.
    Heartbeat,
    /// Host injects normalized input here (measured order: MouseEnter, InputBegan,
    /// GuiState, UIS.InputChanged before bindings).
    Input,
    /// Render-step bindings (RenderStepped).
    RenderStep,
    /// Tween bindings.
    Tween,
    /// RenderEvents bindings.
    RenderEvents,
    /// PreRender bindings.
    PreRender,
    /// Render.
    Render,
}

/// The canonical per-frame phase order (§3, steps 1–6). A static slice the host
/// walks in order; reordering it would diverge from the engine's measured order.
pub fn frame_order() -> &'static [FramePhase] {
    use FramePhase::*;
    &[
        ReceivePoint,
        Simulation,
        Heartbeat,
        Input,
        RenderStep,
        Tween,
        RenderEvents,
        PreRender,
        Render,
    ]
}

/// The instances a script write marked dirty this frame (§4.1 step 2). They are
/// synced out to the physics world at `Phase::Simulation`; they never step
/// physics directly.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirtySet {
    /// Instances whose physical state changed this frame.
    pub instances: Vec<InstanceId>,
}

impl DirtySet {
    /// Creates an empty dirty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `id` dirty.
    pub fn mark(&mut self, id: InstanceId) {
        self.instances.push(id);
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }

    /// Clears the set after a step.
    pub fn clear(&mut self) {
        self.instances.clear();
    }
}

/// Two-audience write-back from a physics step (§4.1 step 3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WriteBack {
    /// DOM/engine state: quiet transform sets, velocity bodies, humanoid state.
    pub dom_updates: Vec<InstanceId>,
    /// Network half: ownership poses → `Msg::Physics` → `outgoing(Side::Client)`.
    pub network_poses: Vec<InstanceId>,
}

/// The physics world handle (rapier-backed). Opaque here: the real crate owns the
/// solver; this module only fixes the *return-path contract* it must obey.
#[derive(Debug, Default)]
pub struct PhysicsWorld {
    /// The dirty set synced out before the step.
    pub dirty: DirtySet,
}

impl PhysicsWorld {
    /// Creates an empty world handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Syncs the dirty set DOM→world before stepping (§4.1 step 3).
    pub fn sync_out(&mut self, dirty: DirtySet) {
        self.dirty = dirty;
    }
}

/// The physics return path hook the hybrid installs at `Phase::Simulation` (§4.1).
///
/// Implemented by the bridge crate; default methods are no-ops so the contract
/// compiles before the engine lands. The doc comments are the order the host
/// relies on. All script-visible effects go through r-engine's own machinery
/// (per §4.0): this path only *reports* state and never fires script-visible
/// events itself.
pub trait PhysicsReturnPath {
    /// §4.1 step 1: at the receive point, inbound replication + ownership grants
    /// remap the world *before* this frame's simulation.
    fn receive_point(&mut self, _world: &mut PhysicsWorld) {}

    /// §4.1 step 3: sync-out → step → write-back (two audiences).
    fn simulation(&mut self, _world: &mut PhysicsWorld, _dt: f32) -> WriteBack {
        WriteBack::default()
    }

    /// §4.1 step 3: Heartbeat runs after, observing post-physics state.
    fn heartbeat(&mut self, _world: &mut PhysicsWorld) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_env_then_saved_then_default() {
        let env = SolverChoice::resolve(Some("rapier"), Some(Solver::Studio));
        assert_eq!(
            env,
            SolverChoice {
                solver: Solver::Rapier,
                source: SolverSource::Env
            }
        );

        let saved = SolverChoice::resolve(None, Some(Solver::StudioNextGen));
        assert_eq!(saved.solver, Solver::StudioNextGen);
        assert_eq!(saved.source, SolverSource::Saved);

        let def = SolverChoice::resolve(None, None);
        assert_eq!(def.solver, Solver::Rapier);
        assert_eq!(def.source, SolverSource::HybridDefault);
    }

    #[test]
    fn env_unknown_falls_through_to_saved() {
        let choice = SolverChoice::resolve(Some("bogus"), Some(Solver::Studio));
        assert_eq!(choice.solver, Solver::Studio);
        assert_eq!(choice.source, SolverSource::Saved);
    }

    #[test]
    fn frame_order_matches_design() {
        let order = frame_order();
        assert_eq!(order[0], FramePhase::ReceivePoint);
        assert_eq!(order[1], FramePhase::Simulation);
        assert_eq!(order[2], FramePhase::Heartbeat);
        assert_eq!(order[3], FramePhase::Input);
        assert_eq!(order.len(), 9);
    }

    #[test]
    fn dirty_set_and_writeback_flow() {
        let mut dirty = DirtySet::new();
        assert!(dirty.is_empty());
        dirty.mark(InstanceId(1));
        dirty.mark(InstanceId(2));
        let mut world = PhysicsWorld::new();
        world.sync_out(dirty);
        assert_eq!(world.dirty.instances.len(), 2);

        let wb = WriteBack {
            dom_updates: vec![InstanceId(1)],
            network_poses: vec![InstanceId(2)],
        };
        assert_eq!(wb.dom_updates.len(), 1);
        assert_eq!(wb.network_poses.len(), 1);
    }
}
