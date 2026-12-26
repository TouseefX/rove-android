//! Scene extraction over the real r-engine DOM (§4.2, Spike B's second
//! half): [`EngineDomView`] is the first production-shaped `DomView` for the
//! `rustudio-scene-frame` contract — r-engine's pub DOM versions are the
//! cache keys, `world_cframe` is the transform read, and BasePart look
//! properties (`Size`/`Color`/`Transparency`/`Anchored`) ride along through
//! the reflection name ids it caches at construction.
//!
//! The view is valid only while the engine thread is at rest between steps
//! (the §4.3 rule: extraction happens on the engine thread, between frames,
//! never concurrently with Luau). `root()` is the engine's Workspace, which
//! exists only after `Engine.Start` — callers extract after
//! `Emulator::start`, exactly like the census test's layout assertion.

use std::rc::Rc;

use r_engine::dom::InstanceId as EngineInstanceId;
use r_engine::mount::ProjectSpec;
use r_engine::reflection::NameId;
use r_engine::lua::globals::Call;
use r_engine::{Emulator, Engine, Value};
use rustudio_scene_frame::{
    DomView, NodeVersions, SceneDelta, SceneExtractor, SceneFrame, SceneVersions,
};

/// Packs an r-engine instance id into the contract's opaque `u64`:
/// generation above index, so a freed-and-remade slot never aliases the id
/// the previous frame extracted under. The packing is spike-local — the
/// contract treats ids as opaque.
fn pack(id: EngineInstanceId) -> u64 {
    ((id.generation as u64) << 32) | id.index as u64
}

pub(crate) fn unpack(packed: u64) -> EngineInstanceId {
    EngineInstanceId {
        index: packed as u32,
        generation: (packed >> 32) as u32,
    }
}

/// A `DomView` over a booted r-engine. `Engine::world()` panics before
/// `Engine.Start`, so every method assumes the started-engine state the
/// emulator provides.
pub struct EngineDomView {
    engine: Rc<Engine>,
    size: Option<NameId>,
    color: Option<NameId>,
    transparency: Option<NameId>,
    anchored: Option<NameId>,
}

impl EngineDomView {
    /// Views `engine`, resolving the look-property names once.
    pub fn new(engine: Rc<Engine>) -> Self {
        let reflection = &engine.reflection;
        Self {
            size: reflection.name_id("Size"),
            color: reflection.name_id("Color"),
            transparency: reflection.name_id("Transparency"),
            anchored: reflection.name_id("Anchored"),
            engine,
        }
    }
}

impl EngineDomView {
    fn property(&self, id: EngineInstanceId, name: Option<NameId>) -> Option<Value> {
        let name = name?;
        let state = self.engine.state.borrow();
        state.dom.raw_get(id, name).cloned()
    }
}

impl DomView for EngineDomView {
    fn versions(&self) -> SceneVersions {
        let state = self.engine.state.borrow();
        SceneVersions {
            structure: state.dom.structure_version,
            write: state.dom.write_version,
            direct: state.dom.direct_version,
            name: state.dom.name_version,
        }
    }

    fn root(&self) -> u64 {
        pack(self.engine.world().workspace)
    }

    fn class_of(&self, id: u64) -> String {
        let state = self.engine.state.borrow();
        let class = state.dom.class_of(unpack(id));
        self.engine.reflection.class(class).name.to_string()
    }

    fn name_of(&self, id: u64) -> String {
        let state = self.engine.state.borrow();
        state.dom.at(unpack(id)).name.to_string()
    }

    fn parent_of(&self, id: u64) -> Option<u64> {
        let state = self.engine.state.borrow();
        state.dom.parent_of(unpack(id)).map(pack)
    }

    fn children_of(&self, id: u64) -> Vec<u64> {
        let state = self.engine.state.borrow();
        state
            .dom
            .children_of(unpack(id))
            .iter()
            .map(|child| pack(*child))
            .collect()
    }

    fn node_versions(&self, id: u64) -> NodeVersions {
        let state = self.engine.state.borrow();
        let node = state.dom.at(unpack(id));
        NodeVersions {
            version: node.version,
            child_version: node.child_version,
        }
    }

    fn world_cframe(&self, id: u64) -> [f32; 12] {
        let state = self.engine.state.borrow();
        let transform = r_engine::world::world_cframe(&state, &self.engine, unpack(id));
        let m = transform.matrix3;
        let t = transform.translation;
        // Row-major 3×4 (position, then rotation rows) — the bridge's
        // OwnedValue::CFrame layout, and r-engine frame.rs's from_affine rows.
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

    fn transformed_world_cframe(&self, id: u64) -> Option<[f32; 12]> {
        let engine_id = unpack(id);
        let state = self.engine.state.borrow();
        if !self
            .engine
            .reflection
            .is_a(state.dom.class_of(engine_id), "Bone")
        {
            return None;
        }
        let transform =
            r_engine::world::transformed_world_cframe(&state, &self.engine, engine_id);
        let m = transform.matrix3;
        let t = transform.translation;
        Some([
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
        ])
    }

    fn size_of(&self, id: u64) -> Option<[f32; 3]> {
        let value = self.property(unpack(id), self.size)?;
        let v = r_engine::world::frame::vector_of(&value)?;
        Some([v.x, v.y, v.z])
    }

    fn color_of(&self, id: u64) -> Option<[f32; 3]> {
        match self.property(unpack(id), self.color) {
            Some(Value::Color3(c)) => Some([c.r, c.g, c.b]),
            _ => None,
        }
    }

    fn transparency_of(&self, id: u64) -> Option<f32> {
        self.property(unpack(id), self.transparency)?
            .as_number()
            .map(|n| n as f32)
    }

    fn anchored_of(&self, id: u64) -> Option<bool> {
        self.property(unpack(id), self.anchored)?.as_bool()
    }
}

/// The engine-host half of the §4.2 production loop: owns a booted
/// emulator, its [`EngineDomView`], and the `SceneExtractor`, and turns
/// one virtual frame at a time into the `(SceneFrame, SceneDelta)` pair
/// the retained-scene consumer applies. The retained→sync half is
/// root-side (`RetainedScene` + `Scene::sync` in rustudio-render, unit
/// proven); joining the halves in one process is the production host
/// port's work, so the pump's contract stops exactly at the pair.
pub struct FramePump {
    engine: Rc<Engine>,
    emulator: Emulator,
    view: EngineDomView,
    extractor: SceneExtractor,
}

impl FramePump {
    /// Starts the emulator over `engine` and resolves the view/extractor.
    pub fn new(engine: Rc<Engine>, project: &ProjectSpec) -> Result<Self, String> {
        let emulator = Emulator::start(engine.clone(), project)?;
        Ok(Self::from_emulator(engine, emulator))
    }

    /// Wraps an already-started emulator (a loopback pair's client)
    /// instead of starting one over `engine`/`project`.
    pub fn from_emulator(engine: Rc<Engine>, emulator: Emulator) -> Self {
        Self {
            view: EngineDomView::new(engine.clone()),
            extractor: SceneExtractor::new(),
            emulator,
            engine,
        }
    }

    /// Runs a script on the engine (build/plant/mutate probes) and
    /// returns its [`Call`] so the caller can read the outcome.
    pub fn run_script(&self, name: &str, source: &str) -> Result<Call, String> {
        self.emulator.run(name, source)
    }

    /// The engine this pump hosts (census reads, teardown handles).
    pub fn engine(&self) -> &Rc<Engine> {
        &self.engine
    }

    /// The emulator itself (output lines, clock reads).
    pub fn emulator(&self) -> &Emulator {
        &self.emulator
    }

    /// Extracts the current frame without stepping (baseline reads and
    /// post-script checks).
    pub fn refresh(&mut self) -> (&SceneFrame, &SceneDelta) {
        self.extractor.refresh(&self.view)
    }

    /// One host frame: step the engine by `dt`, then extract. The pair
    /// borrows from the pump until the next advance/refresh.
    pub fn advance(&mut self, dt: f64) -> Result<(&SceneFrame, &SceneDelta), String> {
        self.emulator.step(dt)?;
        Ok(self.extractor.refresh(&self.view))
    }

    /// Ends the pump: drops the emulator, then tears the engine down —
    /// the order the spike tests spell out by hand, in one place.
    pub fn finish(self) {
        let Self { emulator, engine, .. } = self;
        drop(emulator);
        engine.teardown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_client_engine;
    use r_engine::mount::ProjectSpec;
    use r_engine::Emulator;
    use rustudio_scene_frame::SceneExtractor;

    /// Builds a script-owned subtree under Workspace: a Folder holding one
    /// anchored, yawed, tinted Part and a MeshPart rig with a Bone whose
    /// Transform shifts it +X — enough to pin the extraction's shape
    /// (identity, transforms, look properties, transformed bone frames)
    /// without depending on the engine-made siblings (Terrain, Camera)
    /// the Workspace also holds.
    const BUILD_TREE: &str = r#"
local folder = Instance.new("Folder")
folder.Name = "Golden"
local part = Instance.new("Part")
part.Name = "Base"
part.Size = Vector3.new(4, 1, 2)
part.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.rad(90), 0)
part.Color = Color3.fromRGB(255, 128, 0)
part.Transparency = 0.25
part.Anchored = true
part.Parent = folder
local rig = Instance.new("MeshPart")
rig.Name = "Rig"
rig.Parent = folder
local bone = Instance.new("Bone")
bone.Name = "Spine"
bone.Transform = CFrame.new(1, 0, 0)
bone.Parent = rig
folder.Parent = workspace
"#;

    const MUTATE_PART: &str = r#"
local part = workspace.Golden.Base
part.CFrame = CFrame.new(5, 2, 3)
part.Transparency = 0.5
"#;

    const DESTROY_PART: &str = r#"
workspace.Golden.Base:Destroy()
"#;

    /// Drives a Heartbeat animation: the mover Part glides +X each frame
    /// and the Bone's Transform steps +X every frame too, so the world
    /// and transformed frames advance together with the scripted clock
    /// (spike physics is off): after f Heartbeats the mover sits at
    /// x = 100 + f and the Bone's transformed origin at x = f under the
    /// identity rig. How many Heartbeats any given host-side step fires
    /// is the scheduler's business (a run's deferred flush fires some),
    /// so the test asserts the lockstep invariant, not absolute counts.
    const ANIMATED_TREE: &str = r#"
local rig = Instance.new("MeshPart")
rig.Name = "AnimRig"
rig.Parent = workspace

local bone = Instance.new("Bone")
bone.Name = "Hinge"
bone.Parent = rig

local mover = Instance.new("Part")
mover.Name = "Mover"
mover.Size = Vector3.new(2, 2, 2)
mover.CFrame = CFrame.new(100, 0, 0)
mover.Anchored = true
mover.Parent = workspace

local frames = 0
game:GetService("RunService").Heartbeat:Connect(function()
    frames = frames + 1
    if frames > 1000 then return end
    mover.CFrame = CFrame.new(100 + frames, 0, 0)
    bone.Transform = CFrame.new(frames, 0, 0)
end)
"#;

    /// Prints the animated nodes' final transforms — the diagnostic of
    /// what the emulator actually holds at the last frame. Deliberately
    /// narrow (three prints by name): walking the whole DataModel in
    /// play mode (GUI layer included) outruns one run() slice and the
    /// dump call stays yielded.
    const DUMP_ANIMATED_SCRIPT: &str = r#"
local rig = workspace:FindFirstChild("AnimRig")
print("AnimRig cf=" .. tostring(rig.CFrame))
print("Hinge transform=" .. tostring(rig:FindFirstChild("Hinge").Transform))
print("Mover cf=" .. tostring(workspace:FindFirstChild("Mover").CFrame))
"#;

    #[test]
    fn script_tree_extracts_to_golden_frame_and_tracks_versions() {
        let engine = boot_client_engine().expect("bare client engine boots");
        let emulator = Emulator::start(engine.clone(), &ProjectSpec::default())
            .expect("emulator starts on an empty project");
        let view = EngineDomView::new(engine.clone());
        let mut extractor = SceneExtractor::new();

        // First frame: a bare Workspace subtree (engine-made Terrain /
        // Camera included — we assert on our nodes by name, not counts).
        let (frame, _) = extractor.refresh(&view);
        let workspace_children = frame.nodes.len();
        assert!(workspace_children > 1, "workspace holds engine-made nodes");

        // Build the tree from Luau, step once, and pull again: the delta
        // must name the Folder subtree, and the extracted Part must carry
        // the scripted transform/look exactly (golden fragments at the
        // contract's fixed precision; the full frame prints like the
        // census does, as the record of the pinned rev's output).
        let call = emulator
            .run("SceneGoldenProbe", BUILD_TREE)
            .expect("build script runs");
        assert!(call.is_finished().expect("build outcome readable"));
        emulator.step(0.05).expect("frame steps");

        let (frame, delta) = extractor.refresh(&view);
        eprintln!("scene frame after build:\n{}", frame.golden());
        let folder = frame.node_by_name("Golden").expect("folder extracted");
        let base = frame.node_by_name("Base").expect("part extracted");
        assert_eq!(folder.class, "Folder");
        assert_eq!(base.class, "Part");
        assert_eq!(base.parent, Some(folder.id));
        assert!(delta.changed.contains(&folder.id), "folder reported changed");
        assert!(delta.changed.contains(&base.id), "part reported changed");
        // Ids are copied out: later refreshes replace the borrowed frame.
        let folder_id = folder.id;
        let base_id = base.id;

        let golden = frame.golden();
        assert!(
            golden.contains("Part \"Base\""),
            "golden names the part:\n{golden}"
        );
        assert!(
            golden.contains("cf=[1, 2, 3, 0, 0, 1, 0, 1, 0, -1, 0, 0]"),
            "golden carries the yawed CFrame:\n{golden}"
        );
        assert!(golden.contains("size=[4, 1, 2]"), "golden carries Size:\n{golden}");
        assert!(
            golden.contains("color=[1, 0.502, 0]"),
            "golden carries Color:\n{golden}"
        );
        assert!(
            golden.contains("transparency=0.25"),
            "golden carries Transparency:\n{golden}"
        );
        assert!(golden.contains("anchored=true"), "golden carries Anchored:\n{golden}");
        // The yaw is exact, not just formatted near: rotation rows of
        // Ry(90°) are [0,0,1] / [0,1,0] / [-1,0,0].
        let cf = base.world_cframe;
        assert_eq!(cf[0..3], [1.0, 2.0, 3.0]);
        assert!((cf[5] - 1.0).abs() < 0.001 && (cf[9] + 1.0).abs() < 0.001);

        // The Bone carries its animated frame: Transform +X under an
        // identity rig reads back as a transformed origin of (1, 0, 0),
        // while plain nodes keep tcf empty.
        let spine = frame.node_by_name("Spine").expect("bone extracted");
        assert_eq!(spine.class, "Bone");
        let tcf = spine
            .transformed_cframe
            .expect("bone carries a transformed frame");
        assert!(
            (tcf[0] - 1.0).abs() < 0.001 && tcf[1].abs() < 0.001 && tcf[2].abs() < 0.001,
            "bone transformed origin at +X: {tcf:?}"
        );
        assert!(base.transformed_cframe.is_none(), "parts reuse the world frame");

        // No script, no step: the versions stand still and the cached
        // frame is reused with an empty delta.
        let (_, delta) = extractor.refresh(&view);
        assert!(delta.is_empty(), "idle refresh reuses the frame: {delta:?}");

        // A script write moves the Part's version (and only its subtree's):
        // the next refresh reports the Part changed, not the Folder.
        let call = emulator
            .run("SceneMutateProbe", MUTATE_PART)
            .expect("mutate script runs");
        assert!(call.is_finished().expect("mutate outcome readable"));
        emulator.step(0.05).expect("frame steps");
        let (frame, delta) = extractor.refresh(&view);
        let base = frame.node_by_name("Base").expect("part still extracted");
        assert!(delta.changed.contains(&base.id), "written part reported: {delta:?}");
        assert!(
            !delta.changed.contains(&folder_id),
            "folder version untouched by a child property write: {delta:?}"
        );
        assert_eq!(base.world_cframe[0..3], [5.0, 2.0, 3.0]);
        assert_eq!(base.transparency, Some(0.5));

        // Destroying the Part removes it from the frame and reports it in
        // the delta's removed set; the Folder's child_version moved.
        let call = emulator
            .run("SceneDestroyProbe", DESTROY_PART)
            .expect("destroy script runs");
        assert!(call.is_finished().expect("destroy outcome readable"));
        emulator.step(0.05).expect("frame steps");
        let (frame, delta) = extractor.refresh(&view);
        eprintln!("scene frame after destroy:\n{}", frame.golden());
        assert!(frame.node_by_name("Base").is_none(), "part gone from frame");
        assert!(
            delta.removed.contains(&base_id),
            "destroyed part reported removed: {delta:?}"
        );
        assert!(
            delta.changed.contains(&folder_id),
            "folder child_version moved: {delta:?}"
        );

        drop(emulator);
        engine.teardown();
    }

    /// Multi-frame stream: a Heartbeat-driven animation makes the mover
    /// Part and the Bone's transformed frame advance together. Every
    /// refresh must report exactly the two moving nodes changed (never
    /// the rig, never the Workspace), the mover strictly further along
    /// each step, the pair in lockstep — the §4.2 extractor→retained→
    /// sync loop's per-frame evidence, on the real engine, over several
    /// frames. (Absolute frame counts are the scheduler's business: a
    /// script run's deferred flush fires Heartbeats of its own.)
    #[test]
    fn animated_tree_streams_per_frame_deltas() {
        let engine = boot_client_engine().expect("bare client engine boots");
        let mut pump = FramePump::new(engine.clone(), &ProjectSpec::default())
            .expect("pump starts on an empty project");

        // Bind the Heartbeat handler, then take the baseline frame.
        let call = pump
            .run_script("SceneAnimBuildProbe", ANIMATED_TREE)
            .expect("build script runs");
        assert!(call.is_finished().expect("build outcome readable"));
        let (frame, _) = pump.refresh();
        let rig_id = frame.node_by_name("AnimRig").expect("rig extracted").id;
        let hinge_id = frame.node_by_name("Hinge").expect("bone extracted").id;
        let mover_id = frame.node_by_name("Mover").expect("mover extracted").id;
        let root_id = frame.nodes[0].id;
        let mover_x = |f: &rustudio_scene_frame::SceneFrame| {
            f.node_by_name("Mover").expect("mover present").world_cframe[0]
        };
        let hinge_x = |f: &rustudio_scene_frame::SceneFrame| {
            f.node_by_name("Hinge")
                .expect("bone present")
                .transformed_cframe
                .expect("bone transformed frame")[0]
        };

        // Drive five virtual frames: each refresh must report exactly
        // the two moving nodes changed, with the mover strictly further
        // along and the pair in lockstep (mover x − bone x = 100).
        let mut prev_mover = mover_x(&frame);
        for expected in 1..=5u32 {
            let (frame, delta) = pump
                .advance(1.0 / 60.0)
                .expect("frame advances and extracts");
            let where_am_i = format!(
                "frame {expected}: {}",
                crate::missing_census(&engine)
                    .iter()
                    .map(|(member, count)| format!("{member} x{count}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            assert_eq!(
                delta.changed.len(),
                2,
                "only mover and bone move per frame ({where_am_i}): {delta:?}"
            );
            assert!(delta.changed.contains(&mover_id), "mover changed: {delta:?}");
            assert!(delta.changed.contains(&hinge_id), "bone changed: {delta:?}");
            assert!(
                !delta.changed.contains(&rig_id),
                "rig untouched by the bone's Transform write: {delta:?}"
            );
            assert!(
                !delta.changed.contains(&root_id),
                "workspace untouched by property writes: {delta:?}"
            );
            assert!(delta.removed.is_empty(), "nothing removed mid-animation");
            let mover = mover_x(&frame);
            let hinge = hinge_x(&frame);
            assert!(
                (mover - hinge - 100.0).abs() < 0.001,
                "mover and bone advance in lockstep at step {expected}: \
                 mover {mover}, bone {hinge} ({where_am_i})"
            );
            assert!(
                mover > prev_mover,
                "mover advances at step {expected}: {prev_mover} -> {mover} ({where_am_i})"
            );
            prev_mover = mover;
        }

        // Final-frame diagnostic: whatever the emulator holds, printed
        // so a future failure reads as engine state, not guesswork.
        let call = pump
            .run_script("SceneAnimDumpProbe", DUMP_ANIMATED_SCRIPT)
            .expect("dump script runs");
        assert!(call.is_finished().expect("dump outcome readable"));
        eprintln!(
            "{}",
            pump.emulator()
                .output()
                .iter()
                .map(|e| format!("[{}] {}", e.kind, e.message))
                .collect::<Vec<_>>()
                .join("\n")
        );

        pump.finish();
    }
}
