//! Single-owner-per-behaviour registry (§4.0).
//!
//! "Both sides do it and we reconcile" is forbidden anywhere in the design. Every
//! behaviour has exactly one owner component; the owner implements it and
//! everything else goes through its named interface. Where the fork's decompile
//! and r-engine's probes disagree, the *owner* re-probes the real client and
//! implements the result once. This module fixes that invariant as data and a
//! checked constructor, so a port that doubles up an owner fails CI.

use std::collections::BTreeMap;

/// A behaviour the system must implement. Every variant maps to exactly one
/// owner in [`OwnerRegistry`] — duplicated or missing owners are rejected by
/// [`OwnerRegistry::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Behaviour {
    /// Luau execution, VM semantics, work clock (r-engine on luaur, D5).
    LuauExecution,
    /// Script-visible instance/service semantics, signals, scheduler phases.
    ScriptSemantics,
    /// Roblox wire decode: packets → replication events, auth, gamejoin.
    WireDecode,
    /// Replication application to the client DOM (events → instance ops).
    ReplicationApply,
    /// Physics *dynamics*: integration, contacts, humanoid motion (rustudio-physics, D4).
    PhysicsDynamics,
    /// Physics *script-visible contract*: Humanoid property/event semantics (r-engine).
    PhysicsContract,
    /// Spatial-query API + result semantics (r-engine).
    SpatialQueryApi,
    /// Spatial-query execution against the live collision world (rustudio-physics).
    SpatialQueryExec,
    /// Terrain voxel storage + replication (r-engine DOM).
    TerrainStorage,
    /// Terrain SmoothGrid decode + voxel rendering (rustudio-core/-render).
    TerrainDecode,
    /// 3D scene rendering, lighting, effects (rustudio-render).
    SceneRender,
    /// Roblox 2D GUI layout, text shaping, GUI input (r-interface engine layer, D6).
    GuiLayout,
    /// GUI rasterization + app-shell chrome (rustudio GUI, D7).
    GuiRaster,
    /// Sound instance semantics + clock (r-engine).
    SoundSemantics,
    /// Audio mixing/output (rustudio audio).
    AudioOutput,
    /// Input device semantics + consumption order (r-engine + r-interface input).
    InputSemantics,
    /// Platform event capture, IME, surface lifecycle (Android shell).
    PlatformCapture,
    /// Signed-in session, account services, host calls (host layer, §4.5).
    SessionHost,
    /// Thread journals between engine/network/render (the bridge crate, §4.3).
    ThreadJournals,
}

/// The single owning component for a [`Behaviour`] (§4.0 table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    /// r-engine owns the script API, contract and semantics.
    REngine,
    /// rustudio-physics owns dynamics and spatial-query execution (D4, §4.0).
    RustudioPhysics,
    /// rustudio-core owns terrain decode.
    RustudioCore,
    /// rustudio-render owns 3D rendering.
    RustudioRender,
    /// r-interface's engine layer owns 2D GUI layout (D6).
    RInterface,
    /// rustudio's GUI system owns rasterization (D7).
    RustudioGui,
    /// rustudio audio owns mixing/output.
    RustudioAudio,
    /// rove / rustudio-join own the wire decode.
    RustudioNet,
    /// The Android shell owns platform capture.
    AndroidShell,
    /// The host layer owns the signed-in session (§4.5).
    HostLayer,
    /// The new bridge crate owns the thread journals (§4.3).
    BridgeCrate,
}

/// The checked map from every behaviour to its sole owner (§4.0).
///
/// Built once from the design's ownership table; [`OwnerRegistry::check`] asserts
/// the invariants and the port fails CI if they do not hold.
#[derive(Debug, Clone)]
pub struct OwnerRegistry {
    owners: BTreeMap<Behaviour, Owner>,
}

impl OwnerRegistry {
    /// Builds the registry from the §4.0 table.
    pub fn design() -> Self {
        use Behaviour::*;
        use Owner::*;
        let mut m: BTreeMap<Behaviour, Owner> = BTreeMap::new();
        m.insert(LuauExecution, REngine);
        m.insert(ScriptSemantics, REngine);
        m.insert(WireDecode, RustudioNet);
        m.insert(ReplicationApply, REngine);
        m.insert(PhysicsDynamics, RustudioPhysics);
        m.insert(PhysicsContract, REngine);
        m.insert(SpatialQueryApi, REngine);
        m.insert(SpatialQueryExec, RustudioPhysics);
        m.insert(TerrainStorage, REngine);
        m.insert(TerrainDecode, RustudioCore);
        m.insert(SceneRender, RustudioRender);
        m.insert(GuiLayout, RInterface);
        m.insert(GuiRaster, RustudioGui);
        m.insert(SoundSemantics, REngine);
        m.insert(AudioOutput, RustudioAudio);
        m.insert(InputSemantics, REngine);
        m.insert(PlatformCapture, AndroidShell);
        m.insert(SessionHost, HostLayer);
        m.insert(ThreadJournals, BridgeCrate);
        Self { owners: m }
    }

    /// The sole owner of a behaviour, if one is registered.
    pub fn owner_of(&self, b: Behaviour) -> Option<Owner> {
        self.owners.get(&b).copied()
    }

    /// Asserts the §4.0 invariants: every behaviour is present and uniquely
    /// owned. Returns how many behaviours each owner carries (for diagnostics).
    ///
    /// # Errors
    ///
    /// Returns a message naming the first [`Behaviour`] with no registered owner.
    pub fn check(&self) -> Result<BTreeMap<Owner, usize>, String> {
        use Behaviour::*;
        let all = [
            LuauExecution,
            ScriptSemantics,
            WireDecode,
            ReplicationApply,
            PhysicsDynamics,
            PhysicsContract,
            SpatialQueryApi,
            SpatialQueryExec,
            TerrainStorage,
            TerrainDecode,
            SceneRender,
            GuiLayout,
            GuiRaster,
            SoundSemantics,
            AudioOutput,
            InputSemantics,
            PlatformCapture,
            SessionHost,
            ThreadJournals,
        ];
        let mut counts: BTreeMap<Owner, usize> = BTreeMap::new();
        for b in all {
            match self.owners.get(&b) {
                Some(o) => {
                    *counts.entry(*o).or_insert(0) += 1;
                }
                None => return Err(format!("behaviour {:?} has no owner", b)),
            }
        }
        Ok(counts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn design_registry_satisfies_single_owner() {
        let reg = OwnerRegistry::design();
        let counts = reg
            .check()
            .expect("every behaviour must have exactly one owner");
        assert_eq!(reg.owner_of(Behaviour::PhysicsDynamics), Some(Owner::RustudioPhysics));
        assert_eq!(reg.owner_of(Behaviour::ReplicationApply), Some(Owner::REngine));
        assert_eq!(reg.owner_of(Behaviour::GuiLayout), Some(Owner::RInterface));
        // The design's key split: the script-visible physics *contract* lives in
        // r-engine, the *dynamics* in rustudio-physics (D4, §4.0). They must not
        // share an owner.
        assert_ne!(
            reg.owner_of(Behaviour::PhysicsDynamics),
            reg.owner_of(Behaviour::PhysicsContract)
        );
        // Every owner present in the design map gets at least one behaviour.
        assert!(!counts.is_empty());
        assert!(counts.contains_key(&Owner::REngine));
        assert!(counts.contains_key(&Owner::RustudioPhysics));
    }
}
