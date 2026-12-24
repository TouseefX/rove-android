# rustudio → rove client-side port (Round 8)

Scope rule for this port, per `rove/README-MIRROR.md` and `docs/LIVE-JOIN.md`:
take **client / player-side** work from rustudio — replication, physics, the Luau
script surface, live join, character and seat handling — and **never** Studio
editor work. Explicitly excluded as Studio-specific: `src/studio_ui.rs`,
`src/explorer.rs`, the ribbon/dock/panel layout (`layout_store.rs`,
`studio_settings.rs`), publish and Team Create (`TEAMCREATE.md`, `cloud_ui.rs`'s
collaborative-editing UI), the Properties panel, the command bar and the UI
parity rounds in `docs/UI-PARITY.md`. Also excluded by the mirror's standing
rules: rove's own executor shell, its second Luau VM, and its `ui/`,
`terminal/`, `bin/rove-exec`.

## Ported this round

| From rustudio | Into rove | Why |
|---|---|---|
| **Assembly-scoped network ownership.** `crates/rustudio-physics/src/physics.rs::assembly_root` resolves ownership through `BasePart.AssemblyRootPart` (falling back to the part itself) before reading `NetworkOwnerV3`; `set_ownership` expands ownership across rigid-joint neighbours (Round 7 fix 3c). | **Already present upstream** — this round's sync brought in `281b027a` *Follow rewired and cleared weld endpoints in seat and assembly physics* and `f9b6027e` *Refresh assembly mass and point velocity after mesh edits and late centroid updates*, which cover the same ground on rove's side. | Verified rather than duplicated: the two clients now agree that ownership and assembly membership are properties of the assembly root, not of each welded part. |
| **Seat / VehicleSeat live seating.** Round 7 fix 3a/3b: seats carry built-in touch interest without a `TouchTransmitter`, and `Sit` replicates through `Replicator::ChangePropertyItem` (`0x4fc4b88`). | **Already present upstream** — `a2966ba8` *Share PhysicsService collision rules across character prediction, touch and moving bodies* and `819fadbc` *Track replicated pose and size updates in core collision, touch and ray queries*, both taken in this round's `client-core` sync, plus the already-vendored `contact_state_batch` wire support. | Same conclusion: the touch/collision rules rustudio arrived at in Round 7 are now upstream's shared implementation. |
| **Client-faithful transport parameters.** Round 7's live-lag work raised the ISR datagram buffer for crowded servers; rustudio also depends on the advertised QUIC limits being honest. | **Applied** in `rove/client-core/src/transport.rs` (both quinn configs): `initial_max_data` 224002320, `initial_max_stream_data_uni` 32000000, `initial_max_streams_uni`/`_bidi` 1024, `max_idle_timeout` 20000 ms — upstream `2941f9d1`'s values — while **keeping** rustudio's `datagram_receive_buffer_size(256 KiB)`, which is not advertised and so is not part of the fingerprint. | This is the one place where rustudio's live experience improved rove's transport config rather than the reverse. It fixes a real `FLOW_CONTROL_ERROR` (0x3) death on large places and removes a fingerprint tell. |
| **Replication apply-path completeness.** Round 8: `RepOp::Event` / `Terrain` / `Presence` / `Unhandled` are applied instead of discarded. | **Upstream already at parity here.** `rove/client-core/src/replication.rs` and `runtime_delta.rs` were taken to upstream HEAD this round; upstream's own `9a30e691` (*a remote whose receiver the server removed is dropped, not the session*) is the same class of fix, and its `runtime_delta.rs` already normalised typed elements inside untagged `OnClientEvent` tuples. | rustudio was the one behind; it has now been brought up. No port needed in this direction. |

## Candidates not yet ported (client-side, worth doing next)

1. **Live-join loading lifecycle.** rustudio now fires `ReplicatedFirst.FinishedReplicating`
   and `DataModel.Loaded` exactly once when the initial live world is marked
   loaded, and hides a default `CoreGui.RobloxLoadingGui` three seconds later as
   a logged fallback (`docs/ENGINE-GAPS.md`). rove's join path should be checked
   against the same lifecycle, including place-owned loading GUIs, which
   rustudio deliberately leaves alone.
2. **Contact-flood hysteresis.** Round 7 fix 4a replaced a per-frame contact
   recompute with a `0.04`-standard hysteresis over `touch_pairs`, bounding a
   surge from 1 → 66 entries. rove's `character_contacts.rs` /
   `client-core`'s `contact_state_batch` path should be compared under the same
   crowded-server load before claiming equivalent behaviour.
3. **Replication replay budgeting.** Round 7 fixes 4b/4c defer `replay_queued` in
   `apply_ordered` and tier `live_drain_budget_for_age` at 1 s / 2 s. This is a
   rustudio-internal pipeline concern, but the *policy* (drain budgets by queue
   age so a join's initial burst cannot starve live input) is directly relevant
   to rove's live session and is not Studio-specific.
4. **`require` / module resolution and the game-script API surface.** rustudio's
   API surface is now the 0.751 client's own dump; any rove-side script-facing
   surface should be re-checked against the same dump rather than the 0.745-era
   `roblox-player-scripts-745` tables it currently reads.

## Verification owed

None of the above has been compiled or run: `cargo`/`rustc` are unavailable in
the environment this work was done in. Every item needs `cargo test` plus a live
device join before it is called parity — the same standard
`rove/README-MIRROR.md` already sets ("CI and device validation are required
before claiming compatibility").
