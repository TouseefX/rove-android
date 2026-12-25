//! Scene extraction (§4.2): the pull-based, version-keyed frame snapshot the
//! renderer consumes instead of a recorder delta journal.
//!
//! The contract itself — [`SceneFrame`] / [`ExtractedNode`] owned snapshots,
//! the [`DomView`] read seam, and the [`SceneExtractor`] pull logic keyed on
//! the DOM's pub change versions — lives in the `rustudio-scene-frame` crate:
//! it is the one consumer both this workspace and the Spike B host (nested
//! workspace, real r-engine) must share without dragging the fork's Luau
//! stack into the spike's graph. This module re-exports it under `rstack` so
//! the design's contracts stay discoverable from one place, and holds the
//! hybrid-side notes:
//!
//! * transforms come from r-engine's pub `world_cframe` /
//!   `transformed_world_cframe` (§4.1's sync-out reads the same paths);
//! * the spike host's `EngineDomView` is the first real `DomView`;
//! * rustudio-render's traversal retarget (§4.2 step two) consumes
//!   `SceneFrame`s — its current `Document` traversal stays the incumbent
//!   until that retarget lands.

pub use rustudio_scene_frame::{
    extract_scene, DomView, ExtractedNode, NodeVersions, SceneDelta, SceneExtractor, SceneFrame,
    SceneVersions,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reexported_frame_types_are_owned_plain_data() {
        // §4.3: a scene frame crosses the engine/render thread boundary, so
        // it must be Send — the compile-time assert mirrors rstack's ids.
        const fn assert_send<T: Send>() {}
        assert_send::<SceneFrame>();
        assert_send::<ExtractedNode>();
        assert_send::<SceneDelta>();
    }
}
