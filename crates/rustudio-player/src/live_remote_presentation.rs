//! Render-only smoothing for replicated characters. This does not drive
//! Humanoids, run NPC navigation, write the DataModel or send physics.
//! Buffered root rotation is applied to the entire rig as one rigid transform;
//! the fallback tween remains position-only.
use std::collections::{HashMap, HashSet};
use glam::Vec3;
use rbx_dom_weak::types::{Ref, Variant};
use rustudio_core::doc::{ClassIndex, Document, Reader};

// Render-only retargeted tween: each received position becomes a new goal,
// starting from the position currently displayed, not the previous packet.
// Duration follows the observed update spacing within bounded limits. These
// are presentation parameters, not a claim about Roblox's native NavPort.
const MIN_TWEEN: f32 = 0.05;
const MAX_TWEEN: f32 = 0.20;
const INITIAL_TWEEN: f32 = 0.10;
const TELEPORT_DISTANCE: f32 = 12.0;
const MAX_VISUAL_LAG: f32 = 3.0;

#[derive(Clone, Copy)]
struct Motion {
    root: Ref,
    pos: Vec3,
    from: Vec3,
    target: Vec3,
    elapsed: f32,
    duration: f32,
    since_update: f32,
}

impl Motion {
    fn new(root: Ref, pos: Vec3) -> Self {
        Self { root, pos, from: pos, target: pos, elapsed: 0.0, duration: INITIAL_TWEEN, since_update: 0.0 }
    }

    fn step(&mut self, target: Vec3, dt: f32) -> Vec3 {
        if !target.is_finite() { return self.pos; }
        if !self.pos.is_finite() || !dt.is_finite() || dt > 0.25
            || (target - self.pos).length() > TELEPORT_DISTANCE {
            *self = Self::new(self.root, target);
            return target;
        }
        let dt = dt.clamp(0.0, 0.1);
        self.since_update += dt;
        if target != self.target {
            self.from = self.pos;
            self.target = target;
            // A full frame's dt is applied below. If an update arrives each
            // frame and the duration is only one frame, the tween completes
            // immediately (notably at 10 FPS), so every update appears as a
            // snap. Give it at least two observed frames, within the existing
            // lag bound, while retaining the normal fast-frame minimum.
            self.duration = self.since_update.max(2.0 * dt).clamp(MIN_TWEEN, MAX_TWEEN);
            self.since_update = 0.0;
            self.elapsed = 0.0;
        }
        self.elapsed += dt;
        self.pos = self.from.lerp(self.target, (self.elapsed / self.duration).clamp(0.0, 1.0));
        let lag = self.pos - target;
        if lag.length_squared() > MAX_VISUAL_LAG * MAX_VISUAL_LAG {
            self.pos = target + lag.normalize() * MAX_VISUAL_LAG;
            // Continue from the bounded position, without jumping backwards
            // on the next frame if no newer packet has arrived.
            self.from = self.pos;
            self.elapsed = 0.0;
        }
        self.pos
    }
}

#[derive(Default)]
pub(crate) struct RemotePresentation {
    index: Option<ClassIndex>,
    doc_id: u64,
    motions: HashMap<Ref, Motion>,
    external_attachments: crate::live_external_attachments::ExternalAttachments,
    /// Draws offset last frame; restore their authoritative scene transforms
    /// before the incremental renderer sync (also handles removal/ownership).
    pub(crate) offset_parts: Vec<Ref>,
}

impl RemotePresentation {
    pub(crate) fn clear(&mut self) {
        self.index = None;
        self.doc_id = 0;
        self.motions.clear();
    }

    /// Return per-part offsets. Rotations are deliberately not interpolated:
    /// a backwards turn in a received pose is shown immediately. Local or
    /// client-owned bodies and anchored roots are never presentation-driven.
    pub(crate) fn offsets(&mut self, doc: &mut Document, local: Option<Ref>, dt: f32) -> Vec<(Ref, Vec3)> {
        if self.doc_id != doc.id {
            self.clear();
            self.doc_id = doc.id;
        }
        let index = self.index.get_or_insert_with(|| ClassIndex::new(Reader::LiveRemotePresentation));
        index.update(doc, |class| class == "Humanoid");
        let humanoids = index.list().to_vec();
        let Some(ws) = doc.workspace() else { self.motions.clear(); return Vec::new() };
        let Some(owner) = doc.owner() else { self.motions.clear(); return Vec::new() };
        let mut alive = HashSet::new();
        let mut offsets = Vec::new();
        for h in humanoids {
            let Some(instance) = doc.dom.get_by_ref(h) else { continue };
            let model = instance.parent();
            if alive.contains(&model) || Some(model) == local || !doc.is_ancestor(ws, model) || !doc.class_of(model).is_some_and(|c| c == "Model") { continue; }
            let Some(root) = doc.find_named(model, "HumanoidRootPart").or_else(|| doc.find_named(model, "Torso")) else { continue };
            if !doc.replicated_peer.contains_key(&root) || owner.owns(doc, root, root)
                || matches!(doc.prop(root, "Anchored"), Some(Variant::Bool(true))) { continue; }
            // Do not start at an implied/default origin while a root is still streaming.
            let Some(Variant::CFrame(frame)) = doc.dom.get_by_ref(root).and_then(|i| i.properties.get(&rbx_dom_weak::ustr("CFrame"))) else { continue };
            let target = rustudio_core::math::Xform::from_cframe(frame).pos;
            if !target.is_finite() { continue; }
            let motion = self.motions.entry(model).or_insert_with(|| Motion::new(root, target));
            if motion.root != root { *motion = Motion::new(root, target); }
            let delta = motion.step(target, dt) - target;
            alive.insert(model);
            if delta.length_squared() < 1e-8 { continue; }
            // Move each visible rig part by the same offset; preserve its own
            // replicated/animated rotation and all relative weld offsets.
            for part in doc.dom.descendants_of(model) {
                let r = part.referent();
                if rustudio_core::doc::is_a(part.class.as_str(), "BasePart")
                    && !matches!(doc.prop(r, "Anchored"), Some(Variant::Bool(true))) {
                    offsets.push((r, delta));
                }
            }
        }
        self.motions.retain(|model, _| alive.contains(model));
        offsets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buffered_turn_moves_the_whole_rig_without_changing_its_relative_pose() {
        use glam::Mat3;
        use rustudio_core::math::Xform;
        let root = Xform { pos: Vec3::new(2.0, 0.0, 0.0), rot: Mat3::IDENTITY };
        let part = Xform { pos: Vec3::new(3.0, 0.0, 0.0), rot: Mat3::from_rotation_x(0.3) };
        let desired = Xform { pos: Vec3::new(4.0, 0.0, 1.0), rot: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2) };
        let shown_root = rigid_presentation(root, root, desired);
        let shown_part = rigid_presentation(part, root, desired);
        assert!(shown_root.pos.abs_diff_eq(desired.pos, 1e-5));
        assert!(shown_root.rot.abs_diff_eq(desired.rot, 1e-5));
        assert!((shown_part.pos - desired.pos).abs_diff_eq(desired.rot * (part.pos - root.pos), 1e-5));
        assert!((desired.rot.transpose() * shown_part.rot).abs_diff_eq(part.rot, 1e-5));
        assert_eq!(rigid_presentation(part, root, root), part);
    }

    #[test]
    fn remote_response_is_bounded_converges_and_snaps_teleports() {
        let mut m = Motion::new(Ref::none(), Vec3::ZERO);
        let target = Vec3::new(2.0, 0.0, 0.0);
        let first = m.step(target, 1.0 / 60.0);
        assert!(first.x > 0.0 && first.x < target.x);
        for _ in 0..120 { m.step(target, 1.0 / 60.0); }
        assert!(m.pos.abs_diff_eq(target, 0.001));
        let teleport = Vec3::new(100.0, 2.0, 0.0);
        assert_eq!(m.step(teleport, 1.0 / 60.0), teleport);
        assert_eq!(m.step(Vec3::ZERO, 0.5), Vec3::ZERO, "resume snaps instead of replaying stale movement");
    }

    #[test]
    fn remote_motion_continues_toward_repeatedly_retargeted_positions() {
        let mut m = Motion::new(Ref::none(), Vec3::ZERO);
        // A NavPort-style stream moves its target every frame, rather than
        // waiting for each interpolation to finish before issuing the next.
        for i in 1..=120 {
            let before = m.pos.x;
            let target = Vec3::new(i as f32 * 0.05, 0.0, 0.0);
            let now = m.step(target, 1.0 / 60.0);
            assert!(now.x > before && now.x <= target.x, "frame {i}: {now:?}");
        }
        let final_target = Vec3::new(6.0, 0.0, 0.0);
        for _ in 0..120 { m.step(final_target, 1.0 / 60.0); }
        assert!(m.pos.abs_diff_eq(final_target, 0.001));
        // A later target change must not be lost after convergence.
        let next = Vec3::new(7.0, 0.0, 0.0);
        let first = m.step(next, 1.0 / 60.0);
        assert!(first.x > final_target.x && first.x < next.x);
        // A reversal retargets from the displayed point, not the last server
        // pose: there is no snap back to either endpoint.
        let reversed = Vec3::new(5.0, 0.0, 0.0);
        let after = m.step(reversed, 1.0 / 60.0);
        assert!(after.x < first.x && after.x > reversed.x);
    }

    #[test]
    fn fallback_retargets_between_sparse_updates_at_ten_fps() {
        let mut m = Motion::new(Ref::none(), Vec3::ZERO);
        let first = m.step(Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!((first.x - 0.5).abs() < 0.001, "first update must not jump to the target");
        let second = m.step(Vec3::new(2.0, 0.0, 0.0), 0.1);
        assert!(second.x > first.x && second.x < 2.0, "successive updates retain interpolation");
        for _ in 0..10 { m.step(Vec3::new(2.0, 0.0, 0.0), 0.1); }
        assert!(m.pos.abs_diff_eq(Vec3::new(2.0, 0.0, 0.0), 0.001));
    }

    #[test]
    fn fallback_tween_handles_a_legacy_torso_root() {
        use rbx_dom_weak::{ustr, InstanceBuilder};
        use rustudio_core::math::Xform;
        let mut d = Document::new_place();
        let ws = d.workspace().unwrap();
        let model = d.dom.insert(ws, InstanceBuilder::new("Model"));
        let root = d.dom.insert(model, InstanceBuilder::new("Part").with_name("Torso"));
        d.dom.insert(model, InstanceBuilder::new("Humanoid"));
        d.replicated_peer.insert(root, 1);
        d.self_peer = Some(42);
        d.set_prop_live(root, ustr("NetworkOwnerV3"), Variant::Int64(1));
        let pose = |x| Variant::CFrame(Xform { pos: Vec3::new(x, 0.0, 0.0), rot: glam::Mat3::IDENTITY }.to_cframe());
        d.set_prop_live(root, ustr("CFrame"), pose(0.0));
        let mut p = RemotePresentation::default();
        assert!(p.offsets(&mut d, None, 1.0 / 60.0).is_empty());
        d.set_prop_live(root, ustr("CFrame"), pose(2.0));
        assert!(p.offsets(&mut d, None, 1.0 / 60.0).iter().any(|(r, delta)| *r == root && delta.x < 0.0));
    }

    #[test]
    fn remote_offsets_preserve_document_facing_and_never_move_owned_characters() {
        use rbx_dom_weak::{ustr, InstanceBuilder};
        use glam::Mat3;
        use rustudio_core::math::Xform;
        let mut d = Document::new_place();
        let ws = d.workspace().unwrap();
        let model = d.dom.insert(ws, InstanceBuilder::new("Model"));
        let root = d.dom.insert(model, InstanceBuilder::new("Part").with_name("HumanoidRootPart"));
        let limb = d.dom.insert(model, InstanceBuilder::new("Part").with_name("Limb"));
        d.dom.insert(model, InstanceBuilder::new("Humanoid"));
        d.replicated_peer.insert(root, 1);
        d.self_peer = Some(42);
        d.set_prop_live(root, ustr("NetworkOwnerV3"), Variant::Int64(1));
        let pose = |x: f32, rot: Mat3| Variant::CFrame(Xform { pos: Vec3::new(x, 0.0, 0.0), rot }.to_cframe());
        d.set_prop_live(root, ustr("CFrame"), pose(0.0, Mat3::IDENTITY));
        let mut p = RemotePresentation::default();
        assert!(p.offsets(&mut d, None, 1.0 / 60.0).is_empty());
        let backwards = pose(2.0, Mat3::from_rotation_y(std::f32::consts::PI));
        d.set_prop_live(root, ustr("CFrame"), backwards.clone());
        let offsets = p.offsets(&mut d, None, 1.0 / 60.0);
        let a = offsets.iter().find(|(r, _)| *r == root).unwrap().1;
        let b = offsets.iter().find(|(r, _)| *r == limb).unwrap().1;
        assert_eq!(a, b, "all rig parts keep their relative pose");
        assert!(a.x < 0.0 && a.x > -2.0);
        assert_eq!(d.prop(root, "CFrame"), Some(backwards), "position and instant turn stay authoritative");
        d.set_prop_live(root, ustr("NetworkOwnerV3"), Variant::Int64(42));
        assert!(p.offsets(&mut d, None, 1.0 / 60.0).is_empty(), "locally owned rigs are excluded");
        d.set_prop_live(root, ustr("NetworkOwnerV3"), Variant::Int64(1));
        assert!(p.offsets(&mut d, Some(model), 1.0 / 60.0).is_empty(), "the local character is excluded even before ownership arrives");
    }
}

/// Move a part from the current root pose to the displayed buffered root pose,
/// retaining its animated pose relative to that root. Render transforms only.
fn rigid_presentation(
    part: rustudio_core::math::Xform,
    root: rustudio_core::math::Xform,
    desired: rustudio_core::math::Xform,
) -> rustudio_core::math::Xform {
    let turn = desired.rot * root.rot.transpose();
    rustudio_core::math::Xform {
        pos: desired.pos + turn * (part.pos - root.pos),
        rot: turn * part.rot,
    }
}

impl crate::game::Game {
    /// Undo last frame's render-only offsets before synchronizing scene draws.
    pub fn restore_remote_presentation(&mut self) {
        let parts = std::mem::take(&mut self.remote_presentation.offset_parts);
        let Some(renderer) = self.renderer.as_mut() else { return };
        for r in parts {
            let (Some(sp), Some(old)) = (self.scene.get(r), self.draw_cache.xf.get(&r).copied()) else { continue };
            if renderer.move_item(r, old, sp.xf) {
                self.draw_cache.xf.insert(r, sp.xf);
            }
        }
    }

    /// Apply joined-client render-only character offsets after draw synchronization.
    pub fn apply_remote_presentation(&mut self, dt: f32) {
        let _scope = rustudio_core::bench::scope("live_buffer_draw");
        let Some(session) = self.play.as_ref().filter(|s| s.mode == rustudio_engine::runtime::RunMode::Client) else {
            self.remote_presentation.clear();
            self.physics_presentation.clear();
            return;
        };
        if self.renderer.is_none() { return; }
        let local = session.character.as_ref().map(|c| c.model);
        let offsets = self.remote_presentation.offsets(&mut self.doc, local, dt);
        let physics = self.physics_presentation.transforms(&self.doc, local, std::time::Instant::now());
        let renderer = self.renderer.as_mut().expect("renderer checked above");
        let mut buffered_rig_parts = HashSet::new();
        for (r, model, desired) in physics {
            if let Some(model) = model {
                let Some(root) = self.scene.get(r) else { continue };
                let root_xf = root.xf;
                for part in self.doc.dom.descendants_of(model) {
                    let part_ref = part.referent();
                    if !rustudio_core::doc::is_a(part.class.as_str(), "BasePart")
                        || matches!(self.doc.prop(part_ref, "Anchored"), Some(Variant::Bool(true))) { continue; }
                    buffered_rig_parts.insert(part_ref);
                    let (Some(sp), Some(old)) = (self.scene.get(part_ref), self.draw_cache.xf.get(&part_ref).copied()) else { continue };
                    let pose = rigid_presentation(sp.xf, root_xf, desired);
                    if pose == sp.xf { continue; }
                    if renderer.move_item(part_ref, old, pose) {
                        self.draw_cache.xf.insert(part_ref, pose);
                        self.remote_presentation.offset_parts.push(part_ref);
                    }
                }
            } else {
                let (Some(_sp), Some(old)) = (self.scene.get(r), self.draw_cache.xf.get(&r).copied()) else { continue };
                if renderer.move_item(r, old, desired) {
                    self.draw_cache.xf.insert(r, desired);
                    self.remote_presentation.offset_parts.push(r);
                }
            }
        }
        for (r, delta) in offsets {
            if buffered_rig_parts.contains(&r) { continue; }
            let (Some(sp), Some(old)) = (self.scene.get(r), self.draw_cache.xf.get(&r).copied()) else { continue };
            let desired = rustudio_core::math::Xform { pos: sp.xf.pos + delta, rot: sp.xf.rot };
            if renderer.move_item(r, old, desired) {
                self.draw_cache.xf.insert(r, desired);
                self.remote_presentation.offset_parts.push(r);
            }
        }
        // Use the character's displayed limb, after smoothing, not its raw
        // network pose. These corrections are restored before the next sync.
        let attached = self.remote_presentation.external_attachments.poses(&mut self.doc, |r| self.draw_cache.xf.get(&r).copied());
        for (r, desired) in attached {
            let (Some(_sp), Some(old)) = (self.scene.get(r), self.draw_cache.xf.get(&r).copied()) else { continue };
            if desired != old && renderer.move_item(r, old, desired) {
                self.draw_cache.xf.insert(r, desired);
                self.remote_presentation.offset_parts.push(r);
            }
        }
    }
}
