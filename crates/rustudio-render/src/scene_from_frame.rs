//! Scene extraction (§4.2), step two: a [`SceneFrame`] becomes the
//! `Document` the renderer's existing traversal consumes.
//!
//! The extraction contract (`rustudio-scene-frame`) pulls owned snapshots
//! from the r-engine DOM; this module is the first consumer-side adapter on
//! the load-bearing path: it rebuilds the frame as an `rbx_dom_weak` tree
//! under a `Game` DataModel root — the shape `Document::from_play_dom`
//! wraps — so `scene::part_draw` / `Scene::sync` draw r-engine frames
//! without knowing where they came from. Per-frame incremental application
//! (rebuilding only the delta's nodes into a retained document) is the
//! follow-up; a full rebuild per extraction is the correctness baseline
//! this step proves.
//!
//! Property semantics: each node's `CFrame` property carries its extracted
//! *world* frame. For BaseParts that is exactly the stored form a place
//! file holds (r-engine's `world_cframe` reads the stored CFrame), and
//! `xform_of` reads the stored property directly — no parent composition
//! to double-apply. Attachment/Bone local frames are not representable
//! this way yet: they ride `transformed_cframe` in the frame and enter
//! the document when skinning/effects retarget reads them.

use std::collections::HashSet;

use rbx_dom_weak::types::{CFrame as RbxCFrame, Color3, Matrix3, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rustudio_core::doc::Document;
use rustudio_scene_frame::{ExtractedNode, SceneFrame};

/// Builds the play `Document` for one extracted frame: a `Game` root whose
/// child is the frame's root subtree (the Workspace in a client).
///
/// Nodes unreachable from `frame.root` (orphans, or a subtree the walk
/// pruned as a cycle) are dropped rather than guessed at. A frame whose
/// root id is absent yields the bare `Game` root.
pub fn document_from_frame(frame: &SceneFrame) -> Document {
    let mut game = InstanceBuilder::new("DataModel").with_name("Game");
    if let Some(root) = frame.node(frame.root) {
        let mut visited: HashSet<u64> = HashSet::new();
        game = game.with_child(build_subtree(frame, root, &mut visited));
    }
    Document::from_play_dom(WeakDom::new(game), "scene-frame".into())
}

fn build_subtree(
    frame: &SceneFrame,
    node: &ExtractedNode,
    visited: &mut HashSet<u64>,
) -> InstanceBuilder {
    let mut builder = InstanceBuilder::new(node.class.as_str())
        .with_name(node.name.as_str())
        .with_property("CFrame", cframe_variant(node.world_cframe));
    if let Some(size) = node.size {
        builder = builder.with_property("Size", Vector3::new(size[0], size[1], size[2]));
    }
    if let Some(color) = node.color {
        builder = builder.with_property(
            "Color",
            rbx_dom_weak::types::Variant::Color3(Color3::new(color[0], color[1], color[2])),
        );
    }
    if let Some(transparency) = node.transparency {
        builder =
            builder.with_property("Transparency", rbx_dom_weak::types::Variant::Float32(transparency));
    }
    if let Some(anchored) = node.anchored {
        builder = builder.with_property("Anchored", rbx_dom_weak::types::Variant::Bool(anchored));
    }
    if visited.insert(node.id) {
        for child_id in frame.children_of(node.id) {
            if let Some(child) = frame.node(child_id) {
                builder = builder.with_child(build_subtree(frame, child, visited));
            }
        }
    }
    builder
}

/// The frame's row-major 3×4 (`position, R00..R22`) as an rbx CFrame:
/// `Matrix3::new` takes the three rotation rows.
fn cframe_variant(cf: [f32; 12]) -> rbx_dom_weak::types::Variant {
    rbx_dom_weak::types::Variant::CFrame(RbxCFrame::new(
        Vector3::new(cf[0], cf[1], cf[2]),
        Matrix3::new(
            Vector3::new(cf[3], cf[4], cf[5]),
            Vector3::new(cf[6], cf[7], cf[8]),
            Vector3::new(cf[9], cf[10], cf[11]),
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use rustudio_scene_frame::{NodeVersions, SceneVersions};

    fn fixture() -> SceneFrame {
        let node = |id: u64,
                    parent: Option<u64>,
                    class: &str,
                    name: &str,
                    cframe: [f32; 12]| ExtractedNode {
            id,
            parent,
            class: class.to_owned(),
            name: name.to_owned(),
            versions: NodeVersions {
                version: 1,
                child_version: 0,
            },
            world_cframe: cframe,
            transformed_cframe: None,
            size: None,
            color: None,
            transparency: None,
            anchored: None,
        };
        let identity = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let mut base = node(
            3,
            Some(2),
            "Part",
            "Base",
            // Position (1,2,3), Ry(90°) rows [0,0,1] / [0,1,0] / [-1,0,0].
            [1.0, 2.0, 3.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0],
        );
        base.size = Some([4.0, 1.0, 2.0]);
        base.color = Some([1.0, 0.502, 0.0]);
        base.transparency = Some(0.25);
        base.anchored = Some(true);
        SceneFrame {
            versions: SceneVersions::default(),
            root: 1,
            nodes: vec![
                node(1, None, "Workspace", "Workspace", identity),
                node(2, Some(1), "Folder", "Golden", identity),
                base,
            ],
        }
    }

    #[test]
    fn frame_becomes_a_drawable_document() {
        let doc = document_from_frame(&fixture());
        let ws = doc.workspace().expect("workspace child of Game");
        let folder = doc
            .find_child_named(ws, "Golden")
            .expect("folder converted");
        let base_ref = doc
            .find_child_named(folder, "Base")
            .expect("part converted");
        let inst = doc.dom.get_by_ref(base_ref).expect("part instance");

        // The incumbent transcendental consumer: part_draw reads the same
        // Size/Color/Transparency/CFrame properties a place file carries.
        let part = crate::scene::part_draw(&doc, inst).expect("part draws");
        assert_eq!(part.size, Vec3::new(4.0, 1.0, 2.0));
        assert_eq!(part.xf.pos, Vec3::new(1.0, 2.0, 3.0));
        // Ry(90°) maps +X to -Z: the rotation rows survived the conversion.
        let rotated = part.xf.rot * Vec3::X;
        assert!((rotated.z + 1.0).abs() < 0.001 && rotated.x.abs() < 0.001);
        // 0.25 transparency: alpha 0.75 in the draw.
        assert!((part.draw.alpha - 0.75).abs() < 0.001);
    }

    #[test]
    fn missing_root_and_cycle_frames_still_convert() {
        // Root absent: bare Game, no panic.
        let empty = SceneFrame {
            versions: SceneVersions::default(),
            root: 99,
            nodes: vec![],
        };
        let doc = document_from_frame(&empty);
        assert!(doc.workspace().is_none());

        // A parent cycle in the frame (Folder <-> Base, walked from the
        // Folder): the visited guard prunes the repeat instead of
        // recursing forever, leaving Folder > Base > (pruned).
        let mut cyclic = fixture();
        cyclic.root = 2;
        cyclic.nodes[1].parent = Some(3);
        let doc = document_from_frame(&cyclic);
        let root = doc.dom.get_by_ref(doc.dom.root_ref()).expect("game root");
        assert_eq!(root.children().len(), 1, "cyclic walk pruned to one subtree");
        let folder = doc
            .find_child_named(doc.dom.root_ref(), "Golden")
            .expect("cycle root converted");
        assert!(doc.find_child_named(folder, "Base").is_some());
    }
}
