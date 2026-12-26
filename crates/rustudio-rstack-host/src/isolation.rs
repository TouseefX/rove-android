//! §4.5 security boundary, spike side: two bare engine instances (a joined
//! game and the UniversalApp shell) must not see each other, and the game
//! instance must not reach the signed-in session surface.
//!
//! This is the spike-topology proof of the design's testing requirement:
//! in production the shell instance alone carries the session (through its
//! host-call allowlist) and the game instance's host-call surface is empty
//! by construction. Here neither instance has a session or host calls
//! registered yet, so the test pins the parts that must hold regardless —
//! instance isolation (separate DOMs/VMs, §4.5 rule 1) and no session
//! material reachable from a game script's Luau (rules 2–3, game side) —
//! while the shell-side allowlist assertions land with the UniversalApp
//! host port. The printed census along the way records how the game
//! instance's `AccountService` touch surfaces, per the census pattern.



/// Plants this instance's marker in its Workspace.
const PLANT_MARKER: &str = r#"
local p = Instance.new("Part")
p.Name = MARKER_NAME
p.Parent = workspace
"#;

/// The game instance's side of the boundary: session services unreachable,
/// no session material in Luau globals, no host-call surface, and the shell
/// instance's marker invisible. Any violation errors the chunk, which
/// `is_finished` surfaces as `Err`.
const GAME_ISOLATION_PROBE: &str = r#"
local function member(obj, name)
    local ok, v = pcall(function() return obj[name] end)
    if ok then return v end
    return nil
end

-- The signed-in session's service surface is not reachable. The touch
-- runs on its own thread because GetService may wait for a service that
-- never arrives for this instance: still-waiting after the bounded wait
-- below is a pass (the surface never materialized), a returned service
-- must carry no login members.
local touch = { done = false, ok = false, svc = nil }
task.spawn(function()
    local ok, svc = pcall(function() return game:GetService("AccountService") end)
    touch.done = true
    touch.ok = ok
    touch.svc = svc
end)
task.wait(0.5)
if touch.done and touch.ok and touch.svc ~= nil then
    assert(member(touch.svc, "MagicLogin") == nil, "game script reached AccountService.MagicLogin")
    assert(member(touch.svc, "Login") == nil, "game script reached AccountService.Login")
end

-- No session material sits in Luau-reachable globals.
for k in pairs(_G) do
    if type(k) == "string" then
        local lk = string.lower(k)
        assert(not string.find(lk, "token", 1, true), "global leaks token: " .. k)
        assert(not string.find(lk, "session", 1, true), "global leaks session: " .. k)
        assert(not string.find(lk, "cookie", 1, true), "global leaks cookie: " .. k)
        assert(not string.find(lk, "password", 1, true), "global leaks password: " .. k)
    end
end

-- The joined-game instance's host-call surface is empty.
assert(member(_G, "HostCall") == nil, "game script reached a host call")

-- The shell instance's world is not visible from here.
assert(
    workspace:FindFirstChild("ShellOnlyMarker", true) == nil,
    "game instance sees shell instance state"
)
"#;

/// The shell instance's side: it must not see the game's world either.
/// (Its session allowlist assertions arrive with the host port; the bare
/// spike shell registers no session at all.)
const SHELL_ISOLATION_PROBE: &str = r#"
assert(
    workspace:FindFirstChild("GameOnlyMarker", true) == nil,
    "shell instance sees game instance state"
)
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_client_engine;
    use crate::missing_census;
    use crate::scene::EngineDomView;
    use r_engine::mount::ProjectSpec;
    use r_engine::Emulator;
    use rustudio_scene_frame::SceneExtractor;

    fn run_ok(emulator: &Emulator, name: &str, source: &str) {
        let call = emulator
            .run(name, source)
            .expect("probe script runs on the emulator");
        // Probes may wait on virtual time (task.wait); advance boundedly
        // past it, then require a clean finish — a still-yielding call or
        // a script error both fail here with the probe's name attached.
        // run_until takes an absolute virtual time, and boot may already
        // have advanced the clock past any fixed bound — advance from
        // wherever the clock stands instead.
        let until = emulator.now() + 1.0;
        emulator
            .run_until(until)
            .expect("virtual time advances past the probe");
        match call.is_finished() {
            Ok(true) => {}
            Ok(false) => panic!("{name} did not finish within the virtual-time bound"),
            Err(e) => panic!("{name} failed: {e}"),
        }
        emulator.step(0.05).expect("frame steps");
    }

    #[test]
    fn game_and_shell_instances_are_isolated() {
        // Two bare client engines, the §4.5 topology: a joined game and
        // the UniversalApp shell, never one shared instance.
        let game_engine = boot_client_engine().expect("game engine boots");
        let shell_engine = boot_client_engine().expect("shell engine boots");
        let game = Emulator::start(game_engine.clone(), &ProjectSpec::default())
            .expect("game emulator starts");
        let shell = Emulator::start(shell_engine.clone(), &ProjectSpec::default())
            .expect("shell emulator starts");

        // Each instance plants its own marker.
        run_ok(
            &game,
            "PlantGameMarker",
            &PLANT_MARKER.replace("MARKER_NAME", "\"GameOnlyMarker\""),
        );
        run_ok(
            &shell,
            "PlantShellMarker",
            &PLANT_MARKER.replace("MARKER_NAME", "\"ShellOnlyMarker\""),
        );

        // Script-side boundary probes (errors fail is_finished).
        run_ok(&game, "GameIsolationProbe", GAME_ISOLATION_PROBE);
        run_ok(&shell, "ShellIsolationProbe", SHELL_ISOLATION_PROBE);

        eprintln!(
            "game instance census after isolation probes: {:?}",
            missing_census(&game_engine)
        );

        // Host-side cross-check through the scene contract: extraction is
        // ground truth for what each DOM actually holds.
        let game_view = EngineDomView::new(game_engine.clone());
        let shell_view = EngineDomView::new(shell_engine.clone());
        let mut game_extractor = SceneExtractor::new();
        let (game_frame, _) = game_extractor.refresh(&game_view);
        let mut shell_extractor = SceneExtractor::new();
        let (shell_frame, _) = shell_extractor.refresh(&shell_view);

        assert!(game_frame.node_by_name("GameOnlyMarker").is_some());
        assert!(
            shell_frame.node_by_name("GameOnlyMarker").is_none(),
            "shell DOM holds the game's marker"
        );
        assert!(shell_frame.node_by_name("ShellOnlyMarker").is_some());
        assert!(
            game_frame.node_by_name("ShellOnlyMarker").is_none(),
            "game DOM holds the shell's marker"
        );

        drop(game);
        drop(shell);
        game_engine.teardown();
        shell_engine.teardown();
    }
}
