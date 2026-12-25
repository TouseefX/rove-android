# Design: rove-android × r-engine / r-interface hybrid client

**Status:** converged design, all seams verified against source at HEAD on 2026-12-25.
**Repos inspected:** `TouseefX/rove-android`, `rustudio-org/rustudio` (upstream), `Anime-Vanguards/r-engine`, `Anime-Vanguards/r-interface`, `Anime-Vanguards/r-object` (cloned in workspace: `r-engine/`, `r-interface/`, `rove-android/`, `rustudio/`).

## 1. Goal

Replace rustudio-engine's Luau API/simulation backend with **r-engine** and its Roblox 2D GUI pipeline with **r-interface's engine layer**, while keeping rove-android's own: the **3D renderer (rustudio-render)**, **decompile-corrected physics (rustudio-physics)**, **audio**, **terrain decoding**, **Android shell/IME/WebView bridges**, **account/hidden services for UniversalApp**, the **luaur pure-Rust Luau VM**, and the **rove transport/bridges** for joining real Roblox servers.

Result: a Roblox client for Android whose every subsystem is the highest-parity option available.

## 2. Why this combination — parity evidence

r-engine's own parity dashboard (https://oss.vanguards.gg/r-engine/, fetched 2026-12-25):

| Category | Matches | Differs | Not measured | Rate |
|---|---|---|---|---|
| Script API | 3,921 | 89 | 47 | ~98% |
| Networking | 371 | 2 | 9 | ~99.5% |
| **Physics (total)** | **241** | **702** | **30** | **24.7%** |

Physics breakdown is sharply split (https://oss.vanguards.gg/r-engine/physics/):

- **Documented/recorded contract ≈ 100%**: joint constraints 63/1, mover constraints 25/0, assemblies & mass 16/0, spatial queries 13/0, collisions 13/0, character controllers 15/2, humanoids & seats 6/0.
- **Solver dynamics ≈ 0–5%**: friction 0/59, falling parts 0/56, part shapes 0/40, gravity 1/19, bouncing 2/18, stacking 0/13, characters 0/16, humanoid one-rule-at-a-time 2/98, constraints one-at-a-time 1/64.

r-interface: 99.99994% pixel match vs Studio across 44 live-game stories (maintainer README, 2026-09-30).
rustudio-physics (fork): decompile-derived corrections from the real client — see §5, D4.

**Conclusion:** take r-engine for what it scores ~98–100% on (script API, replication, physics *contract*); keep the fork for what it owns (physics *dynamics*, 3D, terrain, audio, Android, services). The hybrid is the parity-maximal composition on every axis.

## 3. Architecture

```
┌ Android UI/input thread ──────────────────────────────────────────────┐
│ touch (fingers 0–9), keys, IME composition (ImeBridge), mouse/lock     │
│ → input event queue (plain data)          ↑ presented frames/surface   │
└──────────────│─────────────────────────────────────────▲───────────────┘
               ▼                                         │
┌ Engine thread (owns r-engine Emulator — !Send, single-threaded) ──────┴┐
│ RunContext::Client + ClientProfile populated from rove auth           │
│ GuiLayer (r-interface engine layer) installed on the engine            │
│ per frame (engine-measured order, verified in src/scheduler.rs —      │
│ the scheduler owns this sequence; the host only acts at the named    │
│ points, never reorders them):                                        │
│  1. frame start: wait() resumptions → inbound journal drained →      │
│     Msg constructed HERE (Str = Rc<[u8]>: never on the network       │
│     thread) → replicate::apply at the engine's own receive point     │
│     (src/scheduler.rs:3583, "after the legacy wait() resumptions     │
│     and before PreAnimation")                                        │
│  2. PreAnimation → Stepped/PreSimulation → simulation step:          │
│     Phase::Simulation hook → rustudio-physics authoritative (D4):   │
│     sync-out DOM→physics world; step; write-back (two audiences,     │
│     §4.1) → PostSimulation                                           │
│  3. Phase::Heartbeat → scripts' Heartbeat runs and sees              │
│     post-physics state, as on a real client                          │
│  4. Phase::Input — host injects normalized input here (measured      │
│     order: MouseEnter, InputBegan, GuiState, UIS.InputChanged        │
│     before bindings); engine/input/ does hit-test → GuiState →        │
│     TextBox sink, then UIS/ContextActionService/PlayerModule         │
│  5. render-step bindings (RenderStepped) → Tween → RenderEvents →    │
│     PreRender → Render                                               │
│  6. after step() returns (host-side): drain Bridge::outgoing(Client) │
│     → outbound journal (remotes, Msg::Physics, Msg::Tool); publish   │
│     frame snapshot: version-keyed scene extraction (§4.2) + laid-out  │
│     GUI scene + sound state — frame-behind pipeline                   │
└───────│──────────────────────────────────▲────────────────────────────┘
        ▼                                  │
┌ Network session thread(s) — rove transport (exists) ──────────────────┐
│ QUIC/WebTransport, gamejoin, auth. IN: Roblox packets → rove decoder   │
│ → owned replication events → bounded journal. OUT: journal → encode →  │
│ send. Boundary carries plain owned data only. Reuses the fork's        │
│ proven bounded, journalled bridge pattern (rustudio-live), with the    │
│ consumer changed: Msg construction + replicate::apply instead of       │
│ rustudio DataModel mutations.                                          │
└───────────────────────────────────────────────────────────────────────┘
┌ Render thread — rustudio-render (wgpu 30) + egui shell ───────────────┐
│ consumes last published snapshot: 3D scene (incl. terrain decoded by   │
│ rustudio's SmoothGrid pipeline) + r-interface GUI scene rasterized by  │
│ rustudio's GUI + shell chrome → present                                │
└───────────────────────────────────────────────────────────────────────┘
```

## 4. Key contracts

### 4.0 One owner per behaviour

Every behaviour in the system has **exactly one owner component**. The owner implements it; everything else is forbidden from implementing a parallel version and must go through the owner's named interface. "Both sides do it and we reconcile" is not allowed anywhere in this design. Where the fork's decompile and r-engine's probes disagree about a behaviour, the *owner* re-probes the real client and implements the result once — the non-owner never carries its own copy.

| Behaviour | Sole owner | Explicitly not the owner |
|---|---|---|
| Luau execution, VM semantics, work clock | r-engine on the luaur backend (D5) | rustudio-vm, rustudio-engine runtime |
| Script-visible instance/service semantics, signals, scheduler phases, receive-point ordering | r-engine | rustudio-engine |
| Roblox wire decode (packets → replication events), auth, gamejoin | rove / rustudio-join | r-engine (its `Msg` is internal, never a wire format), rustudio-live |
| Replication application to the client DOM (events → instance ops, remote delivery, receive order) | r-engine (`replicate::apply`) | rustudio-live's DataModel bridge |
| Physics **dynamics** (integration, contacts, humanoid motion) | rustudio-physics on its **rapier backend** (D4, §4.1) | r-engine `world/physics` (disabled: `Options.physics = false`); the fork's Studio-solver port and `studio-nextgen` (parity CI only until fixed — §4.1) |
| Physics **script-visible contract** (Humanoid property/event semantics, ownership grant timing, seat/death rules, assembly/mass readback rules) | r-engine's services/world layer | rustudio-physics — it *reports state across the §4.1 interface* and never fires script-visible events itself |
| Spatial queries: API + result semantics | r-engine | — |
| Spatial queries: execution against the live collision world | rustudio-physics (delegated interface, consumed by the row above) | r-engine's own query execution (bypassed) |
| Terrain voxel storage + replication | r-engine DOM (`Terrain` instance, `Msg::Terrain`) | — |
| Terrain SmoothGrid decode + voxel rendering | rustudio-core + rustudio-render | r-engine, r-object |
| 3D scene rendering, lighting, effects | rustudio-render | r-object |
| Roblox 2D GUI layout, text shaping, GUI input semantics | r-interface engine layer (D6) | rustudio's GUI code for these concerns |
| GUI rasterization + app-shell chrome | rustudio GUI (wgpu 30) | r-interface's `render/` module (never instantiated) |
| Sound instance semantics + clock | r-engine | — |
| Audio mixing/output | rustudio audio | r-engine (no audible output) |
| Input device semantics + consumption order | r-engine input layer + r-interface engine input (GUI) | — |
| Platform event capture, IME, surface lifecycle | Android shell (fork) | — |
| Signed-in session, account services, host calls, HTTP | host layer (fork) — security rules in §4.5 | **any engine instance running game scripts** (§4.5) |
| Thread journals between engine/network/render | the new bridge crate (§4.3) | ad-hoc shared state |

### 4.1 Physics return path (decision D4: rustudio-physics authoritative)

**Backend decision — rapier.** rustudio-physics carries three solver paths (`RUSTUDIO_SOLVER`, read once per process; env → saved setting → default): unset/`studio` = the ported Studio solver (the fork's *default*; its intended end state, decompile provenance), `studio-nextgen`, and `rapier` ("the old physics" in the fork's own words). Spike A measured all three against recorded Studio takes: **rapier is the only backend that reproduced Studio free flight and impulse response within take-to-take variance**, while the Studio port carries the sleep/wake integration bug (−2.4525 studs/s), DOM readback stutter, and `studio-nextgen` has no contact implementation at all (bodies fall through geometry). Therefore D4 runs the fork's patched **rapier3d/parry3d backend**. The Studio-solver port stays out of the client and runs only in parity CI; it becomes the default backend only when its three reported bugs are fixed and it re-passes the same five fixtures at rapier-level agreement. Selection: the hybrid sets `RUSTUDIO_SOLVER=rapier` at process init; production sets the saved `solver` setting. This resolves the backend question left open by the original D4 wording.

Hook: `scheduler::add_idle_hook(Phase::Simulation, ...)` (pub; the mechanism r-engine's own world step uses — `services/mod.rs:1772`, `world/camera.rs:738`).

**The return path, in the exact frame order of §3** (same numbers, same phases — this is the order, not a second opinion about it):

1. **At the receive point (§3 step 1, frame start, before PreAnimation):** inbound replication is applied by `replicate::apply` — and server-owned CFrames / ownership grants land in the DOM here **and remap the physics world in the same step** (teleports, ownership changes), *before* this frame's simulation, never after.
2. **During the frame (§3 steps 2–5):** script writes that change physical state (teleports, assembly property edits) put the affected instances in a **dirty set**; they never step physics directly. Script *reads* of physical state are answered from the DOM, which always holds the last write-back.
3. **At `Phase::Simulation` (§3 step 2 — the simulation step is early in the frame, before Heartbeat; it is NOT "after the Luau step"):** sync-out the dirty set DOM→physics world (quiet: part CFrames, joints, assemblies via `world_cframe()`, `transformed_world_cframe()` — pub), step rustudio-physics (rapier backend; HUMAN:: state machine, 240 Hz rules, measured constants), then **write-back, two audiences** (all script-visible effects go *through r-engine's own machinery* — per §4.0, rustudio-physics reports state and never fires script-visible events itself):
   - **DOM/engine state:** quiet transform sets (same quiet semantics as `Msg::Prop { quiet: true }`); **per-part velocity bodies** held by `world/gravity.rs` for `AssemblyLinearVelocity`/`RotVelocity` readback; Humanoid states reported to the engine's Humanoid service, which owns the properties/events; touch contacts reported into `world/part_sensor.rs`; character sound triggers handed to `world/character_sounds.rs`; SeatWeld/Occupant transitions through the engine's seat rules. → then PostSimulation, and Heartbeat handlers (§3 step 3) observe post-physics state, as on a real client.
   - **network:** ownership poses → `Msg::Physics` → `outgoing(Side::Client)` → rove (drained after the frame, §3 step 6).

Disagreement rule (per §4.0): where the fork's decompiles (0.735–0.744) and r-engine's probes (0.747–0.751) disagree about a behaviour, the behaviour's **sole owner** re-probes the real client and implements the result once; no parallel fallback in the non-owner.

r-engine keeps the physics *contract* layer (its dashboard ≈ 100% there): ownership grant timing, assembly readback semantics, seat replication order, spatial query API — with query *execution* delegated to rustudio-physics's collision world.

### 4.2 Scene extraction (pull-based, not delta-based)

The recorder's `LiveDeltaFrame` hand-off is an internal seam shaped for r-object — **demoted to optional optimization**. Load-bearing path: rustudio-render retargets its existing DataModel traversal onto r-engine's DOM + world, keyed on the DOM's change versions (all pub, `src/dom.rs`): per-instance `version`, `child_version`, property-cache version, global `structure_version`, `write_version`, `direct_version`, `name_version`. World reads: `world_cframe`, `transformed_world_cframe`, particle `emission(...)`, terrain accessors (`world/mod.rs`). GUI: r-engine computes layout in-engine (`Engine::layout()`, `r_engine::gui::{layout, styled, ...}`); r-interface's `engine/export` produces rects/glyphs/draw-order/per-frame retained deltas — pure CPU — which rustudio's GUI rasterizes.

### 4.3 Thread boundary rule

`Emulator` holds `Rc<Engine>` + `RefCell` + mlua `Lua` → **!Send, single-threaded**. `Str` is `Rc<[u8]>` (`value.rs:18`) → `Msg`/`Value` not Send. Therefore: all thread boundaries carry plain owned data (rove decoded events, serialized input, frame snapshots) through bounded journals; `Msg` construction happens only on the engine thread.

### 4.4 Input pipeline (closed loop)

Android events → normalized client input (reference: r-interface `native/src/play/window.rs`, measured "as a Roblox client takes it") → `Phase::Input` injection → engine-side consumption order (`engine/input/`: hit, GuiState, textbox sink; then scripts with `gameProcessedEvent`) → PlayerModule camera/character → `Player:Move` → humanoid/physics → ownership → outbound journal → server. IME composition → `engine/input/textbox.rs` + `services/text_focus.rs`. Mouse-lock deltas (`MouseBehavior.LockCenter`, measured in `play/window.rs`) for DeX/desktop.

### 4.5 Security boundary: the signed-in session and host calls

**The rule:** game scripts must never be able to reach the signed-in HTTP session, `AccountService`, or the host calls. The session belongs to the host layer alone; engines running untrusted content get no path to it.

Enforcement, using r-engine's own identity/capability system (verified in `Options`: identity 2 = game script, 4 = command bar, 5 = plugin, each with a distinct capability set):

1. **Two engine instances, never one.** The UniversalApp shell runs in its *own* engine instance (own DataModel, own Luau VM) exactly as `universal_app.rs` does today ("its own Runtime/Document"). A joined game runs in a *separate* engine instance. No DOM, VM, or signal object is shared between them.
2. **The session lives only in the host layer.** Auth tokens, the HTTP client, and `services_http`'s internal path are host-owned objects. They are never placed in any DOM property, attribute, or Luau-reachable global of any engine instance.
3. **Host calls are an allowlist, per instance.** The UniversalApp instance may reach exactly: session-scoped HTTP (for its own endpoints), `AccountService.MagicLogin`, `ExperienceService.LaunchExperience` — through `hostcall.rs`, which polls only what the host registers for *that* instance. The joined-game instance's hostcall surface is empty: its `GetService("AccountService")` must fail as it does on a real client (r-engine reports the unemulated member and returns a stand-in/nil), its `HttpService` must not carry the session's cookies or credentials, and no HostCall of any kind is routed to the session layer from it.
4. **Identity separation.** UniversalApp's signature-verified scripts run at a trusted identity inside their instance; game scripts run at game identity in theirs. Capabilities are granted per instance at construction, never widened at runtime.

**Testing requirement (part of the port, not after it):** automated negative isolation tests, run in CI from the first UniversalApp-hosting commit: (a) a LocalScript in a joined-game instance attempting `AccountService`, the internal HTTP path, and each host call — all must fail exactly as on a real Roblox client, with the failures asserted; (b) a UniversalApp-instance script attempting to read or write the joined game's instance state — must fail; (c) the session token must not be observable from any Luau-reachable storage in either instance (property/attribute/global sweep). The port is not "done" until these pass.

## 5. Decision ledger

| # | Decision | Rationale (verified) |
|---|---|---|
| D1 | Backend = r-engine, `RunContext::Client` (default) + `ClientProfile::set_profile` from rove auth (`phone` preset exists) | Client-only run context is first-class; profile is "the only source of what scripts read about who plays" (`client_profile.rs`) |
| D2 | Replication = give r-engine's `Bridge` a real network: rove decoded events → `Msg` → `replicate::apply`; `outgoing(Side::Client)` → rove | `Msg` vocabulary mirrors real Roblox network semantics (incl. CFrame 15-bit quaternion quantization, physics ownership `Msg::Physics`, `Msg::Terrain`); `Bridge` has latency sim + server↔client `Ids` map; receive-point semantics measured vs Studio; all modules pub (`src/loopback/{bridge,replicate,remotes,wire}.rs`) |
| D3 | UniversalApp stays alive by porting the fork's host shim + services into r-engine, not by expecting r-engine to run it cold | `universal_app.rs` (886 lines): pinned Player deployment fetch (SHA-256), signature-checked scripts, `LuaAppStarterScript` in own Runtime/Document, CoreGui.App via Roact, HTTP via signed-in session; host requests `ExperienceService.LaunchExperience`, `AccountService.MagicLogin` → r-engine `hostcall.rs` (`Context.HostCall`) is the designed slot; custom services via reflection merge + Luau stubs + Layers (`Engine::with_layers`, `Layer`, `Extension`) |
| D4 | Physics = **rustudio-physics authoritative** on its **rapier3d backend** (`RUSTUDIO_SOLVER=rapier`); r-engine supplies the contract layer | r-engine physics 24.7% (dynamics ≈ 0–5%); fork's solver carries decompile-derived corrections found **only in rove-android** (verified absent upstream): `HUMAN::` state machine from 0.744.0.7441077 (`humanoid.rs`), 0.735 ISR Motor6D replication decode (`client_joints.rs`), 1.06× jump factor, 240 Hz rules; `docs/MECHANICS.md` is a "Read from Studio's program" ledger incl. x86 disassembly searches. **Backend named per Spike A (§4.1):** rapier reproduced Studio free flight + impulse within take noise; the default Studio-solver port carries the sleep/wake bug (−2.4525 studs/s) + readback stutter and `studio-nextgen` has no contact — the Studio port runs only in parity CI until fixed |
| D5 | VM = luaur via the fork's mlua facade swapped into r-engine | `rustudio-vm` is a source-compatible mlua 0.12 facade (`mlua = { package = "rustudio-vm" }`); r-engine pins `mlua = "=0.12.2"`, both repos vendor `mlua-sys 0.13.0` — near drop-in. luaur = pure-Rust Luau VM with **native JIT on x64/arm64 including Android**. What this buys: no C++ build for the *Luau VM itself*, and JIT on ARM phones. What it does **not** buy: dropping the NDK. D6's engine layer compiles FreeType 2.14.2 from source (C), and rustudio-core pulls other C crates (zstd) — **the NDK C toolchain remains required for any Android build**, and arm32 therefore remains an open risk, not a solved one (§8). Work item: expose r-engine's patched-VM hooks (instruction/work-clock pricing, interrupt) on the luaur backend. Also note: the dependency graph can contain only **one** `luau0-src`/`mlua-sys` (both projects patch the same crate names differently) — so this decision must be settled **before** integration code lands, not after (§7) |
| D6 | 2D GUI = r-interface's **engine layer** inside rustudio's GUI system (not r-interface's renderer) | `engine/`, `glyphs`, `scene`, `presentation` compile unconditionally with **zero wgpu references** (verified by grep); GuiLayer = layout + OpenType text (FreeType compiled in) + input + scene export, platform/renderer-agnostic. Dissolves the wgpu 27 vs 30 blocker (no renderer port needed; wgpu 27 enters the graph unused — optional 3-line fork makes it optional and is upstreamable) |
| D7 | 3D/terrain/audio = keep rustudio-render + fork subsystems | r-stack gaps: saved terrain not drawn (`SmoothGrid` undocumented), no audible sound in play; fork already has Studio-tuned terrain (SmoothGrid decode), audio pipeline, wgpu 30 renderer on Turnip/PanVK |
| D8 | StreamingEnabled: deprioritized | Already weak in the fork today; no regression |

## 6. Verified seams inventory (file references at HEAD 2026-12-25)

**r-engine** (`Anime-Vanguards/r-engine`):
- `Emulator::step(dt)`, `Engine::new/with_layers`, all modules `pub` — `src/lib.rs`, `src/emulator.rs`
- `RunContext::{Client (default), Server, Edit, Loopback}` — `src/lib.rs:486`
- `ClientProfile` (+ `PRESETS` incl. `phone`, `set_profile`) — `src/client_profile.rs`
- Replication: `Bridge::new(latency)/send/outgoing/begin_frame`, `Msg` enum (Tree/Parent/Prop{quiet}/Attr/Tag/Destroy/Event/Invoke/Return/Terrain/Physics/Track/Tool...), `replicate::apply`, `install_client`, `Ids` map — `src/loopback/{bridge,replicate}.rs`
- Remotes measured semantics, `deliver_event/deliver_invoke/deliver_return` — `src/loopback/remotes.rs`; `Wire` marshaling mirrors real network — `src/loopback/wire.rs`
- Scheduler: `Phase { Simulation, Heartbeat, Input, RenderStep, Tween, RenderEvents, TweenStep, PreRender, Render }`, `add_hook/add_idle_hook`, `Phase::Input` = measured host-input injection point — `src/scheduler.rs:366`
- DOM change versions — `src/dom.rs:147–1131`; world reads — `src/world/mod.rs` (`world_cframe`, `transformed_world_cframe`, `emission`); physics rule layer — `src/world/{gravity,ownership,part_sensor,character_sounds,humanoid}.rs`; solver — `src/world/physics/`
- Host call slot — `src/hostcall.rs`; reflection merge — `src/reflection.rs`; missing-member census — `Engine::missing` (`src/lib.rs:1874`)

**r-interface** (`Anime-Vanguards/r-interface`):
- `GuiLayer: impl Layer` — `native/src/engine/mod.rs:95`; layout/text/input/export modules, zero wgpu — `native/src/engine/`, `glyphs.rs`, `scene.rs`
- Embed-as-library docs — `docs/how-it-works.md`; host input reference impl — `native/src/play/window.rs`; live client stepping reference — `docs/play.md`

**rove-android** (`TouseefX/rove-android`):
- mlua↔luaur facade — `crates/rustudio-vm/src/lib.rs` (backend switch `RUSTUDIO_VM=luaur|mlua`)
- UniversalApp host — `crates/rustudio-engine/src/universal_app.rs`; hidden services — `services_http` internal path, `AccountService.MagicLogin`, `ExperienceService.LaunchExperience`
- Decompile ledger — `docs/MECHANICS.md` ("Read from Studio's program"); physics corrections — `crates/rustudio-physics/src/{humanoid,client_joints}.rs`
- Crates kept: `rustudio-render`, `rustudio-physics`, `rustudio-join`, `rove/`, `rustudio-account`, `rustudio-android`

## 7. Work breakdown (suggested order)

1. ~~**Spike A — physics measurement**~~ **DONE 2026-12-25 — see `PHYSICS-PARITY-RESULTS.md`.** Built `phys-parity/` harness driving rustudio-physics's `solver_ticks` against r-engine's recorded real-Studio takes (5 rigid-body scenarios, exact step-clock alignment). **Result: the fork's physics is decisively more accurate than r-engine's on dynamics** — the rapier backend reproduces real-Studio free flight and impulse response within take-to-take variance (zero-g: 1e-4 studs; default-flight and impulse within the take noise floor) where r-engine diverges within 2–5 frames; the default `studio` solver is best of all on block-contact settling (mean 0.0058) but has a reproducible sleep/wake bug (−g×(1/60−1/240) = −2.4525 velocity error + DOM readback stutter — reportable). `studio-nextgen` contact is unimplemented (SOLVER-TODO). Remaining: humanoid/constraint scenarios, where the decompile corrections are deepest, still unmeasured.
2. **Spike B — engine boot:** bare `RunContext::Client` + `ClientProfile(phone)` + GuiLayer, desktop first; measure UniversalApp boot with `Engine::missing` census → generates the hidden-service worklist. (Interpreter is fine for the spike.)
3. **VM foundation — luaur ↔ r-engine (must precede all integration code):** swap the facade in; implement work-clock/interrupt hooks on the luaur backend. Rationale for the order: the dependency graph can carry exactly one `luau0-src`/`mlua-sys`, and the two candidate stacks patch those same crate names differently (r-engine's vendored C++ VM vs rustudio's vendored Luau) — every line of bridge/physics/render code written before this decision would be written against a VM that then changes underneath it, and re-validated. Settle the VM, freeze the dependency graph, then build on it.
4. **rove→Msg bridge:** inbound translation + `Ids` mapping + join burst batching (frame budgets on the journal); outbound remotes/`Msg::Physics`/`Msg::Tool`.
5. **Physics return path (§4.1)** at `Phase::Simulation`.
6. **Scene extraction adapter (§4.2)** — golden-frame tests.
7. **Input pipeline (§4.4)** — touch/IME/lock mapping.
8. **UniversalApp host port (D3)** — services as r-engine layers/stubs + hostcall, **in a separate engine instance under the §4.5 security boundary, with the negative isolation tests written and passing as part of this step, not after it.**
9. Terrain/audio bridges (fork subsystems fed from r-engine DOM).
10. Shell integration and Android builds — **requires the NDK C toolchain regardless of D5** (FreeType for D6, zstd in rustudio-core); arm32 is evaluated as real NDK cross-C work with luaur's ARM JIT as an advantage, not as a solved problem.

## 8. Risks & mitigations

| Risk | Mitigation |
|---|---|
| **Account security: game LocalScripts reaching the signed-in session, AccountService, or host calls** | the §4.5 boundary: two engine instances, host-owned session objects, per-instance hostcall allowlist, identity/capability separation — and the negative isolation tests gate the UniversalApp port (§7 step 8); treat any isolation regression as a release blocker |
| r-engine/r-interface API churn ("not yet stable") | pin exact revs; both move fast; budget tracking time |
| Join-burst jank on engine thread | bounded journal with per-frame apply budget (fork solved this pattern once already) |
| Pull-extraction cost on large streamed worlds | version-keyed dirty tracking; benchmark early (Spike B) |
| Conflicting measured rules between codebases | §4.0 single-owner rule: the behaviour's owner re-probes the real client and implements once — no parallel implementations |
| UniversalApp touches undiscovered services | `Engine::missing` census enumerates them by name and count automatically |
| **NDK cannot be dropped** — D5 removes the Luau C++ build, but D6 still compiles FreeType (C) and rustudio-core has C deps (zstd) | budget real NDK cross-compilation from the start; the Android plan assumes a C toolchain, never a pure-Rust build |
| arm32 devices | still open: needs NDK cross-C for FreeType/zstd plus luaur on 32-bit ARM; luaur's ARM JIT helps on arm64 — evaluate arm32 after arm64 ships, as work not as a given |
| r-interface wgpu 27 in graph unused | harmless (no type sharing); optional-dep patch upstreamable |

## 9. Open questions

- ~~rustudio-physics's actual parity score on r-engine's physics scenarios (Spike A)~~ **Answered 2026-12-25 (`PHYSICS-PARITY-RESULTS.md`):** on 5 rigid-body scenarios against recorded Studio takes, the fork's solver matches within take-to-take variance where r-engine diverges immediately — the decompile-derived corrections are empirically vindicated. The hybrid's physics decision (D4) is now measured, not assumed. Next measurements: the `measure-humanoid/` suite (98 rules) and contact/restitution, where a gap vs Studio remains measurable (impact spikes) and `MECHANICS.md` has no rows yet.
- Does r-engine's `regions.rs` cover StreamingEnabled adequately, or does the fork's `replicate_streaming.rs` need porting? (deprioritized per D8, but scope it.)
- Upstreamability: host-swappable physics behind `world/`'s API, optional wgpu dep in r-interface, luaur backend notes — all plausible contributions to Anime-Vanguards.
