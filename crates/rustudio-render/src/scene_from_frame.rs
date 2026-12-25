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

use std::collections::{HashMap, HashSet};

use rbx_dom_weak::types::{CFrame as RbxCFrame, Color3, Matrix3, Ref, Variant, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rustudio_core::doc::Document;
use rustudio_scene_frame::{ExtractedNode, SceneDelta, SceneFrame};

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
    let mut builder = node_builder(node);
    if visited.insert(node.id) {
        for child_id in frame.children_of(node.id) {
            if let Some(child) = frame.node(child_id) {
                builder = builder.with_child(build_subtree(frame, child, visited));
            }
        }
    }
    builder
}

/// One node's builder without children: class, name and the properties the
/// frame carries. `build_subtree` stacks these into a tree; `RetainedScene`
/// inserts them one at a time so each insert captures its `Ref`.
fn node_builder(node: &ExtractedNode) -> InstanceBuilder {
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

/// A play `Document` retained across extractions and updated in place from
/// each frame + delta, so the renderer's mark-driven `Scene::sync` sees
/// real document changes instead of a rebuilt tree every frame.
///
/// Update rules (`apply`):
/// * `delta.removed` ids leave the document first;
/// * nodes are then walked in frame (DFS) order — parents always precede
///   children, so inserts/reparents find their parent `Ref` ready;
/// * new ids insert single-node subtrees; known ids update in place
///   (properties via `set_prop_live` for delta-changed nodes only);
/// * rename and reparent are driven by a parent/name scan against the
///   retained tree, *not* by the version delta: a reparent need not bump
///   the moved node's own versions (its parents' `child_version` does),
///   so trusting the delta alone would strand moved nodes under their
///   old parent. The scan is integer compares over the frame — cheap
///   next to the walk the extractor already did;
/// * a class mismatch under a known id (impossible for a real instance,
///   defensive only) replaces the subtree.
///
/// Structural edits go through `Document`'s marking APIs, which is what
/// `Scene::sync`'s change journal reads. They also record undo entries;
/// a live-replica document kind (no undo, freed removals) is the
/// production follow-up once this path drives a real viewport.
pub struct RetainedScene {
    doc: Document,
    refs: HashMap<u64, Ref>,
    parents: HashMap<u64, Option<u64>>,
}

impl RetainedScene {
    /// Builds the retained document from `frame` (the full-rebuild baseline
    /// of [`document_from_frame`]) and indexes its refs by frame id.
    pub fn new(frame: &SceneFrame) -> Self {
        let doc = document_from_frame(frame);
        let mut refs: HashMap<u64, Ref> = HashMap::new();
        if frame.node(frame.root).is_some() {
            // The converter inserts in frame DFS order; collecting the
            // document's refs in the same order zips ids to instances.
            let root_ref = doc.dom.root_ref();
            let mut order: Vec<Ref> = Vec::with_capacity(frame.nodes.len());
            let mut stack: Vec<Ref> = doc
                .dom
                .get_by_ref(root_ref)
                .map(|root| {
                    root.children()
                        .iter()
                        .rev()
                        .copied()
                        .collect::<Vec<Ref>>()
                })
                .unwrap_or_default();
            while let Some(r) = stack.pop() {
                order.push(r);
                if let Some(inst) = doc.dom.get_by_ref(r) {
                    for child in inst.children().iter().rev() {
                        stack.push(*child);
                    }
                }
            }
            for (node, r) in frame.nodes.iter().zip(order) {
                refs.insert(node.id, r);
            }
        }
        let parents = frame.nodes.iter().map(|n| (n.id, n.parent)).collect();
        Self { doc, refs, parents }
    }

    /// The retained document (draw it with `Scene::sync`).
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// Mutable access for `Scene::sync(&mut doc)` call sites.
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.doc
    }

    /// The document `Ref` a frame id currently maps to, if retained.
    pub fn ref_of(&self, frame_id: u64) -> Option<Ref> {
        self.refs.get(&frame_id).copied()
    }

    /// Applies one extracted `frame` and its `delta` (against the frame
    /// this retained scene last applied) to the retained document.
    pub fn apply(&mut self, frame: &SceneFrame, delta: &SceneDelta) {
        if !delta.removed.is_empty() {
            let refs: Vec<Ref> = delta
                .removed
                .iter()
                .filter_map(|id| self.refs.get(id).copied())
                .collect();
            if !refs.is_empty() {
                self.doc.remove(&refs);
            }
            for id in &delta.removed {
                self.refs.remove(id);
                self.parents.remove(id);
            }
        }

        let changed: HashSet<u64> = delta.changed.iter().copied().collect();
        for node in &frame.nodes {
            let parent_ref = if node.id == frame.root {
                Some(self.doc.dom.root_ref())
            } else {
                node.parent.and_then(|p| self.refs.get(&p).copied())
            };
            let Some(parent_ref) = parent_ref else {
                continue;
            };
            match self.refs.get(&node.id).copied() {
                None => {
                    let r = self.doc.insert(parent_ref, node_builder(node));
                    self.refs.insert(node.id, r);
                }
                Some(r) => {
                    if !self
                        .doc
                        .class_of(r)
                        .is_some_and(|c| c.as_str() == node.class.as_str())
                    {
                        self.doc.remove(&[r]);
                        let fresh = self.doc.insert(parent_ref, node_builder(node));
                        self.refs.insert(node.id, fresh);
                    } else {
                        let renamed = self
                            .doc
                            .dom
                            .get_by_ref(r)
                            .is_some_and(|i| i.name.as_str() != node.name.as_str());
                        if renamed {
                            self.doc.rename(r, &node.name);
                        }
                        if node.id != frame.root
                            && self.parents.get(&node.id) != Some(&node.parent)
                        {
                            self.doc.reparent(&[r], parent_ref);
                        }
                        if changed.contains(&node.id) {
                            self.apply_props(r, node);
                        }
                    }
                }
            }
            self.parents.insert(node.id, node.parent);
        }
    }

    fn apply_props(&mut self, r: Ref, node: &ExtractedNode) {
        let ustr = rbx_dom_weak::ustr;
        self.doc
            .set_prop_live(r, ustr("CFrame"), cframe_variant(node.world_cframe));
        if let Some(size) = node.size {
            self.doc.set_prop_live(
                r,
                ustr("Size"),
                Variant::Vector3(Vector3::new(size[0], size[1], size[2])),
            );
        }
        if let Some(color) = node.color {
            self.doc.set_prop_live(
                r,
                ustr("Color"),
                Variant::Color3(Color3::new(color[0], color[1], color[2])),
            );
        }
        if let Some(transparency) = node.transparency {
            self.doc
                .set_prop_live(r, ustr("Transparency"), Variant::Float32(transparency));
        }
        if let Some(anchored) = node.anchored {
            self.doc
                .set_prop_live(r, ustr("Anchored"), Variant::Bool(anchored));
        }
    }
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

    #[test]
    fn retained_scene_applies_deltas_in_place() {
        let v1 = fixture();
        let mut retained = RetainedScene::new(&v1);
        let ws_ref = retained.ref_of(1).expect("workspace retained");
        let folder_ref = retained.ref_of(2).expect("folder retained");
        let base_ref = retained.ref_of(3).expect("base retained");

        // The retained document draws through the incumbent Scene sync.
        let mut scene = crate::scene::Scene::default();
        scene.sync(retained.document_mut());
        let part = scene.get(base_ref).expect("scene holds base");
        assert_eq!(part.xf.pos, Vec3::new(1.0, 2.0, 3.0));

        // v2: Base moves and fades, Folder renames, a Top part appears.
        // The delta names Base+Top only: the rename must come from the
        // parent/name scan, not the version delta.
        let mut v2 = fixture();
        v2.nodes[2].world_cframe[0] = 5.0;
        v2.nodes[2].transparency = Some(0.5);
        v2.nodes[1].name = "Golden2".to_owned();
        let mut top = v2.nodes[2].clone();
        top.id = 4;
        top.name = "Top".to_owned();
        top.world_cframe = [0.0, 9.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        top.size = Some([2.0, 2.0, 2.0]);
        top.transparency = Some(0.0);
        top.color = None;
        v2.nodes.push(top);
        let delta2 = SceneDelta {
            changed: vec![3, 4],
            removed: vec![],
        };
        retained.apply(&v2, &delta2);

        assert_eq!(
            retained.ref_of(3),
            Some(base_ref),
            "changed part updates in place, same Ref"
        );
        let top_ref = retained.ref_of(4).expect("top inserted");
        assert!(retained
            .document()
            .find_child_named(folder_ref, "Golden2")
            .is_none());
        assert!(retained
            .document()
            .find_child_named(ws_ref, "Golden2")
            .is_some());
        assert!(retained
            .document()
            .find_child_named(folder_ref, "Top")
            .is_some());

        // Marks flow: the same Scene sees the moved, faded part.
        scene.sync(retained.document_mut());
        let part = scene.get(base_ref).expect("scene still holds base");
        assert_eq!(part.xf.pos, Vec3::new(5.0, 2.0, 3.0));
        assert!((part.draw.alpha - 0.5).abs() < 0.001);
        assert!(scene.get(top_ref).is_some(), "scene picked up the insert");

        // v3: Base is destroyed; Top reparents to Workspace. The delta
        // carries the parents' child_version bumps but NOT Top's — the
        // reparent must be caught by the scan.
        let mut v3 = v2.clone();
        v3.nodes.retain(|n| n.id != 3);
        v3.nodes
            .iter_mut()
            .find(|n| n.id == 4)
            .expect("top")
            .parent = Some(1);
        let delta3 = SceneDelta {
            changed: vec![1, 2],
            removed: vec![3],
        };
        retained.apply(&v3, &delta3);

        assert_eq!(retained.ref_of(3), None, "destroyed id unmapped");
        assert!(retained
            .document()
            .find_child_named(folder_ref, "Base")
            .is_none());
        let top_ref_after = retained.ref_of(4).expect("top retained");
        assert_eq!(top_ref_after, top_ref, "reparent keeps the Ref");
        let top_parent = retained
            .document()
            .dom
            .get_by_ref(top_ref_after)
            .expect("top instance")
            .parent();
        assert_eq!(top_parent, ws_ref, "scan caught the reparent");

        scene.sync(retained.document_mut());
        assert!(scene.get(base_ref).is_none(), "scene dropped the destroyed part");
        assert!(scene.get(top_ref).is_some());
    }
}
