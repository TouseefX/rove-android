# What 0.10.2 (alexkkork/rove, = rustudio-org/rustudio) is, and what to take from it

Checked in this session (2026-12-09). This matters because the two trees look
alike and are not.

## The finding

`alexkkork/rove` and `rustudio-org/rustudio` are **one codebase** (v0.10.2):
the same crates, the same desktop/server tools. This `dev` branch (0.5.2) is
`TouseefX`'s tree: stock rustudio **plus a player live client** that neither
upstream has.

* 0.10.2 has **no player join**. There is no `crates/rustudio-live`, no
  `crates/rustudio-join`, no `src/live_bridge.rs`. `crates/rustudio-net` is
  Team Create only — its `matchmaker` posts to
  `gamejoin.roblox.com/v1/team-create`, and its crate doc says so.
  (`Play: the player joins after the server has run 77 ms` is Play Solo's
  local join delay, not a network join.)
* So the features this repo exists for — joining a place, other players'
  characters, ragdolls, gears, server→client remotes, FFlags — live only
  here.

The two histories are fully divergent (531 commits one way, 540 the other, no
merge base), so "merge upstream" is not a thing that can happen; the useful
operation is **read 0.10.2 and port specific fixes into this branch**.

A copy of 0.10.2's source is at `/home/user/.cache/scratch/upstream-0.10.2`
(outside the snapshot; re-clone
`git clone --depth 1 https://github.com/rustudio-org/rustudio`).

## Fixes in 0.10.2 worth porting here, in value order

1. **Character assembly follows the root** (`bebe6b9`): the body moves with
   the HumanoidRootPart as one assembly; rove's physics posed only the root
   each frame, so an animation that holds the Torso still (R6 ToolNoneAnim —
   every gear!) left the body behind, 40+ studs away. **This is probably the
   ragdoll/gear visual break the request names.** Files:
   `crates/rustudio-physics/*`, `crates/rustudio-player/src/play*.rs`.
2. **Classic Gear tools** (`eda25356`): the tool weld/equip path and avatar
   properties. `rustudio-core/src/assets.rs`, `rustudio-player/src/play_game.rs`.
3. **`Player:Kick()` disconnect flow** (`087832ae`) — the server's kick is a
   message to the player, not a dropped session.
4. **Asset single-delivery fallback when the batch endpoint rate-limits**
   (`583abea2`) — ours hammers 100k+ asset resolutions.
5. **A per-frame op speedups batch** (`41e519a`, `4dec21e`, `a438447`):
   property reads ~4x, FindFirstChild ~4-20x, GetChildren/GetDescendants
   ~2.7x, Enum lookups ~30x; hierarchy events stop making handles when
   nothing listens; the sandbox frame paces at 60 Hz on a deadline.
   These are Luau-host paths, which is where this client spends its 16-25 ms
   `p6_client_lua` per frame.
6. **`replicatesignal`, FireServer queue depth** (`0d79b6a`, `6c36ed5`):
   2048 events / 8 MiB per step instead of 64 — per-frame remote batches that
   reach the server whole.
7. **Touch listeners re-read each step** (`706bdaa`): a stale pose meant no
   touch was ever detected (their CP9 hang).

Not applicable: Team Create, the desktop app, the browser preview, iOS.

## Method

Port one commit at a time onto `dev`, keeping the 0.5.2 call shape where the
live client depends on it (`Live`, `LiveWorld`, `Handover`), and run the
existing tests. Do not attempt a tree merge.
