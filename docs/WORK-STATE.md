# Work state, 2026-12-09

> **Draft:** claims about Roblox internals, timing, and symptom causes require
> independent verification. The implementation is not device-verified.

Branch `dev`, version 0.5.2 (the player live client: `crates/rustudio-live`,
`crates/rustudio-join`, `src/live_bridge.rs`). `rustudio-org/rustudio` v0.10.2 is a separate editor upstream;
`alexkkork/rove` is a different live-client project. See `docs/UPSTREAM-0.10.2.md`.

## Done on this branch (committed and pushed)

* Marker readiness gating restored after finding that the old overlay compared
  marker requests to total replies, not marker replies. The old `1/1345`
  interpretation was invalid.
* No permanent drain freeze when `dropped() != 0`: one backlog overflow froze
  the drain for a whole session.
* Audio: decoded PCM cache (one decode per asset), `PcmReader`, loop = rewind.
* Assets: refusals remembered per session (bounded), unversioned asks gated.
* Frame cap: `game_fps_on` / `game_fps` (60/90/120/144), in-game menu row,
  `PlayCap` stepping whole game frames.
* Fast flags: `client_flags::set_override`/`overrides` + an in-game Fast
  Flags page; `client_flags` module wired into rustudio-core.
* 144 Hz: Android window `preferredRefreshRate` request based on the cap and panel
  modes; actual refresh rate requires on-device verification.
* Remotes: instance arguments resolve to the nearest replicated ancestor.

## Next, in order

1. **Hermite receive buffer** for remote roots (`docs/CHARACTER-REPLICATION.md`
   describes the engine's ~100 ms delay + cubic Hermite). This is the
   difference between rove and Roblox's smoothness that a person sees
   first; it also stops the camera-follow jitter on HumanoidRootPart and
   the "VFX at the wrong place" reads (both sample the last-arrived pose).
2. **Character assembly on the receiving side**: run
   `Rig::refresh_attached` for a received character when its joints/welds
   change, so welded gear handles and accessories ride it, and a ragdoll
   (no Humanoid pose) falls through the received part CFrames.
3. **Reset character on the live path**: confirm the client branch before
   changing it (0.10.2's `Health = 0` on the Server side has no consumer
   here).
4. **Server→client remotes**: the core-GUI Manual quality path and gears.
   The outbound side now names instances; the inbound side needs the same
   review (`LiveChange` → runtime gates in `src/live_bridge.rs`).
5. **Port from 0.10.2**, one commit at a time, tests after each:
   classic Gear tools (`eda25356`), `Player:Kick` (`087832ae`), asset
   batch rate-limit fallback (`583abea2`), frames-through-players
   unreliability fixes (`583abea2`), and the op speedups
   (`41e519a`, `4dec21e`, `a438447`, `0d79b6a`, `6c36ed5`, `706bdaa`).

## Budget

Workspace must stay under 128 MB / 10,000 files. `.git` and `target/` live
inside `rove-android`; `target/` is snapshot-excluded, `.git` is not — keep
packs shallow (`--depth 1`) and avoid `git gc --aggressive` (it once cost
the saved patch).
