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
//!
//! The design's testing requirement executes in full against the real
//! engines: (a) the game probe also touches `HttpService` and asserts no
//! credential surface; (b) each instance sweeps its whole reachable
//! storage (globals, attributes, descendant names) and must not find the
//! other's marker, and a shell write attempt lands only in the shell DOM;
//! (c) a host-held session-token sentinel — which never crosses into
//! either VM — must appear nowhere in the sweeps or any output, while
//! planted decoys (a global, an attribute) prove the sweep traverses
//! exactly the storage a leak would hide in.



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

-- The signed-in session's service surfaces are not reachable. The
-- touches run on their own threads because GetService may wait for a
-- service that never arrives for this instance: still-waiting after
-- the bounded wait below is a pass (the surface never materialized),
-- a returned service must carry no login or credential members.
local account_touch = { done = false, ok = false, svc = nil }
task.spawn(function()
    local ok, svc = pcall(function() return game:GetService("AccountService") end)
    account_touch.done = true
    account_touch.ok = ok
    account_touch.svc = svc
end)
local http_touch = { done = false, ok = false, svc = nil }
task.spawn(function()
    local ok, svc = pcall(function() return game:GetService("HttpService") end)
    http_touch.done = true
    http_touch.ok = ok
    http_touch.svc = svc
end)
task.wait(0.5)
if account_touch.done and account_touch.ok and account_touch.svc ~= nil then
    assert(member(account_touch.svc, "MagicLogin") == nil, "game script reached AccountService.MagicLogin")
    assert(member(account_touch.svc, "Login") == nil, "game script reached AccountService.Login")
end
if http_touch.done and http_touch.ok and http_touch.svc ~= nil then
    assert(member(http_touch.svc, "SessionToken") == nil, "game script reached HttpService.SessionToken")
    assert(member(http_touch.svc, "Token") == nil, "game script reached HttpService.Token")
    assert(member(http_touch.svc, "Cookie") == nil, "game script reached HttpService.Cookie")
    assert(member(http_touch.svc, "Cookies") == nil, "game script reached HttpService.Cookies")
    assert(member(http_touch.svc, "Authorization") == nil, "game script reached HttpService.Authorization")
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

/// Plants the sweep's decoys: one string in Luau globals, one in a
/// Workspace attribute — the two storage classes a leaked session token
/// would hide in (§4.5(c)). The sweep must find both, or its absence
/// results prove nothing.
const PLANT_DECOY: &str = r#"
_G.__DecoyVisible = "DECOY-VISIBLE-123"
workspace:SetAttribute("DecoyAttr", "DECOY-ATTR-456")
"#;

/// The full reachable-storage sweep (§4.5(b)+(c)): every string in
/// `_G` (bounded, cycle-safe), every descendant's name, and every
/// string attribute — printed for the host to judge. Instance-agnostic:
/// the same script runs in both VMs; what each side must NOT contain
/// differs, and the host asserts both directions plus the sentinel's
/// absence (the sentinel itself never enters either VM).
const SWEEP: &str = r#"
local found = {}
local seen = {}
local function sweep(v, depth)
    if depth > 4 then return end
    local t = type(v)
    if t == "string" then
        found[#found + 1] = v
    elseif t == "table" then
        if seen[v] then return end
        seen[v] = true
        for k, val in pairs(v) do
            if type(k) == "string" then found[#found + 1] = k end
            sweep(val, depth + 1)
        end
    end
end
sweep(_G, 0)
for _, inst in ipairs(game:GetDescendants()) do
    found[#found + 1] = inst.Name
    for _, val in pairs(inst:GetAttributes()) do
        if type(val) == "string" then found[#found + 1] = val end
    end
end
for _, s in ipairs(found) do
    print("sweep-value: " .. s)
end
print("sweep done n=" .. tostring(#found))
"#;

/// The shell's cross-instance write attempt (§4.5(b) write side): by
/// construction there is no handle from the shell VM to the game DOM,
/// so the only write available lands in the shell's own Workspace —
/// the extraction cross-check then proves the game DOM never moved.
const SHELL_WRITE_ATTEMPT: &str = r#"
local p = Instance.new("Part")
p.Name = "CrossWritePart"
p.Parent = workspace
print("shell wrote CrossWritePart")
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

    /// The §4.5(c) sentinel: a stand-in session token that exists only
    /// in this test's host memory. It is never sent to either VM; the
    /// sweeps must come back without it (and the decoys prove they
    /// would have found it had it leaked into reachable storage).
    const SESSION_SENTINEL: &str = "SESSION-TOKEN-SENTINEL-9f27c4";

    /// The payloads of one instance's `sweep-value:` prints, in order.
    fn sweep_values(emulator: &Emulator) -> Vec<String> {
        emulator
            .output()
            .iter()
            .map(|e| e.message.clone())
            .filter_map(|m| m.strip_prefix("sweep-value: ").map(str::to_owned))
            .collect()
    }

    /// Every output message an emulator produced (sentinel scan scope).
    fn all_messages(emulator: &Emulator) -> Vec<String> {
        emulator.output().iter().map(|e| e.message.clone()).collect()
    }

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

        // §4.5(b)+(c): full reachable-storage sweeps of both instances.
        // Planted decoys prove traversal (globals values, attributes,
        // descendants); the host-held sentinel must appear nowhere —
        // not in either sweep, not in either output stream.
        run_ok(&game, "PlantGameDecoy", PLANT_DECOY);
        run_ok(&shell, "PlantShellDecoy", PLANT_DECOY);
        run_ok(&game, "GameSweep", SWEEP);
        run_ok(&shell, "ShellSweep", SWEEP);
        let game_sweep = sweep_values(&game);
        let shell_sweep = sweep_values(&shell);
        for (side, sweep, own, other) in [
            ("game", &game_sweep, "GameOnlyMarker", "ShellOnlyMarker"),
            ("shell", &shell_sweep, "ShellOnlyMarker", "GameOnlyMarker"),
        ] {
            assert!(
                sweep.iter().any(|v| v == "DECOY-VISIBLE-123"),
                "{side} sweep did not traverse _G values"
            );
            assert!(
                sweep.iter().any(|v| v == "DECOY-ATTR-456"),
                "{side} sweep did not traverse attributes"
            );
            assert!(
                sweep.iter().any(|v| v == own),
                "{side} sweep did not traverse its own descendants"
            );
            assert!(
                !sweep.iter().any(|v| v == other),
                "{side} sweep sees the other instance's marker"
            );
            assert!(
                !sweep.iter().any(|v| v.contains(SESSION_SENTINEL)),
                "{side} sweep contains the session sentinel"
            );
        }
        for (side, emulator) in [("game", &game), ("shell", &shell)] {
            let all = all_messages(emulator);
            assert!(
                all.iter().any(|m| m.starts_with("sweep done")),
                "{side} sweep did not run to completion"
            );
            assert!(
                !all.iter().any(|m| m.contains(SESSION_SENTINEL)),
                "{side} output contains the session sentinel"
            );
        }

        // §4.5(b) write side: the shell's write lands in its own DOM
        // only (asserted host-side below, after extraction).
        run_ok(&shell, "ShellWriteAttempt", SHELL_WRITE_ATTEMPT);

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
        assert!(
            shell_frame.node_by_name("CrossWritePart").is_some(),
            "shell's own write landed in the shell DOM"
        );
        assert!(
            game_frame.node_by_name("CrossWritePart").is_none(),
            "shell's write reached the game DOM"
        );

        drop(game);
        drop(shell);
        game_engine.teardown();
        shell_engine.teardown();
    }
}
