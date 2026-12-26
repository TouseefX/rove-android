//! §4.5 security boundary, spike side: two bare engine instances (a joined
//! game and the UniversalApp shell) must not see each other, and the game
//! instance must not reach the signed-in session surface.
//!
//! This is the spike-topology proof of the design's testing requirement:
//! in production the shell instance alone carries the session (through its
//! host-call allowlist) and the game instance's host-call surface is empty
//! by construction. The test pins instance isolation (separate DOMs/VMs,
//! §4.5 rule 1), no session material reachable from a game script's Luau
//! (rules 2–3, game side), and the allowlist's per-instance shape: the
//! host registers `HostCall` on the shell's shared globals only, the shell
//! probe sees exactly the allowlisted calls, and the game probe — rerun
//! after registration — still sees nothing. The production host port
//! registers through its facades instead of direct shared-table writes
//! (D5); the boundary property is what is proven here. The printed census
//! along the way records how the game instance's `AccountService` touch
//! surfaces, per the census pattern.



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

/// The shell instance's side: it must not see the game's world either,
/// and it carries exactly its registered host-call allowlist — the
/// allowlisted call present and answering stub state (no session
/// material exists in the spike), non-allowlisted names absent.
const SHELL_ISOLATION_PROBE: &str = r#"
assert(
    workspace:FindFirstChild("GameOnlyMarker", true) == nil,
    "shell instance sees game instance state"
)

assert(type(HostCall) == "table", "shell instance carries its host-call allowlist")
assert(type(HostCall.SessionState) == "function", "allowlisted call present")
assert(HostCall.SessionState() == "signed-out", "stub session state, no material")
assert(HostCall.MagicLogin == nil, "non-allowlisted name absent from the surface")
assert(HostCall.GetToken == nil, "no token surface registered")
"#;

use r_engine::Emulator;

/// Registers the shell instance's host-call allowlist: a `HostCall`
/// table on the shell VM's shared globals carrying only the allowlisted
/// calls (here a `SessionState` stub reporting signed-out). Host-side
/// and per-instance by construction — the shared table is the engine's
/// own, so the game instance's surface stays empty. The production
/// host port registers through its facades instead (D5).
pub fn register_shell_allowlist(shell: &Emulator) -> Result<(), String> {
    let lua = &*shell.lua;
    let shared = shell
        .engine
        .lua
        .borrow()
        .shared_globals()
        .ok_or_else(|| "started engine has no shared globals".to_owned())?;
    let host_call = lua
        .create_table()
        .map_err(|e| format!("allowlist table: {e}"))?;
    let session_state = lua
        .create_function(
            |_: &r_engine::mlua::Lua, _: ()| -> Result<&'static str, r_engine::mlua::Error> {
                Ok("signed-out")
            },
        )
        .map_err(|e| format!("allowlist call: {e}"))?;
    host_call
        .set("SessionState", session_state)
        .map_err(|e| format!("allowlist entry: {e}"))?;
    shared
        .set("HostCall", host_call)
        .map_err(|e| format!("register allowlist: {e}"))?;
    Ok(())
}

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

        // Script-side boundary probes (errors fail is_finished): the
        // game side first, then the host registers the shell's allowlist
        // and the shell probe runs against it, then the game probe runs
        // AGAIN — registration is per-instance, so the game surface must
        // still be empty afterwards.
        run_ok(&game, "GameIsolationProbe", GAME_ISOLATION_PROBE);
        register_shell_allowlist(&shell).expect("shell allowlist registers");
        run_ok(&shell, "ShellIsolationProbe", SHELL_ISOLATION_PROBE);
        run_ok(&game, "GameIsolationProbePostRegister", GAME_ISOLATION_PROBE);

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
