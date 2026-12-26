//! §4.3 thread boundary, spike side: the production host-loop shape.
//!
//! The design's rule: the emulator is `!Send` (`Rc<Engine>` + `RefCell` +
//! mlua `Lua`), so it lives on ONE engine thread and only owned, plain
//! data crosses threads — here through two bounded std channels under
//! the same discipline the production `rustudio-bridge` journals enforce
//! (bounded, drops reported, never a stall). The bridge crate cannot
//! join this nested workspace's graph (workspace-inherited manifest,
//! root-workspace deps), so the spike carries the rule with std channels;
//! the production host swaps in `BoundedJournal` without changing the
//! shapes on either side.
//!
//! The engine thread owns a loopback pair (server + client engines via
//! `r_engine::loopback::start`) and a [`FramePump`] over the client:
//! inbound replication applies at the pair's receive point inside the
//! step, all `Msg` construction (loopback/`Bridge`, the pair's own
//! machinery) happens only there, and each frame publishes an owned
//! `SceneFrame` snapshot plus new output lines. Commands are plain
//! owned data: scripts to run on either side, normalized session input
//! events (fed to the GUI layer's `Input` — held for the frame's
//! `Phase::Input` step or dispatched, exactly as the session driver
//! feeds them; §4.4's spike step), and step ticks. The loop is
//! command-driven — one step per command batch — which keeps spike
//! tests deterministic without wall-clock pacing.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::thread::JoinHandle;

use r_engine::lua::globals::Call;
use r_engine::mount::ProjectSpec;
use r_engine::{Engine, Options, RunContext};
use r_interface::engine::GuiEngine;
use rustudio_scene_frame::SceneFrame;

use crate::scene::FramePump;

/// One plain-data command crossing INTO the engine thread (§4.3: owned
/// and `Send` — scripts are source strings, input is session JSON
/// events; no engine value ever crosses).
#[derive(Debug, Clone)]
pub enum Command {
    /// Run `source` as a script on the CLIENT engine.
    RunClientScript { name: String, source: String },
    /// Run `source` as a script on the SERVER peer (`Engine::run_on_server`).
    RunServerScript { name: String, source: String },
    /// One normalized session input event (the r-interface session JSON
    /// format: `{"type":"key","key":"Space","down":true}`,
    /// `{"type":"move","x":120,"y":80}`, ...), plain `Send` data. The
    /// engine thread feeds it to the GUI layer's `Input` exactly as the
    /// session driver does — held for the frame's `Phase::Input` step
    /// when the event kind requires it, dispatched immediately
    /// otherwise (§4.4's injection point).
    Input(serde_json::Value),
    /// Advance one frame (the loop steps once per command batch
    /// regardless; this exists so a bare step needs no script).
    Step,
}

/// One frame crossing OUT of the engine thread: owned snapshot data only.
#[derive(Debug, Clone)]
pub struct FrameOut {
    /// Monotonic publish counter; gaps are back-pressure drops.
    pub seq: u64,
    /// The client's extracted scene after this frame's step.
    pub frame: SceneFrame,
    /// Output lines the client emulator produced (plus command failures)
    /// since the last publish.
    pub output: Vec<String>,
}

/// The engine-thread host. [`finish`](EngineHost::finish) closes the
/// command journal and joins the thread, which tears the pair down on
/// its own thread.
pub struct EngineHost {
    commands: Option<SyncSender<Command>>,
    frames: Receiver<FrameOut>,
    handle: Option<JoinHandle<Result<(), String>>>,
}

impl EngineHost {
    /// Spawns the engine thread with bounded journals of the given
    /// capacities (command journal, frame journal).
    pub fn spawn(command_capacity: usize, frame_capacity: usize) -> Result<Self, String> {
        let (cmd_tx, cmd_rx) = sync_channel(command_capacity);
        let (frame_tx, frame_rx) = sync_channel(frame_capacity);
        let handle = std::thread::spawn(move || run_loop(cmd_rx, frame_tx));
        Ok(Self {
            commands: Some(cmd_tx),
            frames: frame_rx,
            handle: Some(handle),
        })
    }

    /// Queues a command (blocks while the command journal is full — the
    /// caller budgets, as the production journal contract requires).
    pub fn send(&self, command: Command) -> Result<(), String> {
        self.commands
            .as_ref()
            .expect("host not finished")
            .send(command)
            .map_err(|_| "engine thread closed".to_owned())
    }

    /// Non-blocking frame drain: `None` when no frame is published yet.
    pub fn try_recv_frame(&self) -> Option<FrameOut> {
        self.frames.try_recv().ok()
    }

    /// Blocking frame wait (tests budget a bounded number of steps).
    pub fn recv_frame(&self) -> Option<FrameOut> {
        self.frames.recv().ok()
    }

    /// Closes the command journal and joins the engine thread.
    pub fn finish(mut self) -> Result<(), String> {
        drop(self.commands.take());
        match self.handle.take() {
            Some(handle) => handle
                .join()
                .map_err(|_| "engine thread panicked".to_owned())?,
            None => Ok(()),
        }
    }
}

/// The loopback pair's engine factory: r-interface's `new_engine` (GUI
/// layer on the client) plus the phone profile on client engines —
/// `boot_client_engine`'s boot, per side.
fn engine_factory(options: Options) -> Result<Rc<Engine>, String> {
    let engine = r_interface::engine::new_engine(options)?;
    if engine.options.run_context == RunContext::Client {
        crate::apply_phone_profile(&engine)?;
    }
    Ok(engine)
}

fn run_loop(rx: Receiver<Command>, frame_tx: SyncSender<FrameOut>) -> Result<(), String> {
    // Boot the pair as a joined game boots: play-mode client options
    // (side_options derives the server's), phone profile via the factory.
    let mut options = Options::default();
    options.run_context = RunContext::Client;
    options.studio = false;
    options.mode = "play".into();
    let client = r_engine::loopback::start(
        &engine_factory,
        &options,
        &ProjectSpec::default(),
        r_engine::loopback::Spec::default(),
        &|_, _| {},
    )?;
    r_engine::loopback::join(&*client.lua, &client.engine)?;
    let engine = client.engine.clone();
    let mut pump = FramePump::from_emulator(engine.clone(), client);

    // §4.1: the Phase::Simulation return-path hook lives on the engine
    // thread with everything else; its evidence lines drain into the
    // frame output below.
    let sim_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    crate::simulation::install_simulation_hook(&engine, Rc::clone(&sim_log));

    let mut seq = 0u64;
    let mut last_frame: Option<SceneFrame> = None;
    let mut output_seen = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut commands = rx.iter();
    'outer: loop {
        // Block for the first command of a batch, apply it, then drain
        // whatever else is already queued — one step per batch keeps the
        // cadence host-driven and deterministic for tests. The iterator
        // ends when every sender is gone: that is the shutdown signal.
        let Some(first) = commands.next() else {
            break;
        };
        apply(&mut pump, &engine, first, &mut failures);
        while let Ok(cmd) = rx.try_recv() {
            apply(&mut pump, &engine, cmd, &mut failures);
        }
        let (frame, _) = match pump.advance(1.0 / 60.0) {
            Ok(pair) => pair,
            Err(e) => {
                // Surface the failure as evidence instead of exiting
                // silently: the test thread is awaiting this frame,
                // and a silent exit reads exactly like a wedge.
                let msg = format!("advance failed: {e}");
                eprintln!("run_loop: {msg}");
                if let Some(frame) = last_frame.clone() {
                    failures.push(msg);
                    let mut lines: Vec<String> = failures.drain(..).collect();
                    lines.extend(sim_log.borrow_mut().drain(..));
                    seq += 1;
                    let _ = frame_tx.try_send(FrameOut {
                        seq,
                        frame,
                        output: lines,
                    });
                }
                break;
            }
        };
        let frame = frame.clone();
        last_frame = Some(frame.clone());
        seq += 1;
        let entries = pump.emulator().output();
        let mut lines: Vec<String> = failures.drain(..).collect();
        lines.extend(sim_log.borrow_mut().drain(..));
        lines.extend(
            entries
                .iter()
                .skip(output_seen)
                .map(|e| format!("{}: {}", e.kind, e.message)),
        );
        output_seen = entries.len();
        let out = FrameOut {
            seq,
            frame,
            output: lines,
        };
        match frame_tx.try_send(out) {
            Ok(()) => {}
            // Back-pressure: the frame is dropped, never stalled on (§4.3).
            Err(TrySendError::Full(_)) => {}
            Err(TrySendError::Disconnected(_)) => break 'outer,
        }
    }
    pump.finish();
    Ok(())
}

/// Applies one command on the engine thread. Script failures are
/// reported through the next frame's output lines, never panicked.
fn apply(
    pump: &mut FramePump,
    engine: &Rc<Engine>,
    command: Command,
    failures: &mut Vec<String>,
) {
    match command {
        Command::RunClientScript { name, source } => {
            report(pump.run_script(&name, &source), &name, failures);
        }
        Command::RunServerScript { name, source } => {
            report(engine.run_on_server(&name, &source), &name, failures);
        }
        Command::Input(event) => {
            // The session driver's own feed: hold the event for the
            // frame's Phase::Input step when its kind requires it,
            // dispatch it now otherwise. Injection happens on this
            // thread, where the input layer's hooks consume it.
            let input = engine.input().borrow().clone();
            match input {
                Some(input) => {
                    if !input.hold(engine, &event) {
                        if let Err(e) = input.dispatch(&*pump.emulator().lua, engine, &event) {
                            failures.push(format!("input dispatch failed: {e}"));
                        }
                    }
                }
                None => {
                    failures.push("input event with no GUI input layer installed".into());
                }
            }
        }
        Command::Step => {}
    }
}

/// Records a script call's outcome: a spawn error or a finished-with-error
/// chunk becomes a failure line; a still-yielding call is not a failure
/// (it resumes on later steps).
fn report(call: Result<Call, String>, name: &str, failures: &mut Vec<String>) {
    match call {
        Ok(call) => {
            if let Err(e) = call.is_finished() {
                failures.push(format!("{name} failed: {e}"));
            }
        }
        Err(e) => failures.push(format!("{name} failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Server-side world: a replicated Part to watch and a RemoteEvent
    /// whose handler stamps the Part's CFrame x from 1 to 9 and prints.
    const SERVER_SETUP: &str = r#"
local rs = game:GetService("ReplicatedStorage")
local wire = Instance.new("RemoteEvent")
wire.Name = "Wire"
wire.Parent = rs
local part = Instance.new("Part")
part.Name = "SrvPart"
part.CFrame = CFrame.new(1, 2, 3)
part.Anchored = true
part.Parent = workspace
wire.OnServerEvent:Connect(function(_, n)
    part.CFrame = CFrame.new(9, 2, 3)
    print("server stamped " .. tostring(n))
end)
"#;

    /// Client-side: fire the replicated remote once it has arrived.
    const CLIENT_FIRE: &str = r#"
local wire = game:GetService("ReplicatedStorage"):FindFirstChild("Wire")
if wire then
    wire:FireServer(7)
    print("client fired")
else
    print("client wire missing")
end
"#;

    /// Client-side (§4.4 proof): observe the GUI input layer's UIS
    /// signals. The injected key events must surface here as
    /// InputBegan/InputEnded for Space.
    const UIS_LISTEN: &str = r#"
local uis = game:GetService("UserInputService")
uis.InputBegan:Connect(function(input)
    print("uis began " .. input.KeyCode.Name)
end)
uis.InputEnded:Connect(function(input)
    print("uis ended " .. input.KeyCode.Name)
end)
print("uis listener ready")
"#;

    /// The §4.3 loop end to end on the real pair: commands cross in as
    /// plain data, replication applies at the receive point (server
    /// creation reaches client extraction), the client→server remote
    /// round-trips (client fire stamps the server part, client extracts
    /// x=9), and a session key event (§4.4) fed through the command
    /// journal reaches the real GUI input layer — the client's UIS
    /// listener sees InputBegan/InputEnded — all with the engine
    /// confined to its thread.
    #[test]
    fn engine_thread_loop_replicates_round_trip_and_injects_input() {
        let host = EngineHost::spawn(16, 8).expect("host spawns");
        host.send(Command::RunServerScript {
            name: "ServerSetup".into(),
            source: SERVER_SETUP.into(),
        })
        .expect("setup queued");
        host.send(Command::Step).unwrap();

        // Drain until the server-created Part replicates to the client.
        let mut saw_part = false;
        for _ in 0..12 {
            let out = host.recv_frame().expect("frame published");
            if out.frame.node_by_name("SrvPart").is_some() {
                saw_part = true;
                break;
            }
            host.send(Command::Step).unwrap();
        }
        assert!(
            saw_part,
            "server-created part reached client extraction on the engine thread"
        );

        // §4.4: plain-data session key events cross the journal; the
        // engine thread feeds them to the GUI input layer (held for
        // Phase::Input per the session driver's own rule), and the
        // client's UIS listener observes the press and release.
        host.send(Command::RunClientScript {
            name: "UisListen".into(),
            source: UIS_LISTEN.into(),
        })
        .unwrap();
        host.send(Command::Input(serde_json::json!({
            "type": "key", "key": "Space", "down": true
        })))
        .unwrap();
        host.send(Command::Input(serde_json::json!({
            "type": "key", "key": "Space", "down": false
        })))
        .unwrap();
        host.send(Command::RunClientScript {
            name: "ClientFire".into(),
            source: CLIENT_FIRE.into(),
        })
        .unwrap();

        let mut stamped = false;
        let mut lines: Vec<String> = Vec::new();
        for _ in 0..16 {
            let out = host.recv_frame().expect("frame published");
            lines.extend(out.output.iter().cloned());
            if let Some(p) = out.frame.node_by_name("SrvPart") {
                if (p.world_cframe[0] - 9.0).abs() < 0.001 {
                    stamped = true;
                }
            }
            let began = lines.iter().any(|l| l.contains("uis began Space"));
            let ended = lines.iter().any(|l| l.contains("uis ended Space"));
            if stamped && began && ended {
                break;
            }
            host.send(Command::Step).unwrap();
        }
        assert!(
            lines.iter().any(|l| l.contains("uis began Space")),
            "UIS InputBegan observed for the injected Space press: {lines:?}"
        );
        assert!(
            lines.iter().any(|l| l.contains("uis ended Space")),
            "UIS InputEnded observed for the injected Space release: {lines:?}"
        );
        assert!(
            stamped,
            "client FireServer round-tripped: server stamped the part, client extracted x=9"
        );
        host.finish().expect("engine thread joins cleanly");
    }

    /// Back-pressure: a rendezvous-sized frame journal drops every
    /// publish (no consumer waiting); the engine thread must keep
    /// cycling through commands and finish cleanly, never stalling.
    #[test]
    fn full_frame_journal_drops_without_stalling_the_engine() {
        let host = EngineHost::spawn(16, 0).expect("host spawns");
        for _ in 0..4 {
            host.send(Command::Step).unwrap();
        }
        host.finish()
            .expect("engine thread joins despite dropped frames");
    }
}
