# Rove Documentation — Complete Archive (`https://rove.wtf/docs`)

Archived from `https://rove.wtf/docs` and all linked documentation pages and Engine Notes (`54` pages total).

---

## Table of Contents

### Core Documentation
1. [Overview (`/docs`)](#1-overview-docs)
2. [Getting Started (`/docs/start`)](#2-getting-started-docsstart)
3. [Apps & CLI (`/docs/apps`)](#3-apps--cli-docsapps)
4. [Joining a Server (`/docs/join`)](#4-joining-a-server-docsjoin)
5. [Replication (`/docs/replication`)](#5-replication-docsreplication)
6. [Wire Format (`/docs/wire`)](#6-wire-format-docswire)
7. [Executor API (`/docs/executor`)](#7-executor-api-docsexecutor)
8. [sUNC (`/docs/sunc`)](#8-sunc-docssunc)
9. [Performance & Memory (`/docs/performance`)](#9-performance--memory-docsperformance)
10. [Troubleshooting (`/docs/errors`)](#10-troubleshooting-docserrors)

### Engine Notes (`/docs/notes/*`)
11. [Engine Notes Index (`/docs/notes`)](#11-engine-notes-index-docsnotes)
12. [Actor movement commands (`actor-movement`)](#12-actor-movement-commands)
13. [Actor reads after received updates (`actor-received-properties`)](#13-actor-reads-after-received-updates)
14. [Animation loading (`animation-loading`)](#14-animation-loading)
15. [Animation poses (`animation-poses`)](#15-animation-poses)
16. [Assembly angular conversions (`assembly-inertia`)](#16-assembly-angular-conversions)
17. [Assembly grounding (`grounded`)](#17-assembly-grounding)
18. [Attachment and bone transforms (`attachment-transforms`)](#18-attachment-and-bone-transforms)
19. [Attribute notifications (`attribute-notifications`)](#19-attribute-notifications)
20. [Batch movement and joint queries (`bulk-move`)](#20-batch-movement-and-joint-queries)
21. [Camera projection (`camera-projection`)](#21-camera-projection)
22. [CollectionService membership (`collection-membership`)](#22-collectionservice-membership)
23. [Default property values for Instance.new objects (`property-defaults`)](#23-default-property-values-for-instancenew-objects)
24. [Editable animation curves (`animation-curves`)](#24-editable-animation-curves)
25. [Explicit character root transforms (`root-transforms`)](#25-explicit-character-root-transforms)
26. [Hierarchy notifications (`hierarchy-notifications`)](#26-hierarchy-notifications)
27. [Humanoid health (`humanoid-health`)](#27-humanoid-health)
28. [Humanoid state observations (`humanoid-state`)](#28-humanoid-state-observations)
29. [IDA 9.4 cross-check: rove vs. Mac RobloxPlayer (`ida-notes`)](#29-ida-94-cross-check-rove-vs-mac-robloxplayer-arm64--hex-rays)
30. [Instance cleanup (`instance-cleanup`)](#30-instance-cleanup)
31. [Intended Humanoid movement (`move-observations`)](#31-intended-humanoid-movement)
32. [Joint poses (`joint-poses`)](#32-joint-poses)
33. [Linked part colors (`part-colors`)](#33-linked-part-colors)
34. [Local physics observations in Actor scripts (`engine-pose-observations`)](#34-local-physics-observations-in-actor-scripts)
35. [Local WalkSpeed changes (`walk-speed`)](#35-local-walkspeed-changes)
36. [Local Workspace gravity (`local-gravity`)](#36-local-workspace-gravity)
37. [Model pivots and bounds (`model-pivots`)](#37-model-pivots-and-bounds)
38. [Model scaling (`model-scaling`)](#38-model-scaling)
39. [MoveTo completion events (`move-to-completion`)](#39-moveto-completion-events)
40. [Part and assembly mass reads (`part-mass`)](#40-part-and-assembly-mass-reads)
41. [Part collision queries (`spatial-queries`)](#41-part-collision-queries)
42. [Partial movement input (`analog-movement`)](#42-partial-movement-input)
43. [Physics checks against shared world data (`shared-physics-authority`)](#43-physics-checks-against-shared-world-data)
44. [Player and character lifecycle (`player-lifecycle`)](#44-player-and-character-lifecycle)
45. [Point velocity queries (`point-velocity`)](#45-point-velocity-queries)
46. [Property notifications (`property-notifications`)](#46-property-notifications)
47. [Received movement (`received-movement`)](#47-received-movement)
48. [Received part movement (`owned-part-physics`)](#48-received-part-movement)
49. [Rove executor (`executor`)](#49-rove-executor)
50. [Runtime waits and cancellation (`runtime-waits`)](#50-runtime-waits-and-cancellation)
51. [Rust host migration (`rust-host`)](#51-rust-host-migration)
52. [Script velocity and Physics state (`character-dynamics`)](#52-script-velocity-and-physics-state)
53. [Streaming VM startup snapshot (`startup-memory`)](#53-streaming-vm-startup-snapshot)
54. [sUNC update (`sunc-update`)](#54-sunc-update)
55. [Windows (`windows`)](#55-windows)

---

## 1. Overview (`/docs`)

**Wire example shown on landing page:**
- `83` `ID_DATA`
- `03` change property
- `01` scope 1
- `2A 00 00 00` index 42
- `1A 01` property 282
- `00` no reset
- `00 00 00 00` x = 0
- `00 00 28 41` y = 10.5
- `00 00 80 C0` z = −4
- `00` end

**Key Metrics:**
- **35 MB** Phantom Forces, 89,330 instances replicated
- **96.5%** live sUNC score
- **225** executor functions
- **1,952** tests across the crates

Rove is a Roblox client with no Roblox in it. It signs in with your account, asks Roblox for a server, connects over the same QUIC transport the real client uses, decodes everything the server replicates, and runs Luau (game scripts and yours) against that world in the official Luau VM. There's no window and no renderer, which is why a client fits in tens of megabytes and you can run many at once.

### The pieces

`Roblox game server · QUIC` → **`client-core`** (the network) → decoded items → **`live session`** (join · stream · own) → world updates → **`rust_host`** (the engine) + **`Luau VM`** (official, C++) → one process per client → **`session worker`** (terminal) / **`apps`** (desktop · web).

**`rust-client` · `rust_host` (149k lines) — the engine for scripts:**
Everything a script can touch: instances, properties, events, the task scheduler, services, physics, spatial queries, pathfinding, GUI layout, Actors and the executor functions. Written in Rust; reads the world store without expanding it.
Key modules: `world.rs` · `services.rs` · `scheduler.rs` · `local_physics.rs` · `geometry.rs` · `gui.rs` · `source_helpers.rs`.

### What Rove is not

It isn't a renderer or a way to play games yourself, and it doesn't hide from server-side checks. A game whose anti-cheat rejects non-standard clients can still refuse a join, and places with custom loading or terrain-streaming gates can hold back the character until their own handshake finishes.

---

## 2. Getting Started (`/docs/start`)

| Interface | Where it runs | Good for |
| --- | --- | --- |
| Web app (`rove.wtf/rove/`) | Rove's server, from your browser | Trying Rove, a few clients, nothing to install |
| Desktop app | Your Mac | Many clients, your own machine, the encrypted account vault |
| `rove` CLI | Your terminal | Scripting, CI, reproducible captures |

### 1. Get your account cookie
Rove signs in with the `.ROBLOSECURITY` cookie (starts with `_|WARNING:-DO-NOT-SHARE-THIS`).
Rove only sends it to `roblox.com`. In the desktop app it's stored encrypted (AES-256-GCM, key in macOS Keychain); on the web it stays in your browser and in the server's memory until 10 minutes after closing the tab.

### 2. Add the account
Open **Accounts**, paste cookies (one per line) and add. Rove verifies against Roblox immediately.

### 3. Pick a game and launch
On **Play**, paste:
- a place ID or game link,
- a private server share link,
- a server (job) ID,
- `@username` to follow someone into their server when privacy allows.

Server modes: **any**, **same**, **spread**. A **sandbox** launches a local world with the real Luau VM and no Roblox connection.

### 4. Run a script
```lua
local player = game:GetService("Players").LocalPlayer
print("hello from", player.Name, "in", game.PlaceId)

for _, part in workspace:GetDescendants() do
  if part:IsA("BasePart") and part.Name == "SpawnLocation" then
    print("spawn at", part.Position)
  end
end
```
Scripts sent before readiness queue up (up to 8 per client). Scripts marked ⚡ auto-execute.

### From the terminal
```sh
rove auth --credential-file cookie.txt
rove join --place-id 1818 --credential-file cookie.txt \
  --session-seconds 60 --script hello.luau --lightweight
```
Every command prints one JSON object and exits non-zero on failure.

### Lightweight and physics
- **Lightweight:** keeps untouched parts in compact form and evicts distant pristine parts (~35–50 MB for 90,000-instance games).
- **Physics:** simulates the character and locally owned parts (`MoveTo`, jumping, script edits) and sends poses so the server accepts them. Without it, the character stays where the server put it.

---

## 3. Apps & CLI (`/docs/apps`)

Every way of running Rove ends in one `rove-session-worker` process per client, each with its own Luau VM.

### Desktop app
Seven pages: **Home** ⌘1, **Accounts** ⌘2, **Play** ⌘3, **Servers** ⌘4, **Execute** ⌘5, **Monitor** ⌘6, **Settings** ⌘7. Command menu: ⌘K.

#### Accounts
- Vault: `vault.bin`, encrypted with AES-256-GCM; 256-bit random key in macOS Keychain.
- UI never sees cookies, only account view (name, alias, group, colour, status, Robux).
- On launch, cookie is passed via a single-use user-only file deleted upon sign-in, exit, or 45s.

#### Launching options
| Option | Range | What it does |
| --- | --- | --- |
| Server | any · same · spread · by ID | **Same** finds one server with room for everyone, or follows the first account in. **Spread** sends each account to a different, emptiest-first server. |
| Auto-rejoin | on/off | Rejoins after disconnect, backing off 5, 10, then 20 s; stops after 3 disconnects in 10 min. |
| Physics | on/off | Simulate the character and owned parts. |
| Lightweight | on/off | Compact world storage and far-part eviction. |
| Luau memory | 8–512 MB | Script allocator cap per client. |
| Stay until I leave | on/off | No session timer (capped at 30 days). Off: 1–60 minutes. |
| Stagger | 0–30 s | Pause between accounts in a batch. |

#### Execute
Monaco editor with tabs, auto-execute toggles, client picker, filterable output. ⌘↵ runs, ⌘S saves, ⌘N new script. Script limit: 1 MiB.

### Web app (`rove.wtf/rove`)
- Private per-visitor accounts, clients, scripts, settings.
- Cookies stay in browser + server memory; server stops clients and erases session 10 min after tab closes.
- Profile stored under hash of a random cookie key on `rove.wtf`.
- Limits: 3 clients/visitor, 20/server, 20 accounts, 200 scripts/session.

### Terminal UI (`rove-terminal`)
Built with `embedded-worker` feature.
Shortcuts: `F1` help, `F2` find game, `F3` physics, `F4` lightweight, `F8` graph window, `Alt+1/2/3` overview/console/network, `Ctrl+K` actions, `Ctrl+T` theme, `Ctrl+E` filter, `Ctrl+L` clear, `Ctrl+D` leave, `Ctrl+Q` quit.
Colon commands: `:join`, `:search`, `:run PATH`, `:status`, `:save` (CSV), `:sandbox`, `:view`, `:theme`, `:filter`, `:clear`, `:leave`, `:quit`, `:help`.

### The `rove` command
| Command | What it does |
| --- | --- |
| `auth` | Checks cookie: `{"account_authenticated":true,"identity":"verified"}` |
| `join` | Joins a live server |
| `run` | Runs a script against a world snapshot (with optional deltas) |
| `replay` | Replays a packet capture into a world, then runs one script |
| `replay-stream` | Feeds a capture packet-by-packet into a running VM |
| `repl` | Interactive Luau against a snapshot (`:paste`/`:end`, `:status ID`, `:quit`) |
| `console` · `serve` | Long-running VM behind a socket, or local web UI on port 5467 |
| `submit` · `status` · `leave` | Talk to running `console` or `serve` |
| `snapshot` | Prints the merged world snapshot |

```sh
rove join --place-id ID [--job-id UUID] --credential-file FILE \
  --session-seconds 1..3600 [--physics | --no-physics] [--lightweight] \
  [--script FILE] [--lua-memory-mib 8..1536]
```
- Target: one of `--place-id`, `--private-link-file FILE`, or `--owned-private-server-file FILE`.
- `--transport-seconds 1..30`: probe connection only.
- Neither `--session-seconds` nor `--transport-seconds`: allocation only.
- `--lightweight` caps cold property cache at 1 MiB.
- `bin/rove-exec PLACE SCRIPT [SECONDS]` wraps `rove join` with lightweight + physics on.

---

## 4. Joining a Server (`/docs/join`)

9-step flow:
1. Sign in (`GET users.roblox.com/v1/users/authenticated` → `200 { id, name, displayName }`)
2. Find the place
3. Ask for a server
4. Connect
5. Log in
6. Schema
7. Initial world
8. Streaming
9. Scripts run

### Asking for a server (`gamejoin.roblox.com`)
Posts with place ID and fresh `gameJoinAttemptId`:
- `/v1/join-game` — public place
- `/v1/join-game-instance` — specific server (`--job-id` as `gameId`)
- `/v1/join-private-game` — private server (`linkCode` or `accessCode`)

Uses Windows player User-Agent with current client version from `clientsettings.roblox.com` (cached 6 hours). Retries 403 once with `x-csrf-token` per host; challenge headers are never retried.

| Status | Meaning | What Rove does |
| --- | --- | --- |
| `0`, `1` | No server yet | Retries every 3 s, up to 8 attempts |
| `2` | Ready | Verifies account & place, connects |
| `13` | Flooded (rate limited) | Retries every 6 s |
| `22` | Queued | Polls up to 60 checks (~3 min) |
| `6` | Server full | Stops: "That server is full" |
| other | Rejected | Stops and shows Roblox's message |

### The connection
QUIC via `quinn`, verifying server cert against certificate hashes from join answer (not CA). WebTransport session at `/wt` with capabilities header. Every UDP datagram wrapped in Roblox routing header + routing token.

| Setting | Value |
| --- | --- |
| ALPN | `h3` |
| Idle timeout | 15 s, keep-alive every 2 s |
| Connect timeout | 20 s |
| Required capability | Bytecode range (`0x100000`); failure → `bytecode-range-negotiation-unavailable` |

### Logging in (5 packets in order)
1. **Early auth (`0xA8`)** — built from ticket blobs
2. **Protocol sync (`144`)** — protocol version `36`, bytecode range `13–14`, server identity fields
3. **Verification (`146`)**
4. **Ticket (`138`)** — user ID, ticket, version, checksum, session ID
5. **Server ID (`143`)** — empty

Server responds with feature flags (`147`), network schema (`151`), and top-level services (`129`).

### Getting the world & starting scripts
- Replication streams `ID_DATA` (`131`) and `ID_ISR` (`161`).
- Streaming places: Rove sends replication focus (`26`) per received region and a streaming resume once any region arrives.
- Scripts start when: tag `13` (`JoinDataCompleted`) arrives **and** `LocalPlayer` is known.
- Game scripts run if `LocalScript` in `ReplicatedFirst`, `Character`, `PlayerScripts`, `PlayerGui`, or `Backpack`, or `Script` with `RunContext == Client` (not disabled). Bytecode is verified against Roblox public signing keys.

### Leaving
| Packet | Recorded as |
| --- | --- |
| `21` | `disconnection_notification` |
| `22` | `connection_lost` |
| `142` | `protocol_mismatch` (reason 259) |
| `152` / `250` | `server_kick` (reason 267), with kick message |
| `146` not verified | `placeid_verification_failed` (reason 263) |

---

## 5. Replication (`/docs/replication`)

### The stream
| Packet | What's in it |
| --- | --- |
| `129` globals | Top-level services (`Workspace`, `Players`, `ReplicatedStorage`, …) and client scope. Always first. |
| `131` `ID_DATA` | Replication items (creates, property changes, events, deletions, streaming regions). Ends with item `0`. |
| `161` `ID_ISR` | Instance state: compact frequent physics updates (positions, rotations, velocities). |

Packet `151` delivers the **schema** (numbering every class, property, event, enum) first.

### Instances and references
- `Guid` = `varuint32 scope` + `u32 index` (scope `0` = null). Pending unresolved `$ref`s resolve when target arrives.
- **New instance (`2`)**: Guid, class ID, two property loops (refs/strings first, then others), parent.
- **Property change (`3`)**: Guid, property ID, value.
- **Deletions**: single (`1`) or batched (`27`).
- **Initial join data (`11`, `22`)**: Zstd-compressed batches. `22` splits into shared strings (16-byte Blake2b-128 key + bytes, reused by key), instance batches with skip ranges, and net assets. Tag `16` signals `12` (`TopReplicationCompleted`) and `13` (`JoinDataCompleted`).

### Replication items (`46` total, `31` packets, `65` property types, `34` attributes)
`0` End Item (Both) · `1` Delete Items (Both) · `2` New Items (Both) · `3` Change Property Items (Both) · `4` Marker Items (Both) · `5` PingItem (Both) · `6` PingBackItem (Both) · `7` Event Invocation Items (Both) · `8` Request Character Items (C->S) · `9` PmcConfig / Rocky (Both) · `10` CFrame Ack Items (C->S) · `11` Join Data Items (S->C) · `12` Delete Pure Object Items (C->S) · `13` Stream Data Items (S->C) · `14` Region Removal Items (C->S) · `15` Instance Removal Items (C->S) · `16` Tag Items (S->C) · `17` Stats Items (S->C) · `18` Other Items 4 (C->S) · `19` Resolve Atomic Tree Items (S->C) · `20` Streaming Info Items (S->C) · `21` Change Attribute Items (Both) · `22` Join Data Items V2 (S->C) · `23` Stream Terrain Item · `24` Stream Prefetch Info (S->C) · `25` Stream Prefetch Request (Both) · `26` Stream Replication Focus (Both) · `27` Destroy Items (S->C) · `28` Client Quota Stream Update (C->S) · `29` Stream Model Persistent Player Add (S->C) · `30` Stream Model Persistent Player Remove (S->C) · `31` Client QoS (S->C) · `32` Change Inst Item Guacamole (S->C) · `33` Change ObjProp Item (C->S) · `34` Deferred SharedString · `35` ISRTimestamp (Both) · `36` Stream Replication Focus Remove (Both) · `37` Stream Pin Data (S->C) · `38` Unused · `39` Stream Replication Focus Frustum (S->C) · `40` Stream Replication Focus Frustum Remove (Both) · `41` Instance Intent (S->C) · `42` Stream Excluded Instances · `43` Region Terrain LOD Removal (C->S) · `45` Cluster (Top 141) · `46` Touch (Top 134).

### Physics state (`ID_ISR` `161`)
13-byte header (`step`, `group_count`, `default_scope`); per-group (`object_count`, `lod 0..3`, `time_delta`); per-object (`Guid`, `class`, dirty-bitmask, dirty props). Uses **AdaptivePV** encoding: zero-bit header, 12–52 bits per non-zero vector by magnitude bucket, 0/4/5/6-byte equal-area spherical rotations.

### Ownership
Rove reads `NetworkOwnerV3`, **comparing it to the session-local id of `Terrain`'s owner (the server), not to the world scope**. Owned parts run local physics and send outbound `ID_ISR` + CFrame acks (`10`). Unowned parts apply server poses (`133`/`231`, up to 256/tick) while keeping local script overrides.

### Streaming & Storage
- Focus item (`26`) sent per received region (512 studs) + streaming resume after first region lands.
- Storage: compact record (interned class/parent + 40-byte packed property block with 53 binary value tags). Untouched records don't expand; lightweight mode evicts pristine parts >384 studs every 250 ms.

---

## 6. Wire Format (`/docs/wire`)

Little-endian everywhere. Variable-length integers use unsigned LEB128; signed integers use zig-zag `(u >> 1) ^ -(u & 1)`.

### Primitives
- `readUInt8` / `readInt8` — 1B
- `readBool` — `u8` (0/1, 1B)
- `readUInt16` / `readInt16` — 2B LE
- `readUInt32` / `readInt32` — 4B LE
- `readUInt64` / `readInt64` — 8B LE
- `readFloat` / `readDouble` — IEEE-754 `f32` (4B LE) / `f64` (8B LE)
- `readVarUInt32` / `readVarUInt64` — Unsigned LEB128 (7 bits/byte, max 5B / 10B)
- `readVarUInt16` — Unsigned LEB128 `<= 0xFFFF`
- `readZigZagInt32` / `readZigZagInt64` — `(u >> 1) ^ -(u & 1)`
- `readBoundedString` — `u32 len` LE + bytes
- `readVarIntString` — `varuint32 len` + bytes
- `RakString::Deserialize` — `u16 len` LE + bytes (packet `147`)
- `Replicator::readGuid` — `varuint32 scope`: `0` -> Null (1B); else `u32 index` LE
- `StreamRegion::Id::read` — `u8 is_i32`: `0` -> `3 x i8` (4B); `1` -> `3 x i32` LE (13B)
- `readCompressedBitStream` — `u32 comp_len` LE + `u32 raw_len` LE + Zstd frame
- `readContextTrail` — Per unresolved `SharedString`/`ProtectedString` (`6, 46, 47`): 16B key + `u8 cached` (`1` = 0B; `0` = `varuint32 len` + bytes)

### CFrames
`3 x f32` position + `u8` orientation byte:
- `1..=36`: 24 axis-aligned basis selectors (13 bytes total)
- `0`: full rotation follows — 9 `f32` matrix (49 bytes total) or 6-byte packed quaternion (19 bytes total).

---

## 7. Executor API (`/docs/executor`)

**225 functions and aliases**; threads start at identity `8`.

### Environment & identity
- `getgenv() -> table` — executor shared globals
- `getrenv() -> table` — game globals (own `_G`; `game`/`workspace` live)
- `getsenv(script) -> table?` — `nil` in Actor VM; errors if never ran
- `gettenv` / `getthreadenv` — thread environment table
- `identifyexecutor` / `getexecutorname` -> `("rove", "1.00")`
- `getthreadidentity` / `getidentity` / `getthreadcontext` -> number (default `8`)
- `setthreadidentity` / `setidentity` / `setthreadcontext`
- `checkcaller() -> boolean`
- `getcallingscript` / `getcaller` -> `Instance?`
- `isparallel() -> boolean`
- `getfflag(name)` / `setfflag(name, val)` — max 512 entries, 4096B strings, strips `FFlag`/`DFInt`/`FString` (stored per VM; engine does not read back)
- `gethui() -> Instance` — session `CoreGui`
- `getfpscap()` / `setfpscap(fps)` — 0 = uncapped, clamped to 10,000, default 60
- `isrbxactive` / `isgameactive` / `iswindowactive`
- `setclipboard` / `toclipboard` / `setrbxclipboard` / `getclipboard` — up to 128 KiB
- `messagebox(text, caption?, flags?) -> 1` — logs `[caption] text` to console

### Closures & hooking
- `loadstring(source, chunkname = "=(loadstring)") -> (fn?, err?)` — source up to 100 MiB
- `loadfile(path)` / `dofile(path, ...)`
- `hookfunction` / `replaceclosure` `(target, hook) -> orig` — in-place C/Luau re-routing; errors `"inactive prototypes cannot be hooked"` on `getprotos`
- `restorefunction(f)`
- `hookmetamethod(obj, name, hook) -> orig?`
- `newcclosure(f, debugName = "newcclosure")` — yield-capable
- `clonefunction` / `clonefunc`
- `iscclosure`, `islclosure`, `isexecutorclosure` / `checkclosure` / `isourclosure`, `isnewcclosure`
- `getscriptclosure` / `getscriptfunction`

### Metatables & namecalls
- `getrawmetatable(v)`, `setrawmetatable(v, mt?)`
- `getnamecallmethod` / `get_namecall_method` / `getnamecall` / `get_namecall`
- `setreadonly(t, bool)`, `isreadonly(t)`, `makereadonly` / `make_readonly`, `makewriteable` / `make_writeable`

### Functions, stacks & GC
- `getconstants` / `getconstant`, `setconstant`
- `getupvalues` / `getupvalue` / `getupvals` / `getupval`, `setupvalue` / `setupvalues` / `setupval` / `setupvals`
- `getprotos` / `getproto(f, i, active?)`
- `getstack(level >= 1, index?)`, `setstack` (requires interpreted non-native frame)
- `getinfo` / `getfuncinfo` / `getfunctioninfo` (1 arg; fields: `what, source, short_src, name, linedefined, lastlinedefined, currentline, nups, numparams, is_vararg, func`)
- `getfunctionhash(f)` — 96 hex chars (SHA-384)
- `getcallstack`, `isvalidlevel` / `validlevel`, `getreg` / `getregistry`
- `getgc(includeTables?)`, `filtergc(kind, options?, returnOne?)` (options: `Name`, `Constants`, `Upvalues`, `Hash`, `IgnoreExecutor=true`, `Keys`, `Values`, `KeyValuePairs`, `Metatable`)
- `getallthreads` / `getthreads`, `getcurrentthread`, `getscriptfromthread`
- `dumpstring(source | script)` — up to 128 KiB, debug level 2

### Scripts
- `getscripts()`, `getrunningscripts()`, `getloadedmodules()`
- `getscriptbytecode` / `dumpstring`
- `getscripthash(script)` — SHA-384 hex (raises if unavailable)
- `decompile(script)` — pinned Tovek decompiler, checksum-verified; bytecode up to 512 KiB (v4–14), 10s timeout, up to 4 MiB output, compile-checked

### Instances & properties
- `getinstances()`, `getnilinstances()`, `getinstancelist` / `getinstancecache`
- `cloneref` / `clonereference`, `compareinstances(a, b)`
- `gethiddenproperty(inst, name)` / `sethiddenproperty(inst, name, val)` (`Tags`, `NetworkOwnerV3`, `DefinesCapabilities`, `isPlayerScript` read-only; `FallenPartsDestroyHeight` clamped `±1e9`, `RootPriority` `-128..127`)
- `gethiddenproperties` / `getproperties(inst)`
- `isscriptable(inst, name)`, `setscriptable(inst, name, on)`
- `saveinstance` / `saveplace(target?, options?)` — XML v4 `.rbxlx`/`.rbxmx`, deterministic `RBX...` referents; options: `FilePath`, `Decompile`, `RemovePlayerCharacters`, `NilInstances`, `ReturnString`
- `game:GetObjects(uri)` — accepts `rbxasset://workspace/...`
- `isnetworkowner` / `getnetworkowner(part)`
- `getsimulationradius` / `getsimradius`, `setsimulationradius` / `setsimradius(r, max?)` (`math.huge` clamped to `1e9`)

### Signals & interaction
- `getconnections(signal)` — newest first, includes Actor VMs (`Connected`, `Enabled`, `LuaConnection`, `Function`, `Thread`, `Fire`, `Defer`, `Enable`, `Disable`, `Disconnect`)
- `firesignal(signal, ...)`
- `replicatesignal(signal, ...)` — up to 64 queued rows, 256 KiB total; args must match server signature
- `cansignalreplicate(signal)`
- `getcallbackvalue` / `getcallbackfunction` / `getcallbackmember` / `getcallbackthread`, `setcallbackvalue` / `...`
- `fireclickdetector(detector, distance?, event = "MouseClick")` (`MouseClick`, `RightMouseClick`, `MouseHoverEnter`, `MouseHoverLeave`)
- `fireproximityprompt(prompt, holdDuration?, skip?)`
- `firetouchinterest` / `firetouchtransmitter(part, other, state: 0 | 1 | boolean)`

### Input, Files, Console, Network, Encoding, Teleports, Actors, Physics, Drawing
- **Input (synthetic):** `keypress` / `keyrelease`, `iskeydown`, `mouse1click` / `mouse1press` / `mouse1release`, `mouse2click` / `mouse2press` / `mouse2release`, `mousemoveabs` / `mousemoverel`, `mousescroll`
- **Files (in-memory VM workspace, defaults 100 MiB/file, 256 MiB total, 512 entries, executable/archive extensions refused):** `readfile`, `readfilechunk(path, offset, len <= 65536)`, `writefile`, `appendfile`, `isfile`, `isfolder`, `makefolder`, `delfolder`, `delfile`, `listfiles`, `getfileinfo`, `getcustomasset` / `getcustomassetdata`, `setworkspacequota`
- **Console (max 128 KiB):** `rconsoleprint`/`consoleprint`/`printconsole`/`rprintconsole`, `rconsoleinfo`/`warn`/`err`/`error`, `rconsoleclear`, `rconsolesettitle`, `rconsolecreate`/`destroy`/`show`/`hide`/`reset`, `rconsoleinput`
- **Network:** `request` / `http_request` (20s timeout, 3 redirects, 16 MiB response; non-2xx returned), `HttpGet` / `httpget`, `HttpPost` / `httppost`, `WebSocket.connect` (max 16 sockets, 128 KiB/msg; `Send`, `Close`, `OnMessage`, `OnClose`)
- **Encoding & compression:** `base64_encode`/`decode`, `jsonencode`/`jsondecode`, `lz4compress`/`lz4decompress` (256 KiB), `zstdcompress`/`zstddecompress` (256 KiB in, 32 MiB out), `hmac`
- **Teleports:** `queue_on_teleport` (16 entries, 128 KiB each), `clear_teleport_queue`, `getteleportqueue`
- **Actors:** `getactors()`, `run_on_actor(actor, source, ...)` (returns values if finished in first 50 ms slice), `create_comm_channel()`, `get_comm_channel(id)` (up to 256 channels)
- **Physics:** `stepphysics(dt, parts?)` (dt ≤ 2s, ≤ 120 substeps, ≤ 4,096 parts), `setphysicsenabled(on)`, `isphysicsenabled()`
- **Drawing (max 512 objects):** `Drawing.new("Line"|"Square"|"Circle"|"Text"|"Image"|"Triangle"|"Quad")`, `Drawing.ToSVG(w, h)`, `Drawing.Fonts` (`UI`, `System`, `Plex`, `Monospace`), `isrenderobj`, `getrenderproperty`, `setrenderproperty`, `cleardrawcache`
- **Libraries:** `crypt` (`base64encode`, `base64decode`, `encrypt`, `decrypt`, `generatebytes`, `generatekey`, `hash`, `hmac`, `pbkdf2`, `derive`, `hex_encode`, `hex_decode`), `cache` (`invalidate`, `iscached`, `replace`, `cloneref`, `compareinstances`, `cached`), `debug` (extended), `Drawing`, `WebSocket`/`websocket`/`ws`, `http`, `base64`.

---

## 8. sUNC (`/docs/sunc`)

- **Score:** **96.5% (83 of 86 tests)** on **sUNC 2.1.5**, executor **rove 1.00**, tested **Nov 19, 2026** (`https://r.sunc.su/Nf07BOkppQ`).
- Real C++/Rust implementations inside the official Luau VM (bytecode v13–14): in-place `hookfunction`, non-materializing `getinstances`, real Signal/Connection objects including Actor VMs.

---

## 9. Performance & Memory (`/docs/performance`)

Lightweight mode measurements (Nov 2026):
| Game | Instances replicated | Resident memory |
| --- | --: | --: |
| Grow a Garden | 109,886 | 38 MB |
| Blox Fruits | 94,526 | 44 MB |
| Phantom Forces | 92,613 | 48 MB |
| Steal An Egg | 61,740 | 46 MB |
| Adopt Me! | 43,399 | 48 MB |
| Murder Mystery 2 | 34,228 | 52 MB |
| Dandy's World | 30,271 | 47 MB |
| DOORS | 24,767 | 51 MB |
| Classic Crossroads | 5,575 | 41 MB |

- Compact records (interned class/name/parent + 40-byte packed property block with 53 binary tags); `Instance.new` shares constructor defaults; far-part eviction every 250 ms (>384 studs, 2,048/pass); lazy enums (~660 types, 5,000+ items); mimalloc returns unused pages.
- Idle 100k-part world: ~52 MB (`483 B/instance`).
- Suite: **1,952 tests** across crates (`1,628` in client), zero compiler warnings.

---

## 10. Troubleshooting (`/docs/errors`)

- **Signing in:** cookie format check; 401 expired; account challenge (captcha/2-step); rate limits.
- **Joining:** `Status 22` queued (3 min cap); `Status 13` rate limit (retries every 6 s); `Status 6` server full; `bytecode-range-negotiation-unavailable` (server didn't accept capability); `connection-timeout` / `connection-failed` (20 s UDP/QUIC); `public-trust-asset-unavailable` / `public-trust-provenance-mismatch` (Roblox public script-signing keys missing/mismatched).
- **While playing:** `server_kick`, `connection_lost` / `disconnection_notification`, `protocol_mismatch`, `placeid_verification_failed`, `Luau engine stopped: …`, auto-rejoin (up to 3 in 10 min).
- **Scripts:** waiting for live world, 1 MiB script cap, `network await requires a managed scheduler thread` (wrap in `task.spawn`), workspace path errors, buffer/limit errors.
- **Web app:** max 3 clients/visitor, max 20 server slots, too many tabs.

---

## 11. Engine Notes Index (`/docs/notes`)

All 44 Engine Notes from `github.com/alexkkork/rove/blob/main/docs/*.md` are archived in full below.

---

## 12. Actor movement commands
_Source: `docs/actor-movement.md`_

Actor movement commands join the root movement queue after their local mutation journal merges (`Move`, `MoveTo`, `Jump`, `ChangeState`, `SetStateEnabled`, `PivotTo`, `AssemblyLinearVelocity`, `WalkSpeed`, `Gravity`, and `WalkToPoint`/`WalkToPart` cancellation).
- Root assigns one monotonically increasing sequence across root and Actor commands; each row retains `actor_origin`, `actor_sequence`, and `mutation_cursor`.
- Replaying an Actor property journal suppresses newly generated movement commands (`pcall`-catchable allowance before each Actor advances; shared limit 256 commands/response).
- VM owner and receive-thread queues retain at most 512 commands; each physics step drains at most 256 without coalescing.

## 13. Actor reads after received updates
_Source: `docs/actor-received-properties.md`_

Actor synchronization prepares notifications against old Actor state, clears overrides touched by accepted received property actions, and adopts the root's committed world before publishing callbacks.
- Shares invalidation rules for public wire aliases, `BasePart` frame aliases, `Attachment` pose aliases, `Humanoid` state feedback, `Name`, and `Parent`.
- Eligible receipts: `actor_received_seq < receipt <= committed_root_seq`. Unrelated local overrides survive; scans hierarchy headers without expanding untouched shared records.

## 14. Animation loading
_Source: `docs/animation-loading.md`_

`Animator:LoadAnimation` requests assets via a Rust worker. Supports binary RBXM and XML RBXMX `KeyframeSequence` files (including gzip). `CurveAnimation` and facial/retargeting playback remain unfinished.
- **Local files:** `rbxasset://...` resolved under `--content-root`, `ROBLOX_CONTENT_DIR`, or discovered Roblox content dir.
- **Editable clips:** `AnimationClipProvider:GetAnimationClipAsync` and `KeyframeSequenceProvider:GetKeyframeSequenceAsync` return detached `KeyframeSequence` trees (`GetKeyframes`, `GetPoses`, `GetSubPoses`, `GetMarkers`; 32 pending/VM, 128 nodes/frame within 256 KiB budget, max 65,536 nodes, 60s timeout).
- **Live sessions:** `rbxassetid://` and `/asset?id=` use the join's authenticated HTTP session against Roblox asset-delivery API + rbxcdn (without forwarding cookies).
- **Limits:** 1 loading thread, 128 cached/pending assets, 256 pending requesters, 4 MiB input, 8 MiB decoded cache; errors recorded in `animation_load_errors`.

## 15. Animation poses
_Source: `docs/animation-poses.md`_

`AnimationTrack` samples decoded `KeyframeSequence` poses and drives `Motor6D` and `Bone` transforms in Rust (after `PreAnimation`, before `PreSimulation`). Priority & weight blending, seeking, reverse, loops, fades, markers.
- Local registration: `AnimationClipProvider:RegisterActiveAnimationClip`, `KeyframeSequenceProvider:RegisterActiveKeyframeSequence`, `KeyframeSequenceProvider:RegisterKeyframeSequence` (`active://rove-...` or `hash://rove-...`).
- Easing: Constant, Linear, Elastic, Bounce, legacy Cubic, CubicV2.
- Limits: 16 MiB clip cache, 128 assets, 256 tracks, 65,536 pose samples/clip, 4,096 targets/frame, 65,536 channel evaluations/frame; errors in `animation_pose_errors` / `joint_pose_errors`.

## 16. Assembly angular conversions
_Source: `docs/assembly-inertia.md`_

Implements `BasePart:AngularAccelerationToTorque(acceleration, angularVelocity?)` (`torque = I * alpha + w × (I * w)`) and `BasePart:TorqueToAngularAcceleration(torque, angularVelocity?)` via scaled Cholesky factorization.
- Supports blocks, balls, cylinders, wedges, corner wedges; excludes `Massless` non-root members; anchored/non-Workspace returns infinite torque / zero angular accel. Max 4,096 members; mesh/union inertia not inferred.

## 17. Assembly grounding
_Source: `docs/grounded.md`_

`BasePart:IsGrounded()` queries the rigid-joint graph: true if anchored or rigidly joined to an anchored member (floor contact does not count). Missing anchoring or unresolved required joints errors rather than fabricating `false`.

## 18. Attachment and bone transforms
_Source: `docs/attachment-transforms.md`_

Computes `Attachment` and `Bone` coordinates across ancestor attachments, bones, parts, models, and cameras (Folders don't break chain; part uses `CFrame` independent of `PivotOffset`).
- Bindings: `CFrame`, `Position`, `Orientation`, `Rotation`, `Axis`, `SecondaryAxis`, `WorldCFrame`, `WorldPosition`, `WorldOrientation`, `WorldRotation` (RO), `WorldAxis`, `WorldSecondaryAxis`, `GetAxis`, `SetAxis`, `GetSecondaryAxis`, `SetSecondaryAxis`, `GetConstraints`, `Bone.Transform`, `TransformedCFrame`, `TransformedWorldCFrame`.
- Max 4,096 watched properties per VM.

## 19. Attribute notifications
_Source: `docs/attribute-notifications.md`_

Exposes `AttributeChanged(name)` and `GetAttributeChangedSignal(name)` in receipt order. Distinguishes known `nil` from unavailable attribute state. Only touched attribute maps are copied for diffing; movement receipts bypass planning.

## 20. Batch movement and joint queries
_Source: `docs/bulk-move.md`_

`WorldRoot:BulkMoveTo` runs in Rust; `CFrame` assignment on parts in Workspace/WorldModel uses the same rigid-component transaction.
- Shared graph powers `GetConnectedParts`, `GetJoints`, `GetRootPart`, `AssemblyRootPart`, `Active`, assembly mass across `Weld`, `Snap`, `ManualWeld`, `Motor`, `Motor6D`, `WeldConstraint`.
- `FireAllEvents` vs `FireCFrameChanged` (suppresses `Position`/`Orientation`/`Rotation`). Max 4,096 requests and 4,096 expanded parts.

## 21. Camera projection
_Source: `docs/camera-projection.md`_

Implements `WorldToViewportPoint`, `WorldToScreenPoint`, `ViewportPointToRay`, `ScreenPointToRay` on `Camera` and `ViewportCamera`.
- Accepts `display` snapshot/delta metadata: `{"display":{"size":[800,600],"device_insets":[0,0,0,0],"core_insets":[0,36,0,0]}}` (max 32768/axis).
- Supports `Vertical`, `Diagonal`, and `MaxAxis` `FieldOfViewMode` (1..120 vertical FOV), `ViewStretch` (Diagonal + non-unit ViewStretch unsupported). Explicit orthographic errors.

## 22. CollectionService membership
_Source: `docs/collection-membership.md`_

`GetInstanceAddedSignal(tag)` / `GetInstanceRemovedSignal(tag)` track tagged instances entering/leaving DataModel (including ancestor moves, `Destroy`, `ClearAllChildren`, `Debris`). Also documents Actor private result revisions for multi-write batches and same-frame create+destroy tombstones.

## 23. Default property values for Instance.new objects
_Source: `docs/property-defaults.md`_

`rust-client/src/rust_host/instance_new_defaults.rs` holds **3,164 defaults across 331 creatable classes**, generated from `rbx_reflection_database`. Applied only as fallback on client-created instances (missing properties on server-replicated objects still error).

## 24. Editable animation curves
_Source: `docs/animation-curves.md`_

Implements `FloatCurve`, `RotationCurve`, `Vector3Curve`, `EulerRotationCurve`, and `FloatCurveKey` (`GetKeys`, `GetKeyAtIndex`, `GetKeyIndicesAtTime`, `InsertKey`, `RemoveKeyAtIndex`, `SetKeys`, `GetValueAtTime`, `Length`, `X/Y/Z`, `GetAnglesAtTime`, `GetRotationAtTime`). Limits: 16,384 keys/curve, 8 MiB/world.

## 25. Explicit character root transforms
_Source: `docs/root-transforms.md`_

Writing `CFrame`, `PivotTo`, `BulkMoveTo`, `Position`, `Orientation`, or `Rotation` on the local character's root emits a bounded `PivotTo` command to the predictor (cancels earlier `MoveTo`), validating finite coordinates `< 1e9` and right-handed orthonormal rotation before mutation. Does not fake server acceptance.

## 26. Hierarchy notifications
_Source: `docs/hierarchy-notifications.md`_

Moving a subtree fires `DescendantRemoving` (root first) → `ChildRemoved` → `DescendantAdded`, plus `AncestryChanged` and `Parent` listeners. Uses deferred delivery; movement-only receipts skip planning.

## 27. Humanoid health
_Source: `docs/humanoid-health.md`_

Exposes `HealthChanged`, `Died`, and `TakeDamage` (respecting `ForceField` beside Humanoid, under root, or under non-Workspace ancestor; direct `Health =` bypasses). Uses `_humanoid_health_silent` and `_humanoid_died` internal journal markers for Actor replay. Received health is authoritative and never clamped.

## 28. Humanoid state observations
_Source: `docs/humanoid-state.md`_

`GetState` and `StateChanged(old, new)` + per-state entry/exit signals (`FallingDown`, `Ragdoll`, `GettingUp`, `Jumping`, `FreeFalling`, `Strafing`, `PlatformStanding`), `Running(speed)`, and `StateEnabledChanged`. Unknown initial state stays unknown; received state overrides local feedback.

## 29. IDA 9.4 cross-check: rove vs. Mac `RobloxPlayer` (ARM64 + Hex-Rays)
_Source: `docs/ida-notes.md`_

Verified against `RobloxPlayer.i64` (233k symbols, 137 network vtables, 83 packet item classes).

### Transport mapping
- `RBX::RbxTransport::Impl::QuicMultiplexedConnection` ↔ `client-core/src/transport` (`quinn` + `wtransport`)
- `RBX::Network::RakNetConnection` ↔ unused on live QUIC path

### `RBX::Network::BitStream` Primitives
- `sub_1016352F8`/`23C`: `readUInt8`/`readInt8` (1B)
- `sub_101635548`: `readBool` (`u8` 0/1)
- `sub_10163548C`/`3D0`: `readUInt16`/`readInt16` (2B LE)
- `sub_101634FEC`/`F30`: `readUInt32`/`readInt32` (4B LE)
- `sub_101635180`/`0C4`: `readUInt64`/`readInt64` (8B LE)
- `sub_101635574`/`630`: `readFloat`/`readDouble` (`f32`/`f64` LE)
- `sub_1016347C4`/`878`: `readVarUInt32`/`readVarUInt64` (LEB128 max 5B/10B)
- `sub_10163579C`: `readVarUInt16` (`<= 0xFFFF`)
- `sub_1016349A0`/`9E4`: `readZigZagInt32`/`readZigZagInt64`
- `sub_1016358A4`: `readBoundedString` (`u32 len` LE + bytes)
- `sub_101634B24`/`104EAFE90`: `readVarIntString` (`varuint32 len` + bytes)
- `sub_105034A48`: `RakString::Deserialize` (`u16 len` LE + bytes, pkt `147`)
- `sub_104DDC584`: `Replicator::readGuid` (`varuint32 scope`; `0` = Null 1B; else `u32 index` LE)
- `sub_105030414`: `StreamRegion::Id::read` (`u8 is_i32`: `0` → `3×i8`, `1` → `3×i32` LE)
- `sub_104ED3A6C`: `readCompressedBitStream` (`u32 comp_len` LE + `u32 raw_len` LE + Zstd)
- `sub_104EC5D0C`: `readContextTrail` (`16B` key + `u8 cached`; if `0`, `varuint32 len` + bytes)

### Top-level packet switch (`ClientReplicator::onReceive` `sub_104DABB58` / alt `sub_104DADAFC`)
| Std ID | Alt | Name | IDA Handler | Wire Format |
| --: | --: | --- | --- | --- |
| `14` (`0x0E`) | `14` | RakNet PingProbe A | `sub_104EBE07C` | `u8` + `u32` |
| `15` (`0x0F`) | `15` | RakNet PingProbe B | `sub_104EBE1A8` | `u8` + `u32` |
| `16` (`0x10`) | `16` | `ID_CONNECTION_REQUEST_ACCEPTED` | `sub_104EDE2F0` | Connection accepted hook |
| `21` (`0x15`) | `21` | `ID_DISCONNECTION_NOTIFICATION` | `sub_104EC185C` | `u8` + opt `i32 reason` (`257..=321`) + opt bounded text |
| `22` (`0x16`) | `22` | `ID_CONNECTION_LOST` | `sub_104EDE2F0` | `u8` (+ opt `i32 reason`) |
| `27` (`0x1B`) | `27` | `ID_TIMESTAMP` | `sub_104EDC18C` | `u8` + `u64 remote_ms` + `u64 local_ms` + `u8 inner_id` (or `inner_id + u64` if `rep[16123]&2`) + payload |
| `129` (`0x81`) | — | `ID_TOP_REPLICATION` | `sub_104EBC9D8` | Top services + local peer scope |
| `131` (`0x83`) | `181` (`0xB5`) | `ID_DATA` | `sub_104ED5928` | `u8` + items (`1..=43`) terminated by `0x00` |
| `132` (`0x84`) | `176` (`0xB0`) | `ID_REQUEST_MARKER` | `sub_104EDE2F0` | `u8` + `u32 marker_id` |
| `133` (`0x85`) | `231` (`0xE7`) | `ID_PHYSICS` | `sub_104E54880` | `u8` + `MechanismItem` roots terminated by Null `Guid` |
| `134` (`0x86`) | `189` (`0xBD`) | `ID_TOUCHES` | `sub_104E55A7C` | `u8` + `(Guid a, Guid b, u8 state <= 4)` loop until `a == Null` |
| `135/136/139/140` | — | Chat (`ALL`/`TEAM`/`GAME`/`WHISPER`) | `sub_104D8FA78` | Sender/target + `u32_str msg` + up to 2 `bool`s |
| `141` (`0x8D`) | — | `ID_CLUSTER` | `sub_104E833B8` | `u8` + `Guid terrain` + (streaming: `u8 sub_id<6` [+`i32` if 5]) + `readCompressedBitStream` |
| `142` (`0x8E`) | — | `ID_PROTOCOL_MISMATCH` | `sub_104DABB58` | Reason `259` |
| `144` (`0x90`) | — | `ID_SUBMIT_TICKET` (C->S) | `ServerReplicator` | Client join ticket |
| `146` (`0x92`) | — | `ID_PLACEID_VERIFICATION` | `sub_104DABB58` | `u8` + `bool verified` (false → `263`) |
| `147` (`0x93`) | — | `ID_PROTOCOL_SYNC` | `sub_104DBC164` | `u8` + `u8 skipped` + `u16 count` + `(u16_str key, u16_str val)` |
| `151` (`0x97`) | — | `ID_SCHEMA_SYNC` | `sub_104EDC18C` | `u8` + `readCompressedBitStream` schema |
| `152` (`0x98`) | `250` (`0xFA`) | `ID_KICK` | `sub_104DABB58` | `u8` + `u32_str msg` + `u32_str extra_json` → reason `267` |
| `154` (`0x9A`) | `164` (`0xA4`) | `ID_MICROPROFILER_DUMP` | `sub_104DAFC54` | `u8` + `2×i32` + `readCompressedBitStream` |
| `155` (`0x9B`) | `207` (`0xCF`) | Challenge packet | `sub_104DAD44C` | `u8` + `u32 id1` + `u32 id2` + `u32_str payload` |
| `161` (`0xA1`) | `161` | `ID_ISR` | `sub_104532AD4` | `u8` + `u32 step` + `u32 group_count` + `i32 default_scope` + LOD groups |
| `162..=164` | `203..=205` | Channel control | `sub_104DAD8A4` | `u8` + framing bytes |
| `165` (`0xA5`) | `165` | `ID_LARGE_REPLICATOR` | `sub_10453D020` | `u8` + `u8 sub_type` (`7` = ack, else chunk) |
| `166` (`0xA6`) | `191` (`0xBF`) | `ID_INPUT` (`AuroraInput`) | `sub_104DE1FDC` | `u8` + `AuroraInput` frame data |

### `ID_DATA` (`131` / `0x83`) item opcodes (`0..=46`, `sub_104DFF6D8`)
| ID | Name | Dir | Wire Layout (after `u8`) |
| --: | --- | --- | --- |
| `0` | `End Item` | Both | `0B` |
| `1` | `Delete Items` | Both | `Guid target` |
| `2` | `New Items` | Both | `Guid inst` + `u16 class_id` + `PropLoop(group=2: {3,6,28,33,34,47,69}, comp=true)` + `PropLoop(group=1: others, comp=true)` + `ContextTrail` + `Guid parent` (+ opt `u8 intent_flags`) |
| `3` | `Change Property Items` | Both | `Guid inst` + `u16 prop_id` + VersionHeader (S->C: `1B bool reset`; C->S: `bool has_ver` [+`zigzag32`]) + (`Guid parent` or `PropertyValue(comp=true)` + `ContextTrail`) |
| `4` | `Marker Items` | Both | `u32 marker_id` |
| `5`/`6` | `PingItem` / `PingBackItem` | Both | `u8 flags<=0x1F` + `u64 ts` + `u32 send_stats` + (`6×u32` if `&1` else `3×f32` if `&2`) + `2×u32` + `u8 unreliable` + (`u32` if `&4`) + (`f32` if `&0x10`) + (`u8`+tracer if `&8`) |
| `7` | `Event Invocation Items` | Both | `Guid target` + `u16 event_id` + `schema.events[event_id]` args (`comp=true`) + `ContextTrail` |
| `8` | `Request Character Items` | C->S | `u32 spawn_flags` + `u32_str avatar_token` + `Guid player` |
| `9` | `PmcConfig` / `Rocky` | Both | S->C: `u8 sub==4`; C->S: `u8 sub==0` + `5×u32` |
| `10` | `CFrame Ack Items` | C->S | `Guid inst` + `u16 prop_id` + `bool has_ver` (+`zigzag32`) + `i32 ack_step` |
| `11` | `Join Data Items` | S->C | `u32 count`; if `>0`: `readCompressedBitStream` of `count * JoinObject(comp=false)` + `ContextTrail` |
| `12` | `Delete Pure Object Items` | C->S | `Guid target` + `varuint32 token` |
| `13` | `Stream Data Items` | S->C | `JoinDataItem` (`11`) body + `do { u8 hdr; code = hdr&0xF7: 0=>RegionId, 1=>+Y, 2=>+Z, 3=>+X, 4=>(INT32_MAX)^3 } while (hdr&8)` |
| `14` | `Region Removal Items` | C->S | `RegionId` + `u32 gc_token` + `u32 guid_count` + `u8 comp_flags` + `guid_count * (Guid [+varuint32_str(16)])` |
| `15` | `Instance Removal Items` | C->S | `Guid instance` |
| `16` | `Tag Items` | S->C | `i32 tag_id` (`12` TopReplicationCompleted, `13` JoinDataCompleted) |
| `17` | `Stats Items` | S->C | Versioned (`v3..v9+`) memory categories, jobs, scripts, floats |
| `18` | `Other Items 4` | C->S | `u8 n` (`0xFF` → `4×u8+4B`; else `4×n+4B + 3×u64`) |
| `19` | `Resolve Atomic Tree Items` | S->C | `Guid root` + `Guid parent` |
| `20` | `Streaming Info Items` | S->C | `RegionId` + `i32 radius` + `u32 pause_version` |
| `21` | `Change Attribute Items` | Both | `Guid inst` + `varuint32_str attr` (≤100) + `varuint32_str blob` (`[0x01]` = delete) |
| `22` | `Join Data Items V2` | S->C | `u8 subtype` + `readCompressedBitStream`: `1` SharedStrings; `2..=4` skips+JoinObjects; `5` NetAssets |
| `24` | `Stream Prefetch Info` | S->C | `RegionId` + `2×i32` |
| `25` | `Stream Prefetch Request` | Both | `3×f32 center` + `f64 radius` + `i32 prio_or_timeout` (24B) |
| `26` | `Stream Replication Focus` | Both | `u32 focus_id` + `RegionId` + `i32 max_r` + `f32 opt_r` + `2×bool` + `u32 step_id` |
| `27` | `Destroy Items` | S->C | `u32 count` + `count * Guid` |
| `28` | `Client Quota Stream Update` | C->S | `u8 flags` + `i32 mem_level` + `u16 max_regions` |
| `29`/`30` | `Persistent Player Add/Remove` | S->C | `Guid model` |
| `31` | `Client QoS Items` | S->C | `u8 type` + `u8 val` (+ `u32_str` if `type in {1,2}`) |
| `32` | `Change Inst Item` (`Guacamole`) | S->C | `u32 id` + `u32 len` + bytes |
| `33` | `Change ObjProp Item` | C->S | `u32 id` + `u32 len` + bytes |
| `35` | `ISRTimestamp Items` | Both | `i32 isr_step` |
| `36` | `Stream Focus Remove` | Both | `u32 focus_id` |
| `37` | `Stream Pin Data Items` | S->C | `StreamDataItem` + `Guid target` + `i32 pin_id` + `bool pinned` |
| `39` | `Stream Focus Frustum` | S->C | `u32 focus_id` + `15×f32` (64B) |
| `40` | `Stream Focus Frustum Remove` | Both | `u32 focus_id` |
| `41` | `Instance Intent Item` | S->C | `u32 count` + `count * (Guid, u8 intent_mask)` |
| `43` | `Region Terrain LOD Removal` | C->S | `RegionId` + `u8 lod_level` |

### `PropertyType` (`0..=71`) & `ID_ISR` (`161`) Wire Codecs
| ID | Type | `ID_DATA` / `Variant` | `ID_ISR` (`161`) |
| --: | --- | --- | --- |
| `0` | `Nil` | `0B` | Throws |
| `1,4,5,23,45` | Unused | Throws | Throws |
| `2` | `String` | `varuint32_str` | `varuint32_str` |
| `3` | `ProtectedString` v0 | `0B` | `0B` |
| `6` | `ProtectedString` Cached | 16B Blake2b-128 + `ContextTrail` | `0B` |
| `7` | `Enum` | `varuint32 token` (`Variant` + `u16 enum_id`) | `varuint32 token` |
| `8` | `ContentId` | Uncomp: `varuint32_str`; Comp: `u8 hdr` | `0B` |
| `9` | `Bool` | `1B` | `1B` |
| `10` | `Int` | `zigzag varint32` | `zigzag varint32` |
| `11`/`12` | `Float` / `Double` | `4B` / `8B` LE | `4B` / `8B` LE |
| `13`/`14` | `UDim` / `UDim2` | `8B` / `16B` | `8B` / `16B` |
| `15` | `Ray` | `6×f32` (24B) | `24B` |
| `16`/`17` | `Faces` / `Axes` | `i32` LE (`&0x3F` / `&0x07`) | Same |
| `18` | `BrickColor` | `u16` LE (2B) | `2B` |
| `19`/`20` | `Color3` / `Color3uint8` | `3×f32` (12B) / `3×u8` (3B) | Same |
| `21`/`22` | `Vector2` / `Vector3` | `8B` / `12B` | Same |
| `24`/`25` | `Vector2int16` / `Vector3int16` | `4B` / `6B` | Same |
| `26` | `CFrame` (Matrix) | `3×f32 + u8` (`1..=36`: 13B; `0`: `+9×f32` = 49B) | Same |
| `27` | `CFrame` (Quat) | `3×f32 + u8` (`1..=36`: 13B; `0`: `+u16+u32` = 19B) | Same |
| `28` | `Object` (`Ref`) | `Guid` | `Guid` |
| `29..=32` | `Tuple`/`Array`/`Table`/`Map` | `varuint32 count` + items | `0B` |
| `33` | `BinaryString` | `readContentId` | `0B` |
| `34` | `SystemAddress` | `varuint32` | `0B` |
| `35`/`36` | `NumberSequence` / Keypoint | `4+12*n`B / `12B` | Same |
| `37` | `NumberRange` | `2×f32` (8B) | `8B` |
| `38`/`39` | `ColorSequence` / Keypoint | `4+20*n`B / `20B` | Same |
| `40` | `Rect2D` | `4×f32` (16B) | `16B` |
| `41` | `PhysicalProperties` | `u8 flags`: `0`→1B; `<2`→21B; `>=2`→25B | Same |
| `42`/`43` | `Region3` / `Region3int16` | `24B` / `12B` | Same |
| `44` | `Int64` | `zigzag varint64` | Same |
| `46`/`47` | `SharedString` / `ProtectedString` Bytecode | 16B key + `ContextTrail` | `0B` |
| `48` | `DateTime` | `i64` unix ms (8B) | Same |
| `49` | `InstanceName` | `u8 hdr` (`&0x80` table idx else inline) | `0B` |
| `50`/`51` | `OptionalCFrame` (Matrix/Quat) | `u8 hdr`: `<0x80`→1B Null; `==0x80`→49B/19B; `>0x80`→13B | Same |
| `52` | `UniqueId` | `u64 + u32 + u32` (16B) | Same |
| `53` | `PathWaypoint` | `3×f32 + u8(<3) + u32_str` | `0B` |
| `54` | `Font` | `u16 weight + u8 style + u32_str family + u32_str cachedFaceId` | Same |
| `55` | `SecurityCapabilities` | `u64` LE (8B) | Same |
| `56` | `Attributes` / `Buffer` | `varuint32 comp_len + raw_len` + bytes | `0B` |
| `57` | `ReplicationPV` | `AdaptivePV` or `LegacyPV` | `AdaptivePV` / `LegacyPV` (`lod 0..=3`) |
| `58` | `FacsReplicationData` | `8 + len`B | Same |
| `59`/`60` | `NetAssetHandle` / `NetAssetRef` | `varuint16` / `u64+varuint32` | `0B` |
| `61` | `Content` | `varuint32 source_type` (`0..=3`) | Throws |
| `62` | `PredictionTimestamp` | `u64` us LE (8B) | Same |
| `63` | `SlimPayload` (`CSG`) | `1 + 8*count`B | Throws |
| `65` | `AnimTrackPlayState` | `bool + f32 + f64` (13B) | Same |
| `66` | `AnimTrackMetadata` | `bool + i16` (3B) | Same |
| `67` | `AnimTrackWeight` | `f32 + f32 + f64` (16B) | Same |
| `68` | `User` | `zigzag64 + varuint32 + 2×zigzag64` | Same |
| `69` | `WeakObject` | `Guid` | `Guid` |
| `70`/`71` | `TweenInfo` (v1 / v2) | 15B base (+ `style 11/12` extras in v2) | Same |

### `ID_ISR` (`161`) & Bit-exact `AdaptivePV` (`PropertyType 57`)
- Packet header (13B): `u8(0xA1)` + `u32 packet_step` + `u32 group_count` + `i32 default_scope`.
- Group header (4B): `u16 object_count` + `u8 lod (0..=3)` + `u8 time_delta`.
- Record: `Guid` + `u16 class_index` + `PropertyDirtySet` (`u16 bit_count<=256` + `ceil(n/64)*u64`) + `u16 payload_byte_len` + dirty properties.
- `AdaptivePV`: `u8 hdr` (`bit 7 == 0`): `pos_zero = hdr&1`, `pos_hi2 = (hdr>>1)&3`, `rot_mode = (hdr>>3)&3`, `linvel_zero = (hdr&0x20)!=0`, `angvel_zero = (hdr&0x40)!=0`. Non-zero vector `bucket = (hi2<<4) | (b0&0x0F)`, bit width `W` (`0..=5→12`, `6..=13→20`, `14..=21→28`, `22..=29→36`, `30..=37→44`, `38..=63→52`), byte len `(4+3*W)/8` (`5,8,11,14,17,20`B), scaled by `2^(bucket+1-W)`. Rotation (`0..=3`): `0B` identity, `4B` `(11,21)`, `5B` `(14,26)`, `6B` `(16,32)` spherical tables + Rodrigues `exp([v]_x)`.

### `AttributesSerialize` (`1..=42`, `sub_1049C8E30`)
`1/22` Nil/Empty (`[0x01]` delete) · `2` String (`u32_str`) · `3` Bool (`1B`) · `4` Int (`i32`) · `5` Float (`f32`) · `6` Double (`f64`) · `7` ValueArray (depth ≤ 16, ≤ 4096) · `8` ValueMap · `9` UDim (8B) · `10` UDim2 (16B) · `11` Ray (24B) · `12/13` Faces/Axes (`u32`) · `14` BrickColor (`u32`) · `15/16/17` Color3/Vector2/Vector3 · `18/19` Vector2int16/Vector3int16 · `20` CFrame (13B/49B) · `21` EnumItem (`u32_str` + `u32`) · `23/24` NumberSequence/Keypoint (`env, time, val`) · `25/26` ColorSequence/Keypoint (`env, time, rgb`) · `27/28` NumberRange/Rect · `29` PhysicalProperties (0B/20B/24B) · `30` Color3uint8 (3B) · `31/32` Region3/Region3int16 · `33` Font · `34` SecurityCapabilities (`u64`) · `35` UDim3 (24B) · `36/42` TweenInfo v1 (21B)/v2 · `37` InstanceRef (`Guid`) · `38` Int64 · `39` Content URI (`u32_str`) · `40` Buffer (`u32_str`).

---

## 30. Instance cleanup
_Source: `docs/instance-cleanup.md`_

`Instance:ClearAllChildren()` and `Debris:AddItem()` (max 1,000 items) share `Instance:Destroy()`: queues `Destroying` and hierarchy removals, disconnects connections, releases child/signal/remote waits, detaches & marks destroyed (max 100,000 nodes/subtree), emits destroy mutations with Actor revisions.

## 31. Intended Humanoid movement
_Source: `docs/move-observations.md`_

`Humanoid:Move` and `Player:Move` update `MoveDirection` immediately (world-space unit vector or zero). `GetMoveVelocity` = partial input × `WalkSpeed`. Camera-relative uses captured camera frame; prediction feedback carries sequence so stale feedback cannot overwrite newer input.

## 32. Joint poses
_Source: `docs/joint-poses.md`_

`C0` and `C1` move connected branch keeping assembly root fixed (`Weld`, `Snap`, `ManualWeld`, `Motor`, `Motor6D`, `WeldConstraint`). `Motor6D.Transform` applies in batch between `PreSimulation` and `PostSimulation`/`Heartbeat`. `Position`/`Orientation`/`Rotation` move only the selected part and rebase incident joint offsets; `CFrame` moves the assembly. Batch limit: 4,096 joints and 4,096 parts; errors in `joint_pose_errors`.

## 33. Linked part colors
_Source: `docs/part-colors.md`_

Reading `BasePart.BrickColor` derives nearest palette entry from `Color`; writing `BrickColor` writes palette RGB to `Color`. Notifications fire when closest palette entry changes.

## 34. Local physics observations in Actor scripts
_Source: `docs/engine-pose-observations.md`_

Character-pose and owned-body feedback adapters forward validated `CFrame`, `Position`, `Orientation`, `Rotation`, `AssemblyLinearVelocity`, `AssemblyAngularVelocity` to existing Actor VMs without firing `BasePart` `Changed`/`GetPropertyChangedSignal` (matching Roblox). Max 32 parts/batch.

## 35. Local WalkSpeed changes
_Source: `docs/walk-speed.md`_

Writing local character `Humanoid.WalkSpeed` (`0..10000`) queues a movement setting. Persists across empty ticks until replaced by received `WalkSpeed`, character/Humanoid replacement, or ownership loss.

## 36. Local Workspace gravity
_Source: `docs/local-gravity.md`_

Writing `Workspace.Gravity` (`0..1000000`) queues into the same ordered movement queue for detached local character falling and `JumpHeight` jumps. Survives respawn and ownership loss until server `Gravity` receipt replaces it.

## 37. Model pivots and bounds
_Source: `docs/model-pivots.md`_

Implements `GetPivot`, `GetBoundingBox`, `GetExtentsSize`, `GetPrimaryPartCFrame`, `PivotTo` (honoring `PivotOffset`, automatic vs explicit `WorldPivot`, nested models, parts under parts, cameras). Suppresses `Position`/`Orientation`/`Rotation` notifications during `PivotTo` while keeping `CFrame`. Traversal limit 100,000 nodes; LRU cache 64 models / 4 MiB; root batch 8 MiB / 16,384 rows.

## 38. Model scaling
_Source: `docs/model-scaling.md`_

`Model:ScaleTo(factor)` / `GetScale()` scales positions/sizes, pivots, attachments/bones, joints/Motor6Ds, meshes, sounds, particles/beams/trails, Humanoid dims/speeds, BodyMovers/constraints, storing exact original baselines (restorable via `ScaleTo(1)`). Max 8 MiB baseline cache. Rejects `Animator` descendants, `Terrain`, unsupported meshes/constraints. Replay-tested against 453 Studio `0.745` probe observations.

## 39. MoveTo completion events
_Source: `docs/move-to-completion.md`_

Reports arrival as `MoveToFinished(true)` and 8s timeout as `MoveToFinished(false)` (max 256 undelivered results, `physics_move_to_events_pending`). `MoveTo(location, part)` tracks both received and locally edited target BaseParts in Workspace. Assigning `WalkToPoint`/`WalkToPart` or `PivotTo`/`Root.CFrame` cancels active `MoveTo`.

## 40. Part and assembly mass reads
_Source: `docs/part-mass.md`_

`Mass`, `GetMass()`, `AssemblyMass`, `AssemblyCenterOfMass`, `CurrentPhysicalProperties`, `CustomPhysicalProperties`, plus `MaterialService` (`GetMaterialVariant`, `GetBaseMaterialOverride`, `SetBaseMaterialOverride`) and 43 built-in material defaults. Precedence: per-part custom → named variant → base material override → built-in defaults. Tracks rigid topology changes (max 8,192 stamps / 512 KiB) and fires `Mass` signals on change.

## 41. Part collision queries
_Source: `docs/spatial-queries.md`_

Implements `WorldRoot:Shapecast` and `WorldRoot:GetPartsInPart` on `Workspace` and `WorldModel` over primitives, decoded `triangle_mesh` `CollisionGeometry` (max 65,536 verts / 131,072 tris), and voxel/triangle `Terrain` (`IgnoreWater`). Shapecast max 1,024 studs travel, 512 studs expanded size; 100,000 catalog nodes.

## 42. Partial movement input
_Source: `docs/analog-movement.md`_

Preserves `Move` input magnitude `< 1` (capped at `1`), scaled by `WalkSpeed`, using captured camera horizontal heading (with vertical-look right-axis fallback).

## 43. Physics checks against shared world data
_Source: `docs/shared-physics-authority.md`_

Owned-body feedback reads ownership, anchoring, assembly roots, `Player.Character`, and joints through the common world property reader across local overrides, compact shared records, and snapshots.

## 44. Player and character lifecycle
_Source: `docs/player-lifecycle.md`_

Derives `Players.PlayerAdded`, `Players.PlayerRemoving`, `Player.CharacterAdded`, `Player.CharacterRemoving` from committed world updates. Implements `WaitForChild` (max 2,048 waiters/VM; 5s `Infinite yield possible` warning; clean cancellation). Replay-tested on 9,658 Jailbreak receipts (20 PlayerAdded, 4 PlayerRemoving, 30 CharacterAdded, 14 CharacterRemoving, 0 errors).

## 45. Point velocity queries
_Source: `docs/point-velocity.md`_

`BasePart:GetVelocityAtPosition(position)` computes `linear + angular × (point - centerOfMass)` using current assembly observations or local rigid graph calculations. Physics feedback updates `AssemblyLinearVelocity` silently (no property signals).

## 46. Property notifications
_Source: `docs/property-notifications.md`_

Scalar received updates preserve intra-transaction transition order without full old-node snapshots. `ValueBase.Changed` passes the new typed `Value`; `Color3uint8` / `CollisionGroupReplicate` notify public `Color` / `CollisionGroup`; received `CFrame` notifies derived `Position`/`Orientation`/`Rotation`.

## 47. Received movement
_Source: `docs/received-movement.md`_

Routes app 4 / channel 5 / packet `161` (`ID_ISR`) through world owner to Luau worker. Supports `AdaptivePV` and `LegacyPV` (`LOD 0..3`, `DebugAdaptivePVCompressor=false`). Projects `ReplicationPV` silently (no BasePart property signals) with per-field motion revisions. Jailbreak replay: 1,544 ISR packets decoded, 6,561 records applied, 0 decode failures.

## 48. Received part movement
_Source: `docs/owned-part-physics.md`_

With `--physics`, authored `CFrame`/`PivotTo`/`BulkMoveTo` writes on locally owned, unanchored, isolated received `BasePart`s queue outbound `ID_ISR` (app 4, ch 5, legacy PV, max 64 parts, ≤8 records/pkt) and run 240 Hz box dynamics (gravity + capped `BodyVelocity`, static box collision, `TouchTransmitter` begin/end over app 4 reliable ch 7). Metrics in `owned_part_physics`.

## 49. Rove executor
_Source: `docs/executor.md`_

Summary of live-session milestones (Nov 21–28, 2026):
- `./bin/rove-exec 1818 my_script.luau 20` (`ROVE_TOLERATE_UNKNOWN_SETS=1`, `--physics` default, `--lightweight` ~20–45 MB RSS).
- **Nov 21–22 live joins:** Classic Crossroads (`5,575` nodes, `40.6 MB`), Adopt Me! (`43,399` nodes, `40.6–48 MB`, 3-min soak flat RSS `55–57 MB`), Phantom Forces (`89,330–92,613` nodes, `35.2–48 MB`, 0 rejected), BedWars (`3,389` nodes, ~2,500 scripts, 16 MiB catalog), Grow a Garden (`109,886` nodes, `38 MB`, node cap `400k`), Blox Fruits (`94,526` nodes, `44 MB`), Steal An Egg (`61,740` nodes, `46 MB`), MM2 (`34,228` nodes, `52 MB`), Dandy's World (`30,271` nodes, `47 MB`), DOORS (`24,767` nodes, `51 MB`).
- **Nov 22–25 physics:** Fixed `NetworkOwnerV3` against `Terrain` owner, ISR fallback to class property list, streaming handshake; Crossroads walk 40 studs + double jump 6.4 studs server-acked (`~10k` steps).
- **Nov 26–28 sweeps (Waves 1–10):** `VirtualUser`+`PlayerMouse`, `BindToRenderStep`, `InputAction`/`InputContext`, 550 enums, 64 ms scheduler slice, Terrain ground collider, 40-byte `PackedProperties`, `Arc<str>` interning, lazy enums, non-materializing `ProjectedNode`, far-part eviction, `local_physics.rs` (`BodyMover`s + constraints + `StepPhysics`), Parallel Luau / Actors / CommChannels, `saveinstance`/`GetObjects`, zero-idle-RAM `Terrain` voxels + 3D DDA, `Camera:GetPartsObscuringTarget`, `Tool`/`Accessory`/`BreakJoints`, UI layout constraints (`UIPageLayout`, `UITableLayout`, `UIScale`, etc.). `1,952` tests green, 0 warnings.

## 50. Runtime waits and cancellation
_Source: `docs/runtime-waits.md`_

`task.cancel()` calls `coroutine.close` in the official Luau VM so dead threads release stack objects for GC. Respected by `WaitForChild`, `InstanceHandle:Wait`, signal `:Wait()`, `BindableFunction:Invoke` (which also parks until `OnInvoke` is set; max 512/VM), `RemoteFunction:InvokeServer`, and `require`.

## 51. Rust host migration
_Source: `docs/rust-host.md`_

Default `rust-host` feature replaces the C++ engine entirely; only the official Luau VM/compiler remain in C++ via `rust-runtime-sys`.
- Source map under `rust-client/src/rust_host/`:
  - Core/Scheduler: `session.rs`, `frame_phases.rs`, `scheduler.rs`
  - World/Services: `world.rs`, `world_nodes.rs`, `world_node_entry.rs`, `services.rs`, `interactions.rs`, `render_steps.rs`
  - Values: `cframe.rs`, `numeric.rs`, `value_types.rs`, `sequences.rs`, `misc_values.rs`, `temporal.rs`, `shared_tables.rs`
  - Scripts/Events/Actors: `signals.rs`, `remotes.rs`, `lifecycle.rs`, `script_bytes.rs`, `decompile_binding.rs`, `actors.rs`
  - Spatial/Physics/Input: `movement.rs`, `local_physics.rs`, `part_velocity.rs`, `geometry.rs`, `geometry_part_queries.rs`, `pathfinding.rs`, `input.rs`, `playback.rs`
  - Camera/GUI/Drawing: `camera.rs`, `gui.rs`, `drawing.rs`
  - Executor/VM: `closures.rs`, `instance_helpers.rs`, `raw_vm_debug.rs`, `vm_closures.rs`, `instance_cache.rs`
  - Text: `engine_services/local_text.rs`, `text_shaping.rs` (HarfRust, 2 MiB font cache)
  - I/O/Crypto: `source_helpers.rs`, `source_crypto.rs`, `host_io_bindings.rs`
- Runtime flags: `ROVE_SCRIPT_CPU_MS` (1..300000), `ROVE_SCRIPT_NONYIELDING_MS` (1..30000), `ROVE_TOLERATE_UNKNOWN_SETS=1`, `ROBLOX_CONTENT_DIR`.

## 52. Script velocity and Physics state
_Source: `docs/character-dynamics.md`_

Writing local character root's `AssemblyLinearVelocity` emits an ordered movement intent; `Humanoid:ChangeState(Enum.HumanoidStateType.Physics)` disables the horizontal walk controller while keeping gravity/collisions until `Running`/`Freefall`.

## 53. Streaming VM startup snapshot
_Source: `docs/startup-memory.md`_

Full optimization chronicle from `314.2 MiB` down to `33–52 MiB`:
1. Streamed `WorldView` snapshot + `_rust_view_nodes` (eliminated 20k node cap and 8 MiB startup JSON cap).
2. Shrunk `Arc<NodeRecord>` from 144→112 B (128 B mimalloc class); `NodeEntry` 32→24 B (40 B class); `NodeData` 160→128 B via `SmallMap` and `PropertyMap` (shared constructor defaults).
3. Lazy `Slot` overlays (208 B/written part instead of 376 B wrapper), non-materializing `with_node` + zero-JSON `TypedBytes` direct Luau decoding (`ReadOnlyNode`/`ProjectedNode`).
4. `ChildIndex` after 4 scans + `indexed_descendants` + class ID caches (`LogService`, `Script`, `Actor`, `ForceField`) — eliminating quadratic scans across `Destroy`, `FindFirstChild`, `GetDescendants`, `print`, and `reconcile`.
5. **100,000-part benchmark (macOS arm64 release):** `WorldStore` = `47.8 MiB` (`333 B/node`); trivial script peak = `52.2 MiB` (`62.3 MiB` RSS, `0.66 s`); 100k `Position.X` folder walk = `55.6 MiB` (`0.123 s` Luau); heavy `GetDescendants` + 100k reads = `91.3 MiB` (`1.02 s`).
6. Open items: integer `u32` handle cache keys (~60–80 B/wrapper savings), non-throwing member miss path (~50 µs → ~1.4 µs), and coalescing duplicate per-step `CFrame` mutation rows.

## 54. sUNC update
_Source: `docs/sunc-update.md`_

Rust runtime snapshot notes: `GetFullName()` omits `game` on descendant paths and preserves detached ancestors; `FloatCurveKey` / `RotationCurveKey` available including in Actors; Windows CI (`rust-desktop.yml`) builds and tests core, official Luau VM, terminal, and packaged examples.

## 55. Windows
_Source: `docs/windows.md`_

Requires 64-bit Windows 10/11, Rust MSVC toolchain, CMake, VS Build Tools (C++ + Windows SDK). Built via `.\build-windows.ps1` → `dist/rove-windows-x64` (no Python or OpenSSL needed). Uses HarfRust with `%LOCALAPPDATA%\Roblox\Versions` (or `--content-root` / `ROBLOX_CONTENT_DIR`). Credentials directory must lock down Windows ACLs (`SY`, `BA`, user SID only); local console uses random token + loopback TCP port.
