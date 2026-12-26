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
//! Property semantics: each node's `CFrame` property carries the frame as
//! a place file stores it. For BaseParts that is the extracted *world*
//! frame (r-engine's `world_cframe` reads the stored CFrame), and
//! `xform_of` reads the stored property directly — no parent composition
//! to double-apply. Bones and Attachments store *local* frames instead:
//! the converter rebases them onto their hung frame (nearest Bone /
//! Attachment / BasePart / Model ancestor's world frame, r-engine's
//! `hung_from` walk) and puts the animated delta (`transformed_cframe`)
//! into the Bone's `Transform` property, which is what `skin.rs`
//! composes down the chain.
//!
//! Documents built here are live replicas (`set_live_replica`): scene
//! edits apply in place with no undo history and removals freed instead
//! of limboed, because the engine DOM — not an editor — owns the truth.

use std::collections::{HashMap, HashSet};

use rbx_dom_weak::types::{CFrame as RbxCFrame, Color3, Matrix3, Ref, Variant, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};
use glam::{Affine3A, Mat3, Vec3};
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
    let mut doc = Document::from_play_dom(WeakDom::new(game), "scene-frame".into());
    doc.set_live_replica(true);
    doc
}

fn build_subtree(
    frame: &SceneFrame,
    node: &ExtractedNode,
    visited: &mut HashSet<u64>,
) -> InstanceBuilder {
    let mut builder = node_builder(frame, node);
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
fn node_builder(frame: &SceneFrame, node: &ExtractedNode) -> InstanceBuilder {
    let (stored_cframe, stored_transform) = stored_frames(frame, node);
    let mut builder = InstanceBuilder::new(node.class.as_str())
        .with_name(node.name.as_str())
        .with_property("CFrame", cframe_variant(stored_cframe));
    if let Some(transform) = stored_transform {
        builder = builder.with_property("Transform", cframe_variant(transform));
    }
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

/// The `(CFrame, Transform)` property pair a node stores, rebased per the
/// module docs: world frames for everything except Bone/Attachment, whose
/// stored frames are local to their hung frame (and whose animated delta
/// becomes `Transform`).
fn stored_frames(frame: &SceneFrame, node: &ExtractedNode) -> ([f32; 12], Option<[f32; 12]>) {
    if node.class != "Bone" && node.class != "Attachment" {
        return (node.world_cframe, None);
    }
    let inv_hung = hung_frame(frame, node).inverse();
    let own = inv_hung * affine_of(node.world_cframe);
    let transform = node
        .transformed_cframe
        .map(|t| pack_affine(&(own.inverse() * (inv_hung * affine_of(t)))));
    (pack_affine(&own), transform)
}

/// The frame `node` hangs from: the nearest ancestor that is a Bone,
/// Attachment, BasePart or Model (r-engine's `hung_from` walk), at its
/// world frame — for a Bone ancestor, its transformed (animated) one.
/// No such ancestor (a Bone loose in a Folder) hangs from the identity.
fn hung_frame(frame: &SceneFrame, node: &ExtractedNode) -> Affine3A {
    let mut parent = node.parent;
    while let Some(pid) = parent {
        let Some(anc) = frame.node(pid) else { break };
        if anc.class == "Bone" {
            return affine_of(anc.transformed_cframe.unwrap_or(anc.world_cframe));
        }
        if anc.class == "Attachment"
            || anc.class == "Model"
            || rustudio_core::doc::is_a(&anc.class, "BasePart")
        {
            return affine_of(anc.world_cframe);
        }
        parent = anc.parent;
    }
    Affine3A::IDENTITY
}

/// Row-major 3×4 (`position, R00..R22`) as a glam affine.
fn affine_of(cf: [f32; 12]) -> Affine3A {
    Affine3A::from_mat3_translation(
        Mat3::from_cols(
            Vec3::new(cf[3], cf[6], cf[9]),
            Vec3::new(cf[4], cf[7], cf[10]),
            Vec3::new(cf[5], cf[8], cf[11]),
        ),
        Vec3::new(cf[0], cf[1], cf[2]),
    )
}

/// A glam affine back to row-major 3×4.
fn pack_affine(a: &Affine3A) -> [f32; 12] {
    let m = a.matrix3;
    let t = a.translation;
    [
        t.x,
        t.y,
        t.z,
        m.x_axis.x,
        m.y_axis.x,
        m.z_axis.x,
        m.x_axis.y,
        m.y_axis.y,
        m.z_axis.y,
        m.x_axis.z,
        m.y_axis.z,
        m.z_axis.z,
    ]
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
/// `Scene::sync`'s change journal reads. The document is a live replica
/// (see the module docs), so edits record no undo and removals are freed
/// rather than limboed.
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
                    let r = self.doc.insert(parent_ref, node_builder(frame, node));
                    self.refs.insert(node.id, r);
                }
                Some(r) => {
                    if !self
                        .doc
                        .class_of(r)
                        .is_some_and(|c| c.as_str() == node.class.as_str())
                    {
                        self.doc.remove(&[r]);
                        let fresh = self.doc.insert(parent_ref, node_builder(frame, node));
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
                            self.apply_props(frame, r, node);
                        }
                    }
                }
            }
            self.parents.insert(node.id, node.parent);
        }
    }

    fn apply_props(&mut self, frame: &SceneFrame, r: Ref, node: &ExtractedNode) {
        let ustr = rbx_dom_weak::ustr;
        let (stored_cframe, stored_transform) = stored_frames(frame, node);
        self.doc
            .set_prop_live(r, ustr("CFrame"), cframe_variant(stored_cframe));
        if let Some(transform) = stored_transform {
            self.doc
                .set_prop_live(r, ustr("Transform"), cframe_variant(transform));
        }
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

        // Live replica: none of the structural edits recorded history.
        assert_eq!(retained.document().undo_len(), 0);
    }

    #[test]
    fn bone_and_attachment_frames_store_local_to_the_hung_frame() {
        use rbx_dom_weak::types::Variant;
        let identity = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let at = |x: f32, y: f32, z: f32| {
            let mut cf = identity;
            cf[0] = x;
            cf[1] = y;
            cf[2] = z;
            cf
        };
        let mut rig = fixture().nodes[1].clone();
        rig.id = 2;
        rig.parent = Some(1);
        rig.class = "MeshPart".to_owned();
        rig.name = "Rig".to_owned();
        rig.world_cframe = at(10.0, 0.0, 0.0);
        let mut bone = rig.clone();
        bone.id = 3;
        bone.parent = Some(2);
        bone.class = "Bone".to_owned();
        bone.name = "Spine".to_owned();
        bone.world_cframe = at(11.0, 0.0, 0.0);
        bone.transformed_cframe = Some(at(12.0, 0.0, 0.0));
        let mut att = bone.clone();
        att.id = 4;
        att.class = "Attachment".to_owned();
        att.name = "Joint".to_owned();
        att.world_cframe = at(10.0, 2.0, 0.0);
        att.transformed_cframe = None;
        let frame = SceneFrame {
            versions: SceneVersions::default(),
            root: 1,
            nodes: vec![fixture().nodes[0].clone(), rig, bone, att],
        };
        let doc = document_from_frame(&frame);
        assert_eq!(doc.undo_len(), 0, "converted documents are live replicas");

        let ws = doc.workspace().expect("workspace");
        let rig_ref = doc.find_child_named(ws, "Rig").expect("rig converted");
        let bone_ref = doc.find_child_named(rig_ref, "Spine").expect("bone converted");
        let pos = |r: Ref, prop: &str| match doc.prop(r, prop) {
            Some(Variant::CFrame(cf)) => (cf.position.x, cf.position.y, cf.position.z),
            other => panic!("expected CFrame {prop}, got {other:?}"),
        };
        // Hung from the MeshPart at x=10: stored CFrame is the local +1,
        // and Transform carries the animated extra +1 (world 12).
        assert_eq!(pos(bone_ref, "CFrame"), (1.0, 0.0, 0.0));
        assert_eq!(pos(bone_ref, "Transform"), (1.0, 0.0, 0.0));

        let att_ref = doc.find_child_named(rig_ref, "Joint").expect("attachment converted");
        assert_eq!(pos(att_ref, "CFrame"), (0.0, 2.0, 0.0));
        assert!(doc.prop(att_ref, "Transform").is_none());
    }

    /// End to end: a frame shaped like the spike extractor's (MeshPart
    /// rig at x=10, Spine world 11 / transformed 12, Tip world 13 /
    /// transformed 15 — its own extra +2 past the parent's +1) converts
    /// to a document the incumbent skinning reads back: both mesh bones
    /// resolve to their converted Bone instances, and deforming bind
    /// corners lands them on the transformed frames (Spine +1, Tip +2
    /// — Tip distinct from a rigid parent-follow, which would give +1).
    #[test]
    fn converted_rig_drives_skinning_to_the_transformed_frames() {
        use rustudio_core::mesh::{Skin, SkinBone};
        let identity = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let at = |x: f32, y: f32, z: f32| {
            let mut cf = identity;
            cf[0] = x;
            cf[1] = y;
            cf[2] = z;
            cf
        };
        let mut rig = fixture().nodes[1].clone();
        rig.id = 2;
        rig.parent = Some(1);
        rig.class = "MeshPart".to_owned();
        rig.name = "Rig".to_owned();
        rig.world_cframe = at(10.0, 0.0, 0.0);
        let mut spine = rig.clone();
        spine.id = 3;
        spine.parent = Some(2);
        spine.class = "Bone".to_owned();
        spine.name = "Spine".to_owned();
        spine.world_cframe = at(11.0, 0.0, 0.0);
        spine.transformed_cframe = Some(at(12.0, 0.0, 0.0));
        let mut tip = spine.clone();
        tip.id = 4;
        tip.parent = Some(3);
        tip.name = "Tip".to_owned();
        tip.world_cframe = at(13.0, 0.0, 0.0);
        tip.transformed_cframe = Some(at(15.0, 0.0, 0.0));
        let frame = SceneFrame {
            versions: SceneVersions::default(),
            root: 1,
            nodes: vec![fixture().nodes[0].clone(), rig, spine, tip],
        };
        let doc = document_from_frame(&frame);
        let ws = doc.workspace().expect("workspace");
        let rig_ref = doc.find_child_named(ws, "Rig").expect("rig converted");

        // The synthetic skinned mesh: bind poses are the bones' world
        // frames in part space (Spine +1, Tip +3), one corner each.
        let base = crate::skin::Base {
            positions: vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0)],
            normals: vec![Vec3::Z; 2],
            uvs: vec![glam::Vec2::ZERO; 2],
            colors: Vec::new(),
            extent: Vec3::ONE,
            center: Vec3::ZERO,
            facs: None,
            whole: true,
            firsts: vec![0, 1],
            corner_unique: vec![0, 1],
            skin: Skin {
                bones: vec![
                    SkinBone {
                        name: "Spine".into(),
                        parent: None,
                        rot: glam::Mat3::IDENTITY,
                        pos: Vec3::new(1.0, 0.0, 0.0),
                    },
                    SkinBone {
                        name: "Tip".into(),
                        parent: Some(0),
                        rot: glam::Mat3::IDENTITY,
                        pos: Vec3::new(3.0, 0.0, 0.0),
                    },
                ],
                corner_bones: vec![[0, 0, 0, 0], [1, 0, 0, 0]],
                corner_weights: vec![[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
                corner_vertex: vec![0, 1],
                vertex_bones: Vec::new(),
                vertex_weights: Vec::new(),
            },
        };

        assert!(crate::skin::has_bones(&doc, rig_ref), "converted bones are found");
        let look = crate::skin::lookup(&doc, rig_ref, &base);
        assert!(
            matches!(look.bones[0], Some(crate::skin::Target::Bone(_))),
            "Spine resolves to its converted Bone"
        );
        assert!(
            matches!(look.bones[1], Some(crate::skin::Target::Bone(_))),
            "Tip resolves to its converted Bone"
        );
        let mats = crate::skin::matrices(&doc, rig_ref, &base, Vec3::ONE)
            .expect("animated bones deform the mesh");
        let (p, _) = crate::skin::deform(&base, &mats, Vec3::ONE, Vec3::ZERO);
        // Part-space bind corners land on the engine's transformed
        // frames: Spine 11→12 (+1), Tip 13→15 (+2).
        assert!(p[0].abs_diff_eq(Vec3::new(2.0, 0.0, 0.0), 1e-5), "{:?}", p[0]);
        assert!(p[1].abs_diff_eq(Vec3::new(5.0, 0.0, 0.0), 1e-5), "{:?}", p[1]);
    }
}
