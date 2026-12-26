# PORT.md — living port plan: rove-android × r-engine / r-interface hybrid

Updated as the port proceeds. (Working discipline follows the external
rustport-skill template — original is spec, golden tests first, vertical
slices always green — consulted as guidance, not vendored into this repo.)
The design being applied is [docs/DESIGN-rstack-hybrid.md](DESIGN-rstack-hybrid.md)
(converged 2026-12-25).

## 1. Source

- Origin: design target `Anime-Vanguards/r-engine`, `Anime-Vanguards/r-interface`,
  `Anime-Vanguards/r-object`; host repo `TouseefX/rove-android` (this repo).
- Language(s): Rust (all sides).
- Platform targets: Android (primary), desktop.
- Fidelity goal: behavior-exact — Roblox client behavior measured against the
  real client, per subsystem owner (§4.0).

## 2. Scope

- In scope (design §1): replace rustudio-engine's Luau API/simulation backend
  with r-engine; replace the Roblox 2D GUI pipeline with r-interface's engine
  layer; keep rove's 3D renderer, physics, audio, terrain decode, Android
  shell/IME/WebView, account/hidden services, luaur VM, transport/bridges.
- Out of scope / dropped: r-interface's `render/` module (never instantiated,
  D6); r-engine's physics solver dynamics (D4 — rustudio-physics owns dynamics);
  StreamingEnabled work (D8, deprioritized); dropping the NDK (D5 note: FreeType
  + zstd still need the C toolchain).

## 3. Module map (source → Rust)

| Source / design seam | Rust home | Strategy | Status |
|---|---|---|---|
| §4.3 thread-boundary journal | `crates/rustudio-bridge/src/journal.rs` (`BoundedJournal<T: Send>`) | new slice 1; moved to the bridge crate slice 3 (generic — no cycle) | done (slices 1, 3) |
| §4.0 single-owner registry | `rstack/ownership.rs` (`OwnerRegistry::design`) | new — checked data, fails CI if violated | done (slice 1) |
| §4.5 security boundary + negative isolation tests | `rstack/security.rs` | new — types + tests (a)(b)(c) | done (slice 1) |
| §4.1 physics return path, D4 solver choice, §3 phase order | `rstack/physics.rs` | new contract types; real hook lands with r-engine | done (slice 1) |
| D1/D2 bootstrap + `Msg` vocabulary | `rstack/bootstrap.rs` | new owned-data mirror of r-engine `Msg` | done (slice 1) |
| rove→`Msg` bridge: journal decode, `Ids`, batch budget (§7 step 4) | `crates/rustudio-bridge/src/lib.rs` | new slice 2, moved slice 3 — mirrors `Live::apply` semantics; untyped values only | done (slices 2–3) |
| outbound drain (§3 step 6): `Msg` → rove-bound records | `crates/rustudio-bridge/src/outbound.rs` | mirrors `live_remote` wire tags + `rove-client-core::rpc` record fields | done (slice 5) |
| r-engine itself (upstream) | — not yet in tree — | vendor or git-dep, exact rev pin (see §4 below) | **blocked** |
| r-interface engine layer (`GuiLayer`) | — not yet in tree — | embed as library (D6) | **blocked** |
| Bridge crate (§4.3, §7 step 4) | `crates/rustudio-bridge` | extracted slice 3; CI regenerates `Cargo.lock` for the new member | done (slice 3) |

## 4. Dependency map

| Source dep | Rust replacement | Why / risk |
|---|---|---|
| r-engine `mlua = "=0.12.2"` + vendored `mlua-sys 0.13.0` | rustudio-vm facade (`mlua = { package = "rustudio-vm" }`, luaur backend) | **Settle before integration code lands (D5):** the graph may carry exactly one `luau0-src`/`mlua-sys`; both stacks patch those crate names differently. This is design §7 step 3 and gates steps 4+. |
| External repos r-engine / r-interface / r-object | git deps or vendoring (undecided) | **Blocker for slice 2:** they are not in this workspace today, and every CI job builds `--locked`. Adding them requires a deliberate `Cargo.lock` refresh in the same commit — impossible to validate from a no-toolchain sandbox, so it lands as its own reviewed slice, not smuggled into slice 1. Pin exact revs (§8 churn risk). |
| New crates for slice 1 | none | `rstack` uses only `std`/`serde`/`log` (already engine deps), so the lockfile is untouched and `--locked` stays green. |

## 5. Hard problems

| Problem | Chosen approach | Alternatives |
|---|---|---|
| r-engine `Emulator` is `!Send` (`Rc<Engine>` + `RefCell` + mlua `Lua`); `Msg`/`Value` carry `Str = Rc<[u8]>` | §4.3 boundary rule encoded in types: only owned plain data (`T: Send`) crosses threads via `BoundedJournal`; `Msg` is constructed only on the engine thread | shared-state bridges — rejected by design |
| Game scripts reaching the signed-in session (§4.5) | two engine instances, never one; host-layer-only `SignedInSession` (Debug redacts the secret); per-instance host-call allowlist; negative isolation tests (a)(b)(c) in `rstack::security` gate the UniversalApp port | ACL-by-convention — rejected |
| Conflicting measured rules between fork decompiles and r-engine probes | §4.0: the behaviour's sole owner re-probes the real client and implements once; `OwnerRegistry::check()` runs in CI | parallel implementations + reconciliation — forbidden |
| Physics dynamics parity | D4: rustudio-physics on the **rapier** backend is authoritative (Spike A measured free flight + impulse within take-to-take variance; the `studio` port's sleep/wake bug and `studio-nextgen`'s missing contacts keep them in parity CI only) | r-engine solver — measured ≈0–5% on dynamics |
| NDK still required (FreeType for D6, zstd in rustudio-core) | budget real NDK cross-C from the start (§8); arm32 remains open work | pure-Rust Android build — not available |

## 6. Golden tests

| Case | How the original produces it | Output file | Tolerance | Port status |
|---|---|---|---|---|
| §4.5 negative isolation (a) joined-game script → host calls fail | design §4.5 testing requirement | `rstack::security::tests::joined_game_cannot_reach_session_or_host_calls` | exact (must fail) | done (slice 1) |
| §4.5 (b) UniversalApp ↔ joined-game state isolation | design §4.5 | `universal_app_isolation_from_joined_game` | exact | done (slice 1) |
| §4.5 (c) session token unobservable from any instance | design §4.5 | `session_secret_not_observable_from_any_instance` + Debug-redaction assert | exact | done (slice 1) |
| §4.0 single-owner invariant | design §4.0 table | `rstack::ownership::tests::design_registry_satisfies_single_owner` | exact | done (slice 1) |
| §4.3 journal back-pressure (full → reported drop, never panic/stall) | fork journal pattern (§7 step 4) | `rstack::tests::journal_round_trips_owned_frames` | exact | done (slice 1) |
| D4 solver resolution env → saved → rapier default | design §4.1 / Spike A | `rstack::physics::tests::resolve_prefers_env_then_saved_then_default` | exact | done (slice 1) |
| r-engine recorded Studio takes (physics scenarios) | `PHYSICS-PARITY-RESULTS.md` (Spike A) | upstream harness, parity CI | take-to-take variance | upstream; humanoid/constraint scenarios still unmeasured (§9) |

## 7. Milestones

- [x] M0 — design converged, seams verified against source at HEAD (design doc).
- [x] Slice 1 — cross-cutting contracts as compilable, tested Rust (`rstack/*`),
      zero new deps, `--locked`-safe; this ledger.
- [x] Slice 2 — rove→`Msg` bridge translator (`rstack/bridge.rs`): typed journal
      decode (create/set/remove/attribute/event with the live consumer's
      fallbacks), rove-id↔internal `Ids` map, subtree-deepest-first destroy,
      per-frame batch budget; golden tests mirroring `Live::apply`. Untyped
      value subset only — typed path + waiting-attach are §9 below.
- [x] Slice 3 — bridge extracted to its own crate (`crates/rustudio-bridge`):
      translator + journals (§4.0 owner); `rstack` keeps the mirror types.
      CI's lockfile job sleeps 5s after pushing its `Cargo.lock` refresh.
- [x] Slice 4 — waiting-attach parity + expanded typed-value subset in the
      bridge: parked parent edges (create/`Set` Parent naming an unarrived
      parent) attach on arrival, cycle reparenting refused+counted, destroys
      purge parked edges; `OwnedValue` gained BrickColor/Color3uint8/Bytes/
      Udim/Udim2/Rect/Ray/Axes/NumberRange (`$`-tag arms mirroring the live
      converter).
- [x] Slice 5 — outbound encoder (`rustudio-bridge/src/outbound.rs`): `Msg` →
      rove-bound records (RemoteEvent/ServerCall/ClientReply/PhysicsPose/
      Tool) with `live_remote`'s wire tags, pending-call correlation for
      Invoke/Return, whole-message refusal on unencodable values; batch
      stats. The `Msg::Invoke` mirror gained `call_id`.
- [x] Slice 6 — typed-path completion: object `$cframe` spellings (basis
      selectors, packed quaternions, ReplicationPV PAIRS space, untagged
      frame objects) via a transcribed `crates/rustudio-bridge/src/cframe.rs`;
      `$number_sequence`/`$color_sequence`/`$faces`/`$enum` values both ways;
      duplicate-create same-class gate (live parity); `Msg::Return` gained
      `ok`/`error`; `PhysicsPose` handover queue (`queue_physics_pose` +
      session drain arm, counted refusal until `PhysicsWriter` consumes it).
- [x] Spike B (boot) — bare `RunContext::Client` + `ClientProfile(phone)` +
      `GuiLayer` boots via `crates/rustudio-rstack-host` (real r-engine +
      r-interface as rev-pinned git deps; boot test is the proof).
      Census feed: the spike test now runs pcall-wrapped probe scripts
      (services, datatypes, instances, content/http surfaces — the
      surfaces UniversalApp/CoreScripts reach first; real UniversalApp
      content is fetched from the Player deployment, which CI egress
      cannot reach) through `Emulator::run` (tier 1 inline probes, tier 2
      spawn-wrapped data/messaging/http/humanoid/sound/terrain/editable
      surfaces) and asserts the
      `Engine::missing` census grows; its printed output is the
      hidden-service worklist. First real run (2026-12-25): the feed
      passed with exactly one entry — `MarketplaceService.GetProductInfo
      (mocked)` ×1; every other probed surface (46 services, datatypes,
      60 instance classes, workspace/player/content/http touches) is
      emulated. The pipeline is proven; the worklist stays thin until
      real UniversalApp content (or an in-repo place fixture with
      scripts) can be fed. (The `rstack-host` job had in fact never run
      before: the spike manifest used `edition.workspace = true` etc. as
      its own workspace root with no `[workspace.package]` — manifest
      parse error, 26s; fields are now explicit, and the job echoes
      failure lines as annotations. Layers install at Engine.Start, so
      the boot test's layout assertion lives after `Emulator::start`.)
- [ ] VM foundation — luaur ↔ r-engine facade swap + work-clock/interrupt hooks
      (D5; **must precede all integration code** and freezes the dep graph).
- [ ] rove→`Msg` bridge (inbound translation, `Ids` mapping, join-burst budgets;
      outbound remotes/`Msg::Physics`/`Msg::Tool`).
- [ ] Physics return path at `Phase::Simulation` (§4.1) on the rapier backend.
      Done so far: the network leg — bridge `Msg::Physics` poses decode
      in the session drain and ISR-send via `IsrWriter` (character root
      refused there; `PhysicsWriter` owns its 0x85). Spike side the
      hook itself landed (`rustudio-rstack-host::simulation`, installed
      by the §4.3 host loop): dirty-set sync-out against the real DOM
      at `Phase::Simulation` — receive-point remaps and script
      teleports adopted the same frame, before Heartbeat reads — and
      the quiet two-audience write-back through r-engine's own
      `raw_set_unsignalled` (pose + reported velocity; no CFrame
      Changed signal from write-back, Heartbeat observes post-step
      state, anchored parts adopt-only), proven end to end on the
      loopback pair — test-verified 2026-12-26; the earlier CI hang
      was a test-side Step starvation in the drain helper (engine idle
      on the command channel awaiting a Step nobody queued), not an
      engine wedge (`a3f1066`). The spike stepper is a seam (gravity + a
      signature drift so writes attribute to the hook); production
      swaps in rapier, the world→local write-back conversion, and the
      `Msg::Physics` network audience with the D5 host port.
- [x] Scene-extraction adapter (§4.2): first step landed 2026-12-25.
      The contract is a new tiny crate, `rustudio-scene-frame` (serde-only,
      so the nested Spike B workspace can depend on it without dragging the
      fork's Luau stack into its graph): owned `SceneFrame` snapshots pulled
      through a `DomView` seam by `SceneExtractor`, keyed on the DOM's pub
      change versions (per-instance `version`/`child_version`; globals
      `structure_version`/`write_version`/`direct_version`/`name_version`
      — all four must stand still for the cached frame to be reused).
      Root-side unit tests drive it over a fake DOM (DFS order, golden
      text, unchanged/write/add/remove deltas); `rstack::scene` re-exports
      it. Spike side: `EngineDomView` over the real r-engine `State`
      (transforms via pub `world_cframe`, look properties via cached
      reflection name ids), proven by a golden-frame test — Luau builds
      Folder+Part under Workspace, the frame carries the scripted
      CFrame/Size/Color/Transparency/Anchored, and write/destroy refreshes
      report exactly the touched node's delta. Step two landed the same
      day: `transformed_cframe` plumbing (Bone `TransformedWorldCFrame`
      rides the frame when it differs; spike-proven on a script-built
      Bone) and `rustudio-render::scene_from_frame` — a `SceneFrame`
      rebuilds as the play `Document` the incumbent traversal consumes
      (world CFrames as stored `CFrame` props; a unit test draws the
      converted Part through `part_draw` with size/pose/alpha intact).
      Step three: `RetainedScene` applies each frame+delta into a retained
      play document in place — removals first, inserts/updates in frame
      walk order, properties for delta-changed nodes via `set_prop_live`,
      and rename/reparent from a parent/name scan (a reparent need not
      bump the moved node's own versions) — so `Scene::sync`'s marks see
      real edits (unit-tested end to end through `Scene::sync`). The
      converter also lands Bone/Attachment frames as skinning stores
      them — local to their hung frame, with the animated delta in
      `Transform` — and converted documents are live replicas
      (`set_live_replica`: no undo entries, removals freed). Skinning
      consumes converted rigs end to end: a two-bone chain in extractor
      shape converts and drives `skin::matrices`/`deform` to the
      engine's transformed frames (Tip's extra delta rules out a rigid
      parent-follow read). The production loop's engine-host half is
      `FramePump` (spike side): it owns the emulator/view/extractor and
      turns one virtual frame into the `(frame, delta)` pair the
      retained consumer applies, proven over a multi-frame Heartbeat
      stream on the real engine — which also caught the spike boot
      running edit context by default (display-paced beats made host
      stepping nondeterministic; the boot is play mode now). The loop
      halves joined spike-side as the §4.3 host loop (`host_loop`): the
      pair on its own engine thread behind bounded journals — commands
      and input in as plain data, frames out as owned snapshots,
      replication at the pair's receive point, back-pressure as
      reported drops. Remaining on this leg: the production host port
      (D5 facades, bridge journals) running that same shape.
- [ ] Input pipeline (§4.4) — touch/IME/lock mapping. Spike side
      landed: session input events (the r-interface JSON format —
      key/pointer/wheel/text/paste) cross the host loop's command
      journal as plain data, and the engine thread feeds them to the
      real GUI `Input` exactly as the session driver does (`hold` for
      the frame's `Phase::Input` step, `dispatch` otherwise); proven
      in `host_loop` by a client UIS listener observing InputBegan/
      InputEnded for an injected Space press/release. Remaining: the
      production Android touch/IME/lock mapping feeding that journal.
- [ ] UniversalApp host port (D3) in a **separate** engine instance under §4.5,
      negative isolation tests passing as part of the step. Spike-side
      isolation proof landed 2026-12-25 (`rustudio-rstack-host::isolation`):
      game + shell engines booted side by side, script-side probes assert
      the game instance reaches no `AccountService` login surface, no
      session material sits in Luau globals, and no host-call surface
      exists — and host-side scene extraction confirms each DOM holds
      only its own marker. The shell-side allowlist landed spike-side
      too: the host registers `HostCall` (a stub `SessionState` only)
      on the shell VM's shared globals, the shell probe asserts exactly
      that surface, and the game probe rerun after registration still
      sees nothing. The design's full negative-test requirement now
      executes against the real engines: an `HttpService`
      credential-surface check beside `AccountService`, decoy-controlled
      sentinel sweeps of both VMs (globals, attributes, descendant
      names — the host-held token sentinel appears in neither sweep
      nor output, while planted decoys prove the traversal), cross-
      instance sweep absence both ways, and a shell write attempt
      landing only in the shell DOM. Remaining: the port itself — production shell
      hosting registering through facades (D5) instead of direct
      shared-table writes.
- [ ] Terrain/audio bridges (fork subsystems fed from the r-engine DOM).
- [ ] Shell/Android integration (NDK C toolchain assumed; arm32 evaluated after arm64).

## 8. Decision log

- 2026-12-25 — Hybrid composition adopted (design D1–D8): r-engine for script
  API/replication/physics *contract*, rustudio-physics (rapier) for dynamics,
  r-interface engine layer for 2D GUI, fork subsystems for 3D/terrain/audio/Android.
- 2026-12-25 — Slice 1 lands as a new `rstack` module inside rustudio-engine
  rather than a new bridge crate: a new crate or external git deps would move
  `Cargo.lock` and break every `--locked` CI job until refreshed; contract types
  + tests are the vertical slice that is green today and compiles CI-only
  (sandbox has no Rust toolchain — push and read `agent-check.yml`/`ci.yml`).
- 2026-12-25 — Working guidance from three external skills (LakoMoor/rustport-skill,
  actionbook/rust-skills, morganlinton/BeautifulRust), consulted during the port
  but **not vendored into this codebase** — an earlier commit copied them under
  `skills/`; that was wrong for this repo and has been reverted. Deviations from
  the skills' defaults, deliberately: rust-skills asks for edition 2024 +
  rust-version 1.85 — the workspace stays edition 2021 to keep `--locked` green;
  skill lint tables are guidance for new code (`rstack` opts into
  `missing_docs`/`missing_debug_implementations`/`unwrap_used` warns at module
  level), not a workspace-wide deny that would fail CI on legacy code.
- 2026-12-25 — Slice 2 (bridge translator) lands in `rstack/bridge.rs`, the same
  interim home as slice 1. The user confirmed CI rebuilds `Cargo.lock`, so the
  lockfile no longer blocks extracting the bridge into its own crate (§4.0's
  `BridgeCrate` owner) or adding the external engines — that extraction, with
  the typed-value path unified (one reader of rove's `$` tags), is the next
  slice rather than a blocker.
- 2026-12-25 — Slice 3: `rustudio-bridge` crate created as a workspace member
  (CI regenerates `Cargo.lock` via its lockfile job; that job now sleeps 5s
  after pushing the refresh so dependent `--locked` jobs don't race its
  propagation — the refresh commit itself starts no run, per the job's own
  GITHUB_TOKEN note). The translator and the generic journals moved out of
  `rustudio-engine`; the bridge depends on the engine only for the `rstack`
  mirror types until r-engine lands, when the dependency reverses.
- 2026-12-25 — Slice 4: bridge waiting-attach parity (park on unbound parent
  from create or `Set` Parent, attach on the parent's create, cycle refusal,
  detach/destroy clearing) and the untyped typed-tag subset (`$brickcolor`,
  `$bytes_hex`, `$udim`/`$udim2`, `$rect`, `$ray`, `$axes`, `$number_range`,
  `$color3uint8`) mirroring rustudio-live's converter arms. Still refused and
  counted: object `$cframe` shapes (`crate::cframe`'s four forms), sequences,
  and the class-typed api-dump reader. `serde` added to rustudio-bridge
  (the journal's frame derives).
- 2026-12-25 — Slice 5: outbound encoding mirrors today's session boundary
  spec (`src/live_remote.rs::outbound_value` tags; `ServerEvent`/`ServerCall`/
  `ClientReply` fields from rove-client-core::rpc). A value with no wire
  encoding fails the whole message (live flush's rule); unknown instance
  references marshal as `{"$ref": null}` (Roblox client-only semantics).
  Physics poses carry wire-ready plain data — the session worker reads the
  Document today, so the handover publisher is future work (§9).
- 2026-12-25 — Slice 6: the bridge reads every `$cframe` spelling rove
  emits (transcribed from rustudio-live's reader, targeting `[f32;12]`
  directly — no rbx_types dep); `owned_value_for` threads the property
  name for the ReplicationPV selector space. `Msg::Return` carries
  `ok`/`error` (a failed call encodes no values, just the text). The
  `PhysicsPose` handover queue exists end to end (bridge record →
  `queue_physics_pose` → session drain arm as a counted refusal); the
  ISR send still belongs to `PhysicsWriter` off the Document (§9).
- 2026-12-25 — Spike B boot: r-engine + r-interface enter as rev-pinned git
  dependencies at the exact revisions r-interface itself pins (its
  sanctioned embedding pattern), not vendored trees (r-engine's checkout
  is ~220 MB). FreeType 2.14.2 — which r-interface's build script compiles
  from source and otherwise demands from its own checkout's `.cache/` —
  is vendored at `vendor/freetype-2.14.2` (the pinned VER-2-14-2 archive)
  and pointed at via `.cargo/config.toml` `[env]` (relative), so CI finds
  it with no per-job setup. The workspace `[patch.crates-io]` Luau 745
  stack is deliberately NOT replaced by r-engine's 751 pair: r-engine
  never names `mlua_sys`, so it compiles and boots on ours; unification
  is owed before game bytecode runs (§9.1).
- 2026-12-25 — Spike B correction: the entry above is wrong in its last
  paragraph. r-engine does not merely use mlua's safe API: across its src
  it declares ~68 externs (`lua_workcounters`, `lua_profile*`,
  `lua_coldtracking`, `lua_setthreadowner`, …) that exist only in its
  *patched Luau C++*. Compiling against our 745 mlua-sys died layer by
  layer (`lua_seterrorhook`, then `LUAI_MAXCSTACK`'s visibility), and
  linking would fail next. So the spike crate became a nested workspace
  carrying r-engine's own sanctioned `[patch.crates-io]` stack at the
  pinned rev, excluded from the main workspace, with a dedicated
  `rstack-host` CI job; the mlua-sys hook port was reverted (it lives in
  git history if the D5 unification wants it). Our production VM stack
  is untouched. Two Luau stacks in one repo is the honest interim shape
  (§9.1). The spike's `[patch.crates-io]` then moved from git-subdir
  entries to path patches over trees reconstructed from pristine
  sources (luau-src-rs's 0.22.0+luau740 crate logic + Luau 0.751 sources;
  mlua-sys 0.13.0) with r-engine's patch files applied — the patch files
  themselves vendored in the crate's `patches/`, recipe and bump
  procedure in `vendor/PROVENANCE.md`, byte-identity against r-engine's
  `vendor/` output verified at the pinned rev. Plain path resolution,
  this repo's vendor convention.
- 2026-12-25 — Root-vendor unification: the spike-local vendor trees and
  patch files are deleted; the unified Luau 751 stack (pristine 751 +
  r-engine's patches + rustudio's patches re-ported from the old 745
  vendoring) now lives in the root `vendor/luau0-src` / `vendor/mlua-sys`,
  one stack for both the production host and the spike (whose
  `[patch.crates-io]` paths now point at `../../vendor/…`). Patches are
  laid out at the repo root: `patches/r-engine/` (r-engine's files at
  `daa1228`, unchanged) and `patches/rustudio/` (our delta over the
  r-engine-only trees: ~860 lines in luau0-src, four files in mlua-sys).
  Recipe, bump procedure and the ported-symbol inventory live in
  `vendor/luau0-src/PATCHES.md` and `vendor/mlua-sys/PATCHES.md`. The
  "two Luau stacks" debt in §9.1 is closed; the production VM stack moves
  745 → 751 (the register-reuse fix that forced 745 is in 751). First CI
  caught a multiple definition of `lua_rs_setcallhook`: 751's
  `lvmexecute_profiled.cpp` #includes `lvmexecute.cpp`, so the setter and
  the hook storage now live behind `#ifndef LUAU_EXECUTE_PROFILED_UNIT`
  (one shared storage; the profiled unit declares it extern). The vendored
  C++ was then verified locally end-to-end (all 111 TUs compile; full
  `--no-undefined` link clean, no duplicate symbols). Two parity
  regressions the first green link exposed, both lost 745-era rustudio
  patches: mlua-sys's `luaL_loadbufferenv` chunk-name/binary routing
  (restored in compat.rs) and `setfenv(0)` main-thread globals (r-engine
  patch 30 otherwise splits them; restored for the main thread in
  lbaselib.cpp).
- 2026-12-25 — D5 audited against the pinned r-engine source: the luaur
  facade swap needs 76 patched-VM externs exposed on luaur (32
  profiler/vm + 44 work/thread/fenv/float/codegen hooks; itemised in
  §9.2) and up to 126 of r-engine's 147 `mlua::ffi::` uses present in
  the facade (luaur-rt surface measured; luaur-vm unscanned). The
  unified C++ stack above settles the one-`luau0-src` graph constraint
  D5 guarded; the swap itself remains future work, gated on nothing in
  the bridge slices (they target the `Msg` contract).
- 2026-12-26 — D5 facade completeness measured against the pinned
  sources (luaur-vm now scanned): of the 94 `mlua::ffi::` names
  r-engine uses, the rustudio-vm facade now exports all but
  `lua_callbacks` — a standard-C-API wrapper batch landed
  (breakpoint/clonefunction/buffer/thread/tagged-userdata family,
  tobuffer/tocfunction/typename/yield, resume + the trailing-
  underscore binding aliases, `lua_newuserdata_t`, codegen
  supported/compile; destructor/c-function types convert across
  backends by pointer transmute). `lua_callbacks` stays facade-
  internal: the backends' layouts diverge, so r-engine's direct
  field writes (`userthread`, `useratom`, `onallocate`) need an
  accessor shim at swap time (the facade already routes `interrupt`
  through `interrupt_slot_of`). Remaining kernel unchanged: the 76
  patched-VM externs need instrumentation inside luaur-vm (work
  counters et al.); the spike still runs the C++ backend until the
  swap itself lands.
- 2026-12-26 — D5 `lua_callbacks` kernel narrowed: r-engine writes
  five callbacks fields (`userthread`, `useratom`, `onallocate`,
  `interrupt`, plus the profiler's `preresume`/`postresume`); the
  facade now has typed setters for the first four
  (`set_onallocate_hook` landed today — luaur's onallocate carries
  only sizes, so block/memcat/tt/tag are null/zero there).
  `preresume`/`postresume` do not exist in luaur's callbacks at all
  (profiler-fidelity loss at swap; play unaffected). What remains:
  the r-engine call-site shim onto these setters, and the 76-extern
  instrumentation kernel. Same day: the `live_remote` trio is fully
  resolved (`df6e5ef` + `16bdfc9`).
- 2026-12-26 — D5 swap stage 1 in the spike: r-engine's `mlua`
  resolves onto the rustudio-vm facade (`vendor/mlua-shim` patch in
  the spike workspace; the facade's `mlua_c` edge is now a path dep
  on `vendor/mlua` so the name patch cannot cycle). Backend stays
  mlua/C++ — this stage measures r-engine's compile against the
  facade API. Stage 2 (`default-luaur`) remains gated on the
  76-extern kernel (a luaur state must never reach a C++ extern).
- 2026-12-25 — `SignedInSession` gets a manual `Debug` impl redacting the
  secret; `OwnerRegistry` uses `BTreeMap` (deterministic iteration, rustport rule).
- 2026-12-26 — D5 swap stage 1 batch 2 (`lune-roblox`, 42 errors) cleared facade-side: `mlua::BString` (+ `bstr` dep), facade `UserDataRef`/`UserDataRefMut` lifetime erased to match mlua's (luaur guard transmute, cell owned by the Lua payload) with `FromLua` impls and `Display`, `ObjectLike::to_string` + plain prelude `ObjectLike`, `AnyUserData::type_name`, ffi `lua_absindex`/`lua_gettable`/`luaL_tolstring`/`luaL_getmetafield`/`lua_getglobal`/`lua_pushcfunction`/`lua_seterrorhook` (luaur: no error hook) + `LUA_UTAG_LIMIT`, `Lua::exec_raw_lua`/`RawLua`, `Value::NULL`/`is_null`.
- 2026-12-26 — D5 swap stage 1 batch 3 (`r-engine` itself): facade `Lua::state()`/`pack`/`unpack`/`convert`/`pack_multi`/`unpack_multi`/`traceback`/`gc_stop`/`gc_restart`/`set_memory_limit` (all delegating), `create_any_userdata` (luaur: transparent-holder registration, borrow-by-type mismatch deferred to stage 2), `create_c_function` via `exec_raw`; `serde` feature wired end-to-end (facade options structs + `LuaSerdeExt` delegating to backend serde; luaur options lack `recursion_limit`, not forwarded); `FunctionInfo::line_defined` unified to `Option<usize>`; ffi `lua_rawgeti_`/`lua_rawseti_` now take `c_int` like mlua-sys.
- 2026-12-26 — D5 swap stage 1 batch 4: ffi `lua_callbacks` (exact on mlua; cast on luaur — stage-2 shim), variadic `luaL_error`, `luaL_tolstring_` alias, status consts (`LUA_YIELD`/`LUA_ERR*`/`LUA_COSUS`/`LUA_GCSETGOAL`) + mlua-valued `LUAI_MAXCSTACK`/`LUAI_MAXHOSTCSTACK`, underscore push fns now `c_int`/unit like mlua-sys; `Lua::register_userdata_type` + facade `UserDataRegistry::add_meta_field` (mlua delegates; luaur validates-and-drops — stage-2 kernel); `AnyUserData` user values (luaur: hidden metatable fields); `Compiler` builders `add_mutable_global`/`add_userdata_type`/`set_userdata_types`/`add_disabled_builtin`/`set_disabled_builtins` (luaur accumulates mutable globals facade-side, ignores the rest); `WeakLua: PartialEq/Eq`.
- 2026-12-26 — D5 stage 1 **fully green in the spike** (r-engine compiles and links its whole graph against the facade shim on the mlua backend; batch-4b fix `538bdd9` + `LuaurCompiler` visibility `072ec81`). Stage-2 extern census recorded in §9.2: of r-engine's 76 patched-VM externs only 6 exist in luaur-vm (`lua_clonetable` added to the facade `ffi` surface this commit); the other 70 are grouped there with the instrumentation sequence. Stage 2 itself has not started.

## 9. Open blockers / next slice

1. **External engines: carried in an isolated nested workspace.** r-engine
   (`daa1228`) and r-interface (`b3142c0`) build in
   `crates/rustudio-rstack-host`, its own workspace whose
   `[patch.crates-io]` points (by relative path) at the unified root
   `vendor/luau0-src` / `vendor/mlua-sys` trees: Luau 751 reconstructed
   from pristine sources with r-engine's patches applied (patch files in
   `patches/r-engine/`, recipe in `vendor/luau0-src/PATCHES.md`, verified
   byte-identical to r-engine's `vendor/` output at the pinned rev) plus
   rustudio's own patches on top (`patches/rustudio/`, ported from the old
   745 vendoring). One stack serves both the production host and the
   spike — r-engine links ~68 functions that exist only in its patched
   Luau C++ (work counters, profiling, cold tracking, thread owners…),
   which is why the r-engine layer is in the tree at all (an earlier attempt
   to port just its mlua-sys error hook onto our 745 stack died at the next
   layer — see the correction entry below). Debts: (a) the spike's
   lockfile is uncommitted and floats within r-engine's exact pins;
   (b) wgpu 27 in the spike graph unused (D6); (c) feeding UniversalApp
   content for the `Engine::missing` census remains the measurement.
   `rstack` stays the contract surface.
2. **D5 VM foundation (luaur facade swap) — audited 2026-12-25, not yet
   built.** The graph constraint D5 guarded (exactly one
   `luau0-src`/`mlua-sys`) is settled for the C++ backend by the unified
   root `vendor/` stack (r-engine's patches + rustudio's, one tree both
   workspaces patch to). What remains is the design's end state:
   r-engine running on the pure-Rust luaur backend through the
   rustudio-vm facade. Its cost, measured against the pinned sources:
   r-engine directly declares **76 patched-VM externs** that exist only
   in its C++ layer — 32 profiler/vm (`lua_profile*`, `lua_allocblock`,
   `lua_gcstate`, `lua_enumheap`, …) and 44 hooks (`lua_workcounters`,
   `lua_setworkcounting/exempt/native`, `lua_setgcclock`,
   `lua_sethostcfunctions`, `lua_setthreadglobals/getthreadglobals`,
   `lua_setthreadowner/getthreadowner/threadglobalspointer`,
   `lua_setfenvguard`, `lua_setfloatmode`, `lua_costatus`,
   `lua_hasfinalizers`, `lua_pushfinalizerfunction`, `lua_coldframe`,
   `lua_coldtracking`, `lua_setsafesandbox/safeglobalbase`,
   `lua_settypeofnames`, `lua_setenginecfunction`,
   `lua_closelightudkeys`, `lua_setlightudfallbackhook`,
   `lua_lightudfallbacks`, `lua_ownhashids`, `lua_metamethodname`,
   `lua_clonetable`, `lua_pushrandomstream`, `lua_pcallyieldable`,
   `lua_mainthread`, `lua_stackdepth`, `lua_totalbytes`,
   `luau_codegen_is_native/set_tiered/set_tiered_load/set_work_clocked`,
   `luau_loadlazy`). The `mlua::ffi::` surface is closed (94 names
   measured against luaur-vm + the facade; all exported except
   `lua_callbacks`, whose layout diverges; typed facade setters now
   cover every field r-engine writes except the profiler's
   `preresume`/`postresume`, which luaur lacks — see the 2026-12-26
   changelog entries). Until the swap lands,
   integration code must not assume luaur semantics from the spike:
   the spike runs the C++ backend, whose work-clock/interrupt hooks
   are the patched externs above. Bridge code against `Msg` (slices
   1–6) is unaffected — it targets the contract, not the VM.
   **Census 2026-12-26** (r-engine `daa1228` extern declarations vs
   luaur-vm at the facade's pin `b426352`): stage 1 is fully green in
   the spike. Of the 76, only **6 exist in luaur-vm today** —
   `lua_clonetable`, `lua_costatus`, `lua_mainthread`,
   `lua_pcallyieldable`, `lua_stackdepth`, `lua_totalbytes` — and all
   6 are now exposed on the facade's `ffi` surface (`lua_clonetable`
   landed with this census). The other **70 exist only in the patched
   C++**, grouped: profiler 32 (`lua_profile*` ×27 + `lua_setprofile*`
   ×5), thread/state fields 17 (thread globals/owner, fenv guard,
   float mode, safe sandbox/global base, typeof names, host/engine
   C functions, light-userdata fallback hook/keys/ids, metamethod
   name), work counters 7 (`lua_workcounters`/`lua_workmute`/
   `lua_workhostnanos`/`lua_setworkcounting`/`lua_setworkexempt`/
   `lua_setworknative`/`lua_isworkexempt`), GC/clock 4
   (`lua_allocblock`/`lua_gcstate`/`lua_enumheap`/`lua_setgcclock`),
   codegen 4 (`luau_codegen_is_native`/`set_tiered`/
   `set_tiered_load`/`set_work_clocked`), cold tracking 2
   (`lua_coldframe`/`lua_coldtracking`), finalizers 2
   (`lua_hasfinalizers`/`lua_pushfinalizerfunction`), misc 2
   (`lua_pushrandomstream`/`luau_loadlazy`). Four further names
   r-engine declares (`lua_to_json`, `luau_continue`, `luau_library`,
   `luau_method`) are its own Rust definitions, not VM externs.
   Stage-2 sequencing: thread/state fields first (small `State`
   additions, security-load-bearing), then work counters
   (watchdog/cost accounting), then profiler + codegen (fidelity
   only; zero-stubs defensible), then flip `default-luaur` in the
   spike and census what remains. Instrumentation lands in
   TouseefX/luaur; the facade pin bumps per tranche.
   **Tranche 1 landed 2026-12-26 by vendoring:** luaur is upstream
   and this repo is the client (`luaur-rt` was already vendored), so
   `luaur-vm` + `luaur-common`/`code-gen`/`compiler`/`ast`/`bytecode`
   are now vendored under `vendor/` as path deps (see
   `vendor/LUAUR-VENDORED.md`) instead of git pins — no cross-repo
   push needed. All 17 thread/state-field accessors are ported
   storage-faithfully into the vendored luaur-vm (fields
   `sgt`/`owner`/`floatmode`/`typeofnames`/`vectortypename`/
   `safebase`, GC marking, thread inheritance; diff vs upstream
   `b426352` preserved at `patches/luaur/01-thread-state-fields.patch`).
   Interpreter consumption (float-mode application, safeenv
   honoring, cfunction-kind tagging, light-userdata interning)
   is deliberately not in tranche 1. Later tranches edit `vendor/luaur-*`
   directly with per-tranche patch files under `patches/luaur/`.
3. Humanoid/constraint physics scenarios still unmeasured vs Studio takes
   (design §9); StreamingEnabled adequacy open (D8).
4. Doom-loop guard (rustport rule): if a slice fails CI three times on the same
   seam, stop and record the seam here instead of guessing.
5. Bridge translator limitations (slices 2–4, by design): duplicate creates
   refresh properties without the live consumer's same-class check; typed
   values beyond the untyped subset are refused and counted (object `$cframe`
   shapes — `crate::cframe`'s four forms, sequences, the class-typed
   api-dump reader) — the subset covers scalars, `$vector2/3`, `$color3`,
   `$color3uint8`, 12-number `$cframe`, `$string`, `$number`, `$brickcolor`,
   `$bytes_hex`, `$udim`/`$udim2`, `$rect`, `$ray`, `$axes`, `$number_range`;
   the instance class rides as a `ClassName` property until the real
   r-engine `Msg` replaces the slice-1 mirror. (Waiting-attach parity landed
   in slice 4.)
6. Outbound encoder limitations: `Rect`/`Axes`/`NumberRange` have no wire
   encoding in `live_remote` today and are refused+counted outbound —
   they become encodable only if/when the live flush grows those arms.
   Bridge-published `PhysicsPose` records are wired end to end:
   the session drain decodes them (`bridge_pose_frame`: rove id +
   `$cframe` wire JSON + velocity) into `IsrPartFrame`s queued on
   `IsrWriter`, whose tick sends them as ISR ReplicationPV — the
   character root refused at the drain (PhysicsWriter's 0x85 uplink
   owns it exclusively). One packet per pose for now; batching into
   multi-record packets is the follow-up. Still open on this leg:
   nobody calls `queue_physics_pose` yet (the r-engine adapter will;
   the queue/drain/send path is exercised by unit tests only). Remaining refused
   inbound spellings: the class-typed api-dump reader (`$font`,
   place-file `$number_range`/`$physical_properties` forms, named
   `$faces`/`$enum` forms) — those belong to the live converter's typed
   path, not the untyped bridge subset.
