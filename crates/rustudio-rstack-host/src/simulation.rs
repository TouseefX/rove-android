//! §4.1 physics return path, spike side: the `Phase::Simulation` hook
//! inside the engine host, in the design's exact frame order.
//!
//! The contract (§4.1, §3 step 2): inbound replication lands at the
//! receive point (frame start) and server-owned CFrames remap the
//! physics world in the same step, before simulation; script writes
//! during the frame only mark instances dirty (script reads answer
//! from the DOM — the last write-back); at `Phase::Simulation` the
//! host syncs the dirty set out of the DOM, steps the dynamics owner,
//! and writes back quietly (no Changed events) to both audiences —
//! DOM/engine state and reported velocities — so Heartbeat handlers
//! observe post-physics state, exactly as on a real client.
//!
//! Spike scope: the hook, the dirty-set machinery, the frame order,
//! and the quiet write-back (r-engine's own `raw_set_unsignalled`, the
//! store physics itself uses) are real, against the real DOM on the
//! engine thread. The stepper is the seam: production steps
//! rustudio-physics (rapier, D4) there; the spike integrates a
//! deliberately distinct motion — gravity plus a constant +x drift no
//! other writer produces — so tests can attribute every write to the
//! hook. r-engine's gravity fallback also flies loose parts in the
//! same phase (its hook registered first, so it writes first, also
//! quietly); the hook adopts its results as sync-out. The production
//! host port (D5) decides the final coexistence and feeds the network
//! audience (`Msg::Physics`); PORT.md records both.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use r_engine::scheduler::{IdleHook, Phase, PhaseHook};
use r_engine::world::frame;
use r_engine::{Engine, NameId, Value};
use rbx_dom_weak::types::{CFrame, Matrix3, Variant, Vector3};
use rustudio_scene_frame::DomView;

use crate::scene::{unpack, EngineDomView};

/// Roblox's default `Workspace.Gravity` (gravity::step's own fallback).
const GRAVITY: f64 = 196.2;
/// The spike seam's signature drift: every simulated part is seeded
/// with this +x velocity, so the hook's write-back is attributable
/// (gravity never moves x). Production's rapier step replaces it.
const SEAM_DRIFT_X: f64 = 2.0;

/// One simulated part's hook-side state: the sync-out snapshot
/// (adopted DOM pose + rotation) and the seam's integration state.
struct SimPart {
    /// Adopted-or-integrated translation. World == local for the
    /// Workspace-direct parts the spike simulates; the production
    /// hook converts world→local at write-back.
    pos: [f64; 3],
    vel: [f64; 3],
    seeded: bool,
    adopted: bool,
    /// Last DOM pose (view layout) this part was adopted/written at —
    /// the dirty detector: any difference is an external write
    /// (replication remap, script teleport, or gravity's own step).
    last_dom: [f32; 12],
    /// The stored CFrame last adopted: the write-back base (its
    /// rotation round-trips through frame::to_affine/from_affine).
    base: CFrame,
    /// base's rotation rows in the view's 12-float layout (indices 3..).
    rot_rows: [f32; 9],
}

impl SimPart {
    fn new() -> Self {
        Self {
            pos: [0.0; 3],
            vel: [0.0; 3],
            seeded: false,
            adopted: false,
            last_dom: [0.0; 12],
            base: CFrame::new(Vector3::new(0.0, 0.0, 0.0), Matrix3::identity()),
            rot_rows: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }

    /// The 12-float pose this part's write-back leaves in the DOM.
    fn written_pose(&self) -> [f32; 12] {
        [
            self.pos[0] as f32,
            self.pos[1] as f32,
            self.pos[2] as f32,
            self.rot_rows[0],
            self.rot_rows[1],
            self.rot_rows[2],
            self.rot_rows[3],
            self.rot_rows[4],
            self.rot_rows[5],
            self.rot_rows[6],
            self.rot_rows[7],
            self.rot_rows[8],
        ]
    }
}

struct SimState {
    view: EngineDomView,
    parts: HashMap<u64, SimPart>,
    cframe_name: NameId,
    velocity_name: NameId,
    log: Rc<RefCell<Vec<String>>>,
}

/// Installs the §4.1 return-path hook on `engine` (the client). `log`
/// collects the hook's per-frame evidence lines; the host drains them
/// into the frame output (plain owned data, §4.3).
pub fn install_simulation_hook(engine: &Rc<Engine>, log: Rc<RefCell<Vec<String>>>) {
    let reflection = &engine.reflection;
    let (Some(cframe_name), Some(velocity_name)) = (
        reflection.name_id("CFrame"),
        reflection.name_id("AssemblyLinearVelocity"),
    ) else {
        log.borrow_mut()
            .push("simhook not installed: missing property names".into());
        return;
    };
    let state = Rc::new(RefCell::new(SimState {
        view: EngineDomView::new(engine.clone()),
        parts: HashMap::new(),
        cframe_name,
        velocity_name,
        log,
    }));
    let hook: PhaseHook = Rc::new(move |_lua, engine, delta| {
        // A hook panic must not silently kill the engine thread (the
        // host would wedge with no frames and no evidence): catch,
        // log, and skip the rest of this frame's step.
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_hook(&state, engine, delta);
        })) {
            Ok(()) => {}
            Err(payload) => {
                let text = if let Some(s) = payload.downcast_ref::<&str>() {
                    (*s).to_owned()
                } else if let Some(s) = payload.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "non-string panic payload".to_owned()
                };
                eprintln!("simhook: panic caught: {text}");
                state
                    .borrow()
                    .log
                    .borrow_mut()
                    .push(format!("simhook panic caught: {text}"));
            }
        }
        Ok(())
    });
    engine.state.borrow_mut().sched.add_idle_hook(
        Phase::Simulation,
        hook,
        IdleHook {
            idle: Rc::new(|_| false),
            skipped: None,
        },
    );
}

/// One frame of the return path: sync-out adoption, seam step, quiet
/// write-back (§4.1 beats 1–3, in frame order).
fn run_hook(state: &Rc<RefCell<SimState>>, engine: &Rc<Engine>, delta: f64) {
    let mut guard = state.borrow_mut();
    let SimState {
        view,
        parts,
        cframe_name,
        velocity_name,
        log,
    } = &mut *guard;

    // Walk the DOM (view-layout ids), keeping BaseParts — the ones
    // carrying an Anchored property.
    let mut live: HashSet<u64> = HashSet::new();
    let mut order: Vec<(u64, bool)> = Vec::new();
    let mut stack = vec![view.root()];
    let mut visited: HashSet<u64> = HashSet::new();
    while let Some(id) = stack.pop() {
        // The extractor guards its walk the same way: a repeated id
        // must never spin the hook.
        if !visited.insert(id) {
            continue;
        }
        if let Some(anchored) = view.anchored_of(id) {
            live.insert(id);
            order.push((id, anchored));
        }
        stack.extend(view.children_of(id));
    }
    parts.retain(|id, _| live.contains(id));

    for (id, anchored) in order {
        let pose = view.world_cframe(id);
        let name = view.name_of(id);
        let part = parts.entry(id).or_insert_with(SimPart::new);
        if !part.adopted || pose != part.last_dom {
            // Sync-out: an external write landed (receive-point remap
            // before this phase, a script teleport, or gravity's step
            // earlier in this phase) — adopt the DOM pose as the sim
            // truth now, before stepping.
            part.pos = [pose[0] as f64, pose[1] as f64, pose[2] as f64];
            part.base = stored_cframe(engine, id, *cframe_name);
            part.rot_rows = rotation_rows(&part.base);
            part.last_dom = pose;
            part.adopted = true;
            if anchored {
                part.vel = [0.0; 3];
            }
            log.borrow_mut().push(format!("simhook adopt {name}"));
        }
        if anchored {
            // Anchored: adoption is the whole return path — the DOM
            // pose is final, never written back over.
            continue;
        }
        if !part.seeded {
            part.vel = [SEAM_DRIFT_X, 0.0, 0.0];
            part.seeded = true;
        }
        part.vel[1] -= GRAVITY * delta;
        part.pos = [
            part.pos[0] + part.vel[0] * delta,
            part.pos[1] + part.vel[1] * delta,
            part.pos[2] + part.vel[2] * delta,
        ];
        write_back(engine, id, *cframe_name, *velocity_name, part);
        part.last_dom = part.written_pose();
        log.borrow_mut().push(format!(
            "simhook step {name} y={:.2} vy={:.1}",
            part.pos[1], part.vel[1]
        ));
    }
}

/// The part's stored (local) CFrame property, or identity if unreadable.
fn stored_cframe(engine: &Rc<Engine>, packed: u64, cframe_name: NameId) -> CFrame {
    let id = unpack(packed);
    let stored = {
        let state = engine.state.borrow();
        state.dom.raw_get(id, cframe_name).cloned()
    };
    match stored {
        Some(Value::Dom(variant)) => match &*variant {
            Variant::CFrame(cf) => cf.clone(),
            _ => CFrame::new(Vector3::new(0.0, 0.0, 0.0), Matrix3::identity()),
        },
        _ => CFrame::new(Vector3::new(0.0, 0.0, 0.0), Matrix3::identity()),
    }
}

/// The rotation rows of `cf` in the scene view's 12-float layout.
fn rotation_rows(cf: &CFrame) -> [f32; 9] {
    let m = frame::to_affine(cf).matrix3;
    [
        m.x_axis.x, m.y_axis.x, m.z_axis.x,
        m.x_axis.y, m.y_axis.y, m.z_axis.y,
        m.x_axis.z, m.y_axis.z, m.z_axis.z,
    ]
}

/// The two-audience quiet write-back (§4.1 beat 3): the pose through
/// r-engine's own unsignalled store (no Changed events; script reads
/// then answer from this last write-back), and the reported velocity
/// scripts read back as AssemblyLinearVelocity. The network audience
/// (ownership poses → Msg::Physics) rides the production bridge; the
/// spike pair carries no client-owned replication to feed.
fn write_back(
    engine: &Rc<Engine>,
    packed: u64,
    cframe_name: NameId,
    velocity_name: NameId,
    part: &SimPart,
) {
    let id = unpack(packed);
    let mut affine = frame::to_affine(&part.base);
    affine.translation = affine
        .translation
        .with_x(part.pos[0] as f32)
        .with_y(part.pos[1] as f32)
        .with_z(part.pos[2] as f32);
    let pose = Value::Dom(Rc::new(Variant::CFrame(frame::from_affine(&affine))));
    let velocity = Value::Vector3(Vector3::new(
        part.vel[0] as f32,
        part.vel[1] as f32,
        part.vel[2] as f32,
    ));
    let mut state = engine.state.borrow_mut();
    let hooks = engine.hooks.borrow();
    r_engine::instance::raw_set_unsignalled(
        &mut state,
        &engine.reflection,
        &hooks,
        id,
        cframe_name,
        pose,
    );
    r_engine::instance::raw_set_unsignalled(
        &mut state,
        &engine.reflection,
        &hooks,
        id,
        velocity_name,
        velocity,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_loop::{Command, EngineHost, FrameOut};

    /// Server world: an anchored part to remap and a free part to
    /// drop, plus the Wire remote that stamps the anchored CFrame x.
    const SIM_SERVER: &str = r#"
local wire = Instance.new("RemoteEvent")
wire.Name = "Wire"
wire.Parent = game:GetService("ReplicatedStorage")
local remap = Instance.new("Part")
remap.Name = "RemapPart"
remap.Anchored = true
remap.CFrame = CFrame.new(1, 2, 3)
remap.Parent = workspace
local drop = Instance.new("Part")
drop.Name = "DropPart"
drop.Anchored = false
drop.CFrame = CFrame.new(0, 10, 0)
drop.Parent = workspace
wire.OnServerEvent:Connect(function(_, n)
    remap.CFrame = CFrame.new(n, 2, 3)
    print("server stamped " .. tostring(n))
end)
"#;

    /// Client witness: Heartbeat DOM reads of both parts, and
    /// CFrame changed-signal counters — the quietness control.
    const WATCH: &str = r#"
local remap = workspace:FindFirstChild("RemapPart")
local drop = workspace:FindFirstChild("DropPart")
remap:GetPropertyChangedSignal("CFrame"):Connect(function() print("changed remap") end)
drop:GetPropertyChangedSignal("CFrame"):Connect(function() print("changed drop") end)
game:GetService("RunService").Heartbeat:Connect(function()
    print(string.format("hb remap x=%.3f", remap.CFrame.X))
    print(string.format("hb drop x=%.3f y=%.3f vy=%.3f", drop.CFrame.X, drop.CFrame.Y, drop.AssemblyLinearVelocity.Y))
end)
print("watcher ready")
"#;

    const FIRE_STAMP: &str = r#"
local wire = game:GetService("ReplicatedStorage"):FindFirstChild("Wire")
wire:FireServer(5)
print("client fired stamp")
"#;

    const TELEPORT: &str = r#"
workspace:FindFirstChild("RemapPart").CFrame = CFrame.new(7, 2, 3)
print("teleported remap")
"#;

    /// Bounded frame receive: a wedged engine thread must fail this
    /// test with evidence (the lines collected so far), never hang
    /// the run. Frames publish per command batch, so 15 s of silence
    /// after a queued command means the thread is stuck.
    fn recv_bounded(host: &EngineHost, lines: &[String]) -> FrameOut {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            if let Some(out) = host.try_recv_frame() {
                return out;
            }
            if std::time::Instant::now() > deadline {
                panic!("no frame within 15s (engine thread wedged or starved?); last lines: {lines:?}");
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Drives up to `steps` frames into `lines`, stopping early when
    /// `done` holds. Returns whether it held. Each iteration queues
    /// a Step BEFORE receiving: the loop is command-driven (one
    /// advance per command batch), so a receive-first drain waits
    /// forever on an idle engine thread whenever the previous drain
    /// returned on its done-frame without queueing the next Step —
    /// the §4.1 test's post-teleport "wedge": engine idle on the
    /// command channel, test idle on the frame channel, both silent.
    /// A Step batched with an already-queued script costs nothing
    /// (the batch still advances once).
    fn drain(
        host: &EngineHost,
        lines: &mut Vec<String>,
        steps: usize,
        done: &dyn Fn(&[String]) -> bool,
    ) -> bool {
        for _ in 0..steps {
            host.send(Command::Step).unwrap();
            let out = recv_bounded(host, lines);
            lines.extend(out.output.iter().cloned());
            if done(lines) {
                return true;
            }
        }
        false
    }

    /// The (x, y, vy) series from the witness's `hb drop` lines.
    fn hb_drop(lines: &[String]) -> Vec<(f64, f64, f64)> {
        let mut out = Vec::new();
        for line in lines {
            if let Some(rest) = line.split("hb drop x=").nth(1) {
                let nums: Vec<f64> = rest
                    .split(|c: char| !c.is_ascii_digit() && c != '-' && c != '.')
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if nums.len() >= 3 {
                    out.push((nums[0], nums[1], nums[2]));
                }
            }
        }
        out
    }

    /// The §4.1 return path end to end on the real pair: a
    /// replication remap is adopted by the sim hook in the same frame
    /// (before Heartbeat reads it), a script teleport sticks on an
    /// anchored part (adopt-only), and a free part's stepped pose is
    /// written back quietly — Heartbeat observes it falling (+x drift
    /// from the hook, y from both integrators), its CFrame changed
    /// signal never fires, and AssemblyLinearVelocity reads back the
    /// downward velocity curve.
    #[test]
    fn simulation_hook_return_path() {
        let host = EngineHost::spawn(16, 16).expect("host spawns");
        host.send(Command::RunServerScript {
            name: "SimServer".into(),
            source: SIM_SERVER.into(),
        })
        .unwrap();
        host.send(Command::Step).unwrap();

        let mut lines: Vec<String> = Vec::new();
        let mut replicated = false;
        for _ in 0..16 {
            let out = recv_bounded(&host, &lines);
            lines.extend(out.output.iter().cloned());
            if out.frame.node_by_name("RemapPart").is_some()
                && out.frame.node_by_name("DropPart").is_some()
            {
                replicated = true;
                break;
            }
            host.send(Command::Step).unwrap();
        }
        assert!(replicated, "both parts replicated to the client");

        host.send(Command::RunClientScript {
            name: "Watch".into(),
            source: WATCH.into(),
        })
        .unwrap();
        assert!(
            drain(&host, &mut lines, 8, &|l| {
                l.iter().any(|x| x.contains("watcher ready"))
            }),
            "watcher connected: {lines:?}"
        );

        host.send(Command::RunClientScript {
            name: "FireStamp".into(),
            source: FIRE_STAMP.into(),
        })
        .unwrap();
        assert!(
            drain(&host, &mut lines, 24, &|l| {
                l.iter().any(|x| x.contains("hb remap x=5.000"))
            }),
            "server stamp x=5 reached Heartbeat reads: {lines:?}"
        );

        host.send(Command::RunClientScript {
            name: "Teleport".into(),
            source: TELEPORT.into(),
        })
        .unwrap();
        assert!(
            drain(&host, &mut lines, 24, &|l| {
                l.iter().any(|x| x.contains("hb remap x=7.000"))
            }),
            "script teleport x=7 reached Heartbeat reads: {lines:?}"
        );

        assert!(
            drain(&host, &mut lines, 40, &|l| {
                let d = hb_drop(l);
                d.len() >= 10 && d.last().is_some_and(|last| last.1 < 9.0)
            }),
            "drop part fell under the hook: {lines:?}"
        );

        let at = |needle: &str| lines.iter().position(|l| l.contains(needle));
        let (hb1, hb5, hb7) = (
            at("hb remap x=1.000").expect("hb saw initial x=1"),
            at("hb remap x=5.000").expect("hb saw stamped x=5"),
            at("hb remap x=7.000").expect("hb saw teleported x=7"),
        );
        assert!(
            lines[hb1..hb5]
                .iter()
                .any(|l| l.contains("simhook adopt RemapPart")),
            "remap adopted by the sim hook between replication landing and the Heartbeat read"
        );
        assert!(
            !lines.iter().any(|l| l.contains("changed drop")),
            "write-back is quiet: DropPart's CFrame signal never fired"
        );
        assert!(
            lines.iter().any(|l| l.contains("changed remap")),
            "control: signalled sets (replication, script) do fire Changed"
        );
        assert!(
            lines[hb7..]
                .iter()
                .all(|l| !l.contains("hb remap x=5.000")),
            "anchored teleport sticks: the hook adopts, never writes back"
        );

        let drops = hb_drop(&lines);
        assert!(drops.len() >= 8, "enough drop samples: {drops:?}");
        assert!(
            drops.windows(2).all(|w| w[1].1 < w[0].1),
            "y strictly falls (Heartbeat observes post-step DOM): {drops:?}"
        );
        assert!(
            drops.windows(2).all(|w| w[1].0 > w[0].0),
            "x strictly rises (the hook is the last writer; gravity never moves x): {drops:?}"
        );
        assert!(
            drops.iter().all(|d| d.2 < -0.5),
            "AssemblyLinearVelocity reads back the fall: {drops:?}"
        );
        assert!(
            drops.last().unwrap().2 < drops.first().unwrap().2 - 10.0,
            "velocity grows downward: {drops:?}"
        );
        assert!(
            lines.iter().any(|l| l.contains("simhook step DropPart")),
            "the hook's step envelope ran for DropPart"
        );

        host.finish().expect("engine thread joins cleanly");
    }
}
