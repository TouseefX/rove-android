# Rove documentation (full text)

> Rove is a Roblox client with no Roblox in it. It signs in with an account, asks Roblox for a server, connects over the same QUIC transport the real client uses, decodes everything the server replicates and runs Luau (game scripts and yours) against that world in the official Luau VM. It's written in Rust and MIT licensed, and a client takes tens of megabytes, so many can run at once.

Rove has no renderer and doesn't play games for you: it's a headless client for scripting, automation and research. You can run it in the browser (https://play.rove.wtf), as a desktop app, as a terminal UI or from the `rove` command line. Scripts get a UNC-compatible executor API (225 functions and aliases), which scores 96.5% on sUNC (83 of 86 tests).

Source: https://docs.rove.wtf · generated 2026-12-01 · index: https://docs.rove.wtf/llms.txt

---

# Rove documentation

> How Rove joins Roblox servers without the Roblox app, replicates the world, and runs Luau against it.
> Rove documentation: https://docs.rove.wtf/

Rove is a Roblox client with no Roblox in it. It signs in with your account, asks Roblox for a server, connects over the same QUIC transport the real client uses, decodes everything the server replicates, and runs Luau (game scripts and yours) against that world in the official Luau VM. There's no window and no renderer, which is why a client fits in tens of megabytes and you can run many at once.

On the web page, this is a live terminal: the examples below run in a real Rove client (a sandbox with the official Luau VM and Rove's engine around a small local world; no account, no Roblox connection).

### Say hello

```lua
-- This runs in a real Rove client, in a small local world.
print("hello from", identifyexecutor())

local player = game:GetService("Players").LocalPlayer
local count = #game:GetDescendants()
print(player.Name, "is in a world of", count, "instances")

local part = Instance.new("Part")
part.Name = "MadeOnThisPage"
part.Size = Vector3.new(4, 1, 2)
part.Parent = workspace

local area = part.Size.X * part.Size.Z
print(part:GetFullName(), "covers", area, "square studs")
part:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
hello from	rove	1.00
FixturePlayer	is in a world of	77	instances
Workspace.MadeOnThisPage	covers	8	square studs
```

### Hook a function

```lua
-- hookfunction swaps a function in place: every existing
-- reference sees the hook, and you get the original back.
local function price()
  return 100
end

local original
original = hookfunction(price, function()
  return original() / 2
end)

print("price() is now", price())
print("the original still says", original())

restorefunction(price)
print("restored:", price())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
price() is now	50
the original still says	100
restored:	100
```

### Fire a signal

```lua
-- Signals are real objects: list their connections,
-- then fire them as if the engine had.
local part = Instance.new("Part")

part.Touched:Connect(function(hit)
  print("touched by", hit.Name)
end)

for _, connection in getconnections(part.Touched) do
  print("found a connection, enabled:", connection.Enabled)
end

firesignal(part.Touched, workspace.MemoryProbe)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
found a connection, enabled:	true
touched by	MemoryProbe
```

### Drop a part

```lua
-- Rove simulates the parts this client owns.
-- Step the solver by hand and watch gravity (196.2) work.
local part = Instance.new("Part")
part.Position = Vector3.new(0, 500, 0)
part.Parent = workspace

for frame = 1, 60 do
  stepphysics(1 / 60)
  if frame % 15 == 0 then
    local speed = -part.AssemblyLinearVelocity.Y
    print(string.format("%.2f s   y = %6.2f   falling at %6.2f",
      frame / 60, part.Position.Y, speed))
  end
end
part:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
0.25 s   y = 493.46   falling at  49.05
0.50 s   y = 474.66   falling at  98.10
0.75 s   y = 443.59   falling at 147.15
1.00 s   y = 400.27   falling at 196.20
```

### Read a function

```lua
-- The VM is the official Luau one, so introspection
-- sees real bytecode: constants, upvalues, prototypes.
local calls = 0

local function greet(name)
  calls += 1
  return "hello, " .. name .. "!"
end

greet("docs")
for index, constant in getconstants(greet) do
  print("constant", index, constant)
end
for index, value in getupvalues(greet) do
  print("upvalue", index, value)
end
print("parameters:", getinfo(greet).numparams)
print("a Luau closure:", islclosure(greet))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
constant	1	1
constant	2	hello,
constant	3	!
upvalue	1	1
parameters:	1
a Luau closure:	true
```

### Fetch a page

```lua
-- HTTP goes out from the client, like any executor.
-- Here Rove asks rove.wtf for its own sUNC score.
local HttpService = game:GetService("HttpService")

local response = request({
  Url = "https://rove.wtf/api/sunc",
  Method = "GET",
})
local score = HttpService:JSONDecode(response.Body)

print("status", response.StatusCode)
print(score.executor, "passes", score.passed, "of", score.total)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
status	200
rove 1.00	passes	83	of	86
```

These docs explain how that works, from the join handshake down to individual bytes, and how to use it: the desktop app, the web app at [play.rove.wtf](https://play.rove.wtf/), the command line and the executor API. Most examples in them are live. Edit the code, press run, and it executes in a Rove client like the one above.

## One edit, twenty-four bytes

A Roblox server never sends a map. It sends a stream of small edits, and this is one of them: a part being moved. Rove reads it the way the real client does, a field at a time.

One replication item as the server sends it: a part's CFrame being set. 24 bytes:

| Bytes (hex) | Meaning |
|---|---|
| `83` | ID_DATA |
| `03` | change property |
| `01` | scope 1 |
| `2A 00 00 00` | index 42 |
| `1A 01` | property 282 |
| `00` | no reset |
| `00 00 00 00` | x = 0 |
| `00 00 28 41` | y = 10.5 |
| `00 00 80 C0` | z = −4 |
| `02` | upright |
| `00` | end |

Decoded: `Part.CFrame = CFrame.new(0, 10.5, -4)`.

[Replication](https://docs.rove.wtf/replication) explains every field, and lets you play the server and watch the bytes change as you drag a part around.

## The pieces

Rove is a handful of Rust crates around the C++ Luau VM. Data comes in at the top, and each layer hands the next one something simpler. Pick one to see what it does.

Data flows top to bottom: Roblox game server → client-core (QUIC datagrams) → live session (decoded items) → rust_host + Luau VM (world updates) → session worker and apps (one process per client).

- **client-core** (the network, 41k lines of Rust). Speaks Roblox's protocol: QUIC and WebTransport to the game server, the BitStream primitives, and the decoders and encoders for every replication item, property type and attribute. Its packed property store is what keeps replicated instances small. Files: transport.rs · replication.rs · replication_out.rs · instance_state.rs · packed_properties.rs · wire.rs. More: https://docs.rove.wtf/replication
- **rust-client · live** (joining and the session, 44k lines of Rust). Signs in, asks gamejoin for a server, runs the login handshake and owns the live session: streaming focus, ownership, local physics for the character, and handing each world update to the engine. Files: allocation.rs · join_coordinator.rs · live_session.rs · live_physics.rs · live_runtime.rs · script_catalog.rs. More: https://docs.rove.wtf/join
- **rust-client · rust_host** (the engine for scripts, 149k lines of Rust). Everything a script can touch: instances, properties, events, the task scheduler, services, physics, spatial queries, pathfinding, GUI layout, Actors and the executor functions. It reads the world store without expanding it. Files: world.rs · services.rs · scheduler.rs · local_physics.rs · geometry.rs · gui.rs · source_helpers.rs. More: https://docs.rove.wtf/engine
- **rust-runtime-sys** (the Luau VM, C++ and Rust). The official Luau compiler and VM, unmodified, behind a checked Rust boundary. Closure hooking and VM inspection (hookfunction, getgc, getconstants …) live here, next to the VM's internals. Files: vm_closures.cpp · vm_inspection.cpp · vendor/luau. More: https://docs.rove.wtf/executor
- **terminal** (the session worker, 7k lines of Rust). rove-terminal is a full-screen terminal client; built with embedded-worker, the same binary is rove-session-worker, one process per client. The apps talk to it with newline-delimited JSON: execute, status and leave in; telemetry, notices and results out. Files: main.rs · backend.rs · app.rs. More: https://docs.rove.wtf/apps#terminal-ui
- **desktop · web** (the apps, React and Tauri). The desktop app manages accounts in an encrypted vault and launches workers. The same interface runs at play.rove.wtf against rove-web, which gives each visitor a private session on Rove's server. Files: desktop/src · desktop/src-tauri · desktop/web-server. More: https://docs.rove.wtf/apps

## Where to start

- **Run it** ([Getting started](https://docs.rove.wtf/start)): From an account cookie to a script running in a live server, in the browser, the desktop app or the terminal.
- **Follow a join** ([Joining a server](https://docs.rove.wtf/join)): Every request and packet between pressing launch and the first frame of Luau, as a sequence you can step through.
- **Be the server** ([Replication](https://docs.rove.wtf/replication)): Drag a part and watch the property change get encoded, sent and applied. Then every packet and type Rove decodes.
- **Read the bytes** ([Wire format](https://docs.rove.wtf/wire)): Varints, zig-zag, CFrames and the rest, with decoders you can type into and flip bits in.
- **Script it** ([Executor API](https://docs.rove.wtf/executor)): Every function Rove adds to Luau, with signatures, limits and examples that run.
- **Fix it** ([Troubleshooting](https://docs.rove.wtf/errors)): Paste the message you're seeing and find out what actually went wrong.

## What Rove is not

It isn't a renderer or a way to play games yourself, and it doesn't hide from server-side checks. A game whose anti-cheat rejects non-standard clients can still refuse a join, and places with custom loading or terrain-streaming gates can hold back the character until their own handshake finishes. The [engine notes](https://docs.rove.wtf/notes) say where behaviour is measured against Roblox and where it's still open.


---

# Getting started

> Add an account, join a game and run your first script, in the browser, the desktop app or the terminal.
> Rove documentation: https://docs.rove.wtf/start

There are three ways to run Rove. They all drive the same client; pick the one that fits.

| | Where it runs | Good for |
|---|---|---|
| [Web app](https://play.rove.wtf/) | Rove's server, from your browser | Trying Rove, a few clients, nothing to install |
| Desktop app | Your Mac | Many clients, your own machine, the encrypted account vault |
| `rove` CLI | Your terminal | Scripting, CI, reproducible captures |

## 1. Get your account cookie

Rove signs in the way the Roblox website does, with the `.ROBLOSECURITY` cookie. In a browser where you're signed in to roblox.com, open the developer tools, find the cookie under the site's storage and copy its value. It starts with `_|WARNING:-DO-NOT-SHARE-THIS`. The warning is real: anyone with that value is signed in as you.

Rove only ever sends it to roblox.com. In the desktop app it's stored encrypted (AES-256-GCM, with the key in your Keychain); on the web it stays in your browser and in the server's memory until ten minutes after you close the tab.

## 2. Add the account

Open **Accounts**, paste the cookie and press add. Rove asks Roblox who the cookie belongs to, so a typo or an expired sign-in shows up straight away instead of at launch. You can paste many cookies at once, one per line.

## 3. Pick a game and launch

On **Play**, search for a game or paste anything that identifies one:

- a place ID or game link,
- a private server share link,
- a server (job) ID, to join that exact server,
- `@username`, to follow someone into their server when their privacy settings allow it.

Choose accounts and a server mode (**any**, **same** for everyone together, **spread** for one each) and launch. A client is ready when its status says it's in game and Luau is ready.

If you just want to see Rove run without an account, launch a **sandbox**: a local world with the real Luau VM and no Roblox connection.

## 4. Run a script

On **Execute**, write Luau, tick the clients to run it in and press ⌘↵.

```lua
local player = game:GetService("Players").LocalPlayer
print("hello from", player.Name, "in place", game.PlaceId)

local parts = 0
for _, item in workspace:GetDescendants() do
  if item:IsA("BasePart") then
    parts += 1
  end
end
print(parts, "parts in the workspace")
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
hello from	FixturePlayer	in place	0
66	parts in the workspace
```

That block is live: press run and it executes in a sandbox client on Rove's server, where the player is a stand-in and the place ID is 0. In a real server the same script prints your account and the game's numbers.

Output appears under the editor, per client. A script sent before a client is ready waits (up to eight per client) and runs as soon as Luau is. Scripts marked ⚡ run automatically in every client that joins.

## From the terminal

The CLI does the same thing without a UI. Put the cookie in an owner-only file, then:

```sh
rove auth --credential-file cookie.txt
rove join --place-id 1818 --credential-file cookie.txt \
  --session-seconds 60 --script hello.luau --lightweight
```

Every command prints one JSON object and exits non-zero on failure, so it composes with `jq` and scripts. See [Apps & CLI](https://docs.rove.wtf/apps) for every command and flag.

## Lightweight and physics

Two launch options change how a client behaves:

- **Lightweight** keeps untouched parts of the world in compact form and evicts distant pristine parts, so a 90,000-instance game sits in about 35–50 MB.
- **Physics** simulates the character and other parts this client owns, so it can walk, jump and be moved by scripts, and the server accepts the result. Without it the character stays where the server put it.


---

# Apps & CLI

> The desktop app, the web app, the terminal UI and the rove command line, with every command and flag.
> Rove documentation: https://docs.rove.wtf/apps

Every way of running Rove ends in the same place: one `rove-session-worker` process per client, each with its own Luau VM. The apps differ in where that process runs and how you talk to it.

## Desktop app

Seven pages, each a keystroke away: **Home** ⌘1, **Accounts** ⌘2, **Play** ⌘3, **Servers** ⌘4, **Execute** ⌘5, **Monitor** ⌘6, **Settings** ⌘7. ⌘K opens the command menu from anywhere.

### Accounts

The vault is one file, `vault.bin`, encrypted as a whole with AES-256-GCM. The 256-bit key is random and lives in the macOS Keychain, so a copied vault is unreadable on another machine. The interface never receives cookies, only a view of each account (name, alias, group, colour, status, Robux).

When a client launches, its cookie is handed over through a single-use file only your user can read. The file is deleted as soon as the client has signed in, has exited, or after 45 seconds, whichever comes first, and leftovers are cleared when the app starts.

### Launching

| Option | Range | What it does |
|---|---|---|
| Server | any · same · spread · by ID | **Same** finds one server with room for everyone, or follows the first account in. **Spread** sends each account to a different, emptiest-first server. |
| Auto-rejoin | on/off | Rejoins after a disconnect, backing off 5, 10 then 20 s; stops after three disconnects in ten minutes. |
| Physics | on/off | Simulate the character and owned parts. |
| Lightweight | on/off | Compact world storage and far-part eviction. |
| Luau memory | 8–512 MB | The script allocator's cap per client. |
| Stay until I leave | on/off | No session timer (capped at 30 days). Off: a session of 1–60 minutes. |
| Stagger | 0–30 s | Pause between accounts in a batch. |

### Execute

A script list with auto-execute toggles, a Monaco editor with tabs, a client picker and an output panel you can filter by client and by level. ⌘↵ runs, ⌘S saves, ⌘N opens a new script. Scripts are limited to 1 MiB.

### First launch

A setup wizard walks you through it: what each page is for, a couple of preferences, then a guided first account, first launch and first script. You do every step yourself; mistakes show what went wrong and how to fix it. Replay it from the top bar or **Settings → About**.

## Web app

[play.rove.wtf](https://play.rove.wtf/) is the same interface running against Rove's server instead of your Mac.

- **Your own session.** Each visitor gets private accounts, clients, scripts and settings.
- **Cookies.** They're kept in your browser and, on the server, only in memory. Ten minutes after your tab closes, the server stops your clients and erases the session. Coming back re-sends the saved cookies automatically.
- **Profile.** Settings, scripts, saved games and account labels are kept server-side under a hash of a random key stored in a cookie on rove.wtf. Cookies are never part of it.
- **Limits.** 3 clients per visitor and 20 per server; 20 accounts and 200 scripts per session.
- **Missing pieces.** Opening the data folder and reading files from disk don't exist on the web; opening a script uses your browser's file picker.

## Terminal UI

`rove-terminal` is a full-screen terminal interface for one client. Built with the `embedded-worker` feature, the same binary is the worker the apps launch.

| Key | | Key | |
|---|---|---|---|
| F1 | help | Ctrl+K | actions |
| F2 | find a game | Ctrl+T | theme |
| F3 | physics on/off | Ctrl+E | filter |
| F4 | lightweight on/off | Ctrl+L | clear |
| F8 | graph window | Ctrl+D | leave |
| Alt+1/2/3 | overview · console · network | Ctrl+Q | quit |

Commands start with a colon: `:join`, `:search`, `:run PATH`, `:status`, `:save` (CSV), `:sandbox`, `:view`, `:theme`, `:filter`, `:clear`, `:leave`, `:quit`, `:help`.

## The `rove` command

Every command prints a single JSON object and exits with code 1 when `ok` is false.

| Command | What it does |
|---|---|
| `auth` | Checks a cookie: `{"account_authenticated":true,"identity":"verified"}` |
| `join` | Joins a live server (see below) |
| `run` | Runs a script against a world snapshot, optionally with deltas |
| `replay` | Replays a packet capture into a world, then runs one script |
| `replay-stream` | Feeds a capture packet by packet into a running VM |
| `repl` | Interactive Luau against a snapshot (`:paste`/`:end`, `:status ID`, `:quit`) |
| `console` · `serve` | A long-running VM behind a socket, or a local web UI on port 5467 |
| `submit` · `status` · `leave` | Talk to a running `console` or `serve` |
| `snapshot` | Prints the merged world snapshot |

### `rove join`

```sh
rove join --place-id ID [--job-id UUID] --credential-file FILE \
  --session-seconds 1..3600 [--physics | --no-physics] [--lightweight] \
  [--script FILE] [--lua-memory-mib 8..1536]
```

Build one here; the ranges are the ones the command checks.

(Interactive on the web page: a builder for `rove join` commands that applies the same ranges the command checks.)

- **Target.** Exactly one of `--place-id`, `--private-link-file FILE` or `--owned-private-server-file FILE`. Private links are read from a file so they never appear in your shell history or process list.
- **Transport probe.** `--transport-seconds 1..30` only opens the connection and reports whether the server accepted it.
- **Allocation only.** With neither `--session-seconds` nor `--transport-seconds`, `join` just asks Roblox for a server and stops.
- **Lightweight.** `--lightweight` also caps the cold property cache at 1 MiB.

`bin/rove-exec PLACE SCRIPT [SECONDS]` is a small wrapper that runs `rove join` with lightweight mode and physics on, for quick runs.


---

# Joining a server

> Every step of a Rove join, from the first HTTP request to the first frame of Luau, with the status codes and packets involved.
> Rove documentation: https://docs.rove.wtf/join

A join is two conversations. The first is HTTP with Roblox's web APIs: who you are, which place, which server. The second is the game connection itself: QUIC to the server Roblox picked, a login handshake, then a stream of replication until the world is complete enough to run scripts in.

Step through it:

1. **Sign in** (Who is this?, talking to the Roblox web APIs). Rove checks the cookie with Roblox before anything else, so an expired sign-in fails here, not halfway through a join. Every request from here on carries the cookie, a Windows player User-Agent with the current client version, and the headers the website sends. A 403 with a CSRF token is retried once.
   On the wire: → GET users.roblox.com/v1/users/authenticated; ← 200 { id, name, displayName }
2. **Find the place** (Is it playable?, talking to the Roblox web APIs). A place ID is checked against Roblox's place details. Share links and private servers are resolved to the codes gamejoin wants. A place that isn't public, or doesn't exist, stops here with “Place is not verified playable”.
   On the wire: → GET games.roblox.com/v1/games/multiget-place-details; ← { isPlayable: true, universeId }
3. **Ask for a server** (Status 0, 1, 13, 22 … 2, talking to the Roblox web APIs). Rove posts to gamejoin and keeps asking while Roblox says to wait: 0 and 1 while it finds a server, 13 when it's rate limiting, 22 while you're queued for a full one. Status 2 means ready. Rove checks the answer is for this account and place before going on.
   On the wire: → POST gamejoin.roblox.com/v1/join-game; ← { status: 1 }  no server yet; … 3 s; → POST /v1/join-game; ← { status: 2, joinScript }
4. **Connect** (QUIC, pinned, talking to the game server). The answer names a server and the hashes of its certificate. Rove connects with QUIC (ALPN h3) and accepts only that certificate, then opens a WebTransport session with its capabilities. It needs the bytecode-range capability; without it the join stops.
   On the wire: → QUIC Initial · ALPN h3; ← certificate (hash pinned); → CONNECT /wt  X-Rbx-Capabilities; ← 200
5. **Log in** (Five packets, talking to the game server). Early auth from the join ticket, then protocol sync (version 36, bytecode 13–14), verification, the ticket itself with the session ID, and an empty server ID. These are built from fields in the join answer; Rove doesn't invent any of them.
   On the wire: → A8  early auth; → 144  protocol sync; → 146  verification; → 138  ticket; → 143  server id
6. **Schema** (Numbers for everything, talking to the game server). The server sends its feature flags and its schema: a compressed table that numbers every class, property, event and enum it knows. Everything after this refers to classes and properties by those numbers, which is why a newer Roblox version doesn't break the decoder.
   On the wire: ← 147  feature flags; ← 151  schema (zstd); ← 129  services + scope
7. **Initial world** (Join data, talking to the game server). The world arrives in compressed join-data batches, with shared strings (scripts, meshes) sent once and referenced by hash. Tag 12 marks top-level replication complete; tag 13, join data complete.
   On the wire: ← 131 · 22  join data (zstd); ← 131 · 2  new instances …; ← 131 · 16  tag 12; ← 131 · 16  tag 13
8. **Streaming** (Tell it where you are, talking to the game server). In streaming places the server only sends what's near the replication focus. Rove sends a focus for each region it receives and, once the first region lands, a streaming resume. Some servers hold the character back until that resume arrives.
   On the wire: ← 131 · 13  stream data; → 131 · 26  replication focus; → streaming resume; ← your character
9. **Scripts run** (Ready and bound, talking to the the Luau VM). Once join data is complete and the local player is known, Luau starts: your script, then the game's own LocalScripts from ReplicatedFirst, the character, PlayerScripts, PlayerGui and Backpack. Every received script is checked against Roblox's public signing keys before it loads.
   On the wire: ← tag 13 + LocalPlayer; → ▶ your script; → ▶ game LocalScripts

What can go differently:

- **queued for a full server** (step 3, Status 22): The server you asked for is full. Rove keeps its place in the queue for up to 60 checks, about three minutes.
- **rate limited** (step 3, Status 13): Roblox is rate limiting joins from this network. Rove waits longer between tries: 6 seconds, not 3.
- **server full** (step 3, Status 6): Status 6 isn't a wait. Rove stops and says so; pick another server. The join stops with "That server is full".
- **expired sign-in** (step 1, 401): The cookie is checked first, so a stale one fails here in a few milliseconds, not after a server has been allocated. The join stops with "Roblox says this sign-in has expired".

## Asking for a server

Rove posts to `gamejoin.roblox.com` with the place ID and a fresh `gameJoinAttemptId`:

| Path | Used for |
|---|---|
| `/v1/join-game` | a public place |
| `/v1/join-game-instance` | a specific server (`--job-id`, sent as `gameId`) |
| `/v1/join-private-game` | a private server, by `linkCode` or `accessCode` |

Every request carries the cookie, a Windows player User-Agent with the current client version (fetched from `clientsettings.roblox.com` and cached for six hours), and the headers the website would send. If Roblox answers 403 with an `x-csrf-token`, Rove stores the token per host and retries once; a challenge header is never retried.

### Status codes

The answer has a `status`. Rove keeps asking while Roblox says to wait, and stops on anything else:

| Status | Meaning | What Rove does |
|---|---|---|
| `0`, `1` | No server yet | Retries every 3 s, up to 8 attempts |
| `2` | Ready | Checks the answer is for this account and place, then connects |
| `13` | Flooded (rate limited) | Retries every 6 s |
| `22` | Queued for a slot in that server | Keeps its place for up to 60 checks (about three minutes) |
| `6` | Server full | Stops: "That server is full" |
| anything else | Rejected | Stops and shows Roblox's own message |

The official client polls the same set; Rove found them in its join handler.

## The connection

The ready answer names a server and how to reach it. Rove connects with QUIC (the `quinn` library), checking the server's certificate against hashes from the join answer, not a certificate authority. On top of QUIC it opens a WebTransport session at `/wt` with its capabilities in a header. Every UDP datagram is wrapped in Roblox's routing header with the routing token from the join.

| Setting | Value |
|---|---|
| ALPN | `h3` |
| Idle timeout | 15 s, keep-alive every 2 s |
| Connect timeout | 20 s |
| Required capability | bytecode range (`0x100000`); without it Rove stops with `bytecode-range-negotiation-unavailable` |

## Logging in

Five packets, in order, on the login channel:

1. **Early auth** (`0xA8`), built from the ticket blobs in the join answer.
2. **Protocol sync** (`144`): protocol version 36, the bytecode range Rove reads (13–14) and identity fields the server issued.
3. **Verification** (`146`).
4. **Ticket** (`138`): user ID, ticket, version, checksum and session ID.
5. **Server ID** (`143`), empty.

The server answers with its feature flags (`147`), the network schema (`151`) that numbers every class, property and event, and the top-level services (`129`).

## Getting the world

Then replication starts: `ID_DATA` packets (`131`) full of new instances, property changes and events, and `ID_ISR` (`161`) with physics state. [Replication](https://docs.rove.wtf/replication) covers what's in them.

In places with streaming enabled the server only sends what's near you, and it needs to be told where "you" are. Rove sends a replication focus for each region it receives and, once any region has arrived, a streaming resume. Some streaming servers hold back the character until they get it.

## When scripts start

Two things must be true before any Luau runs: the server has said initial replication is complete (a tag item with value `13`, `JoinDataCompleted`), and the local player is known. From that frame on:

- your script (`--script`, or whatever you run from the app) runs,
- received game scripts run if they're LocalScripts in ReplicatedFirst, your character, PlayerScripts, PlayerGui or Backpack, or Scripts with `RunContext` set to `Client`, and aren't disabled.

Each received script's bytecode is checked against Roblox's public signing keys before it's allowed to load.

## Leaving

A session ends when you leave, when its time is up, or when the server closes it. The server's reason is kept in the session report:

| Packet | Recorded as |
|---|---|
| `21` | `disconnection_notification` |
| `22` | `connection_lost` |
| `142` | `protocol_mismatch` (reason 259) |
| `152` / `250` | `server_kick` (reason 267), with the kick message |
| `146` not verified | `placeid_verification_failed` (reason 263) |


---

# Replication

> How the Roblox server describes its world to a client, and how Rove decodes, stores and serves it to Luau. With an explorer for every packet, item and property type.
> Rove documentation: https://docs.rove.wtf/replication

A Roblox server never sends a "map". It sends a stream of small edits to a tree of instances: create this Part under that Model, set its CFrame, fire this RemoteEvent, delete that Tool. The client applies them in order. Rove decodes the same stream and keeps the same tree, so a script asking for `workspace.Map.Spawn.Position` gets the answer the real client would.

## Be the server

The quickest way to understand replication is to cause some. Below are two copies of a small world: the server's, which you control, and Rove's. When the widget scrolls into view Rove joins, and the world arrives the way a real one does. After that, every change you make on the left becomes the item a Roblox server would send, with the same byte layout. It crosses the wire after the delay you choose, and Rove decodes it on the right. Rove's copy never looks at the server's; it only parses bytes.

(Interactive on the web page: two copies of a small world, the server's and Rove's. Each change on the server side is encoded as the real replication item, sent after an adjustable delay and decoded into Rove's copy. Example: moving a part sends a Change Property item, `83 03 <Guid> <property id u16> 00 <x f32> <y f32> <z f32> <orientation u8> 00`; a new part sends a New Instance item with the class id, its properties and the parent Guid.)

Things to try: drag the crate and watch only the `x` and `z` floats change. Rotate it and one byte changes. Rename it and the item grows by the length of the name. Turn latency up and the two worlds disagree for exactly that long.

The class and property numbers (Part is `156`, CFrame is `282`) belong to this pretend server. A real one sends its own table first, which is the next section.

## The stream

Three top-level packets carry almost all of it:

| Packet | What's in it |
|---|---|
| `129` globals | The top-level services (Workspace, Players, ReplicatedStorage …) and this client's scope. Always first. |
| `131` `ID_DATA` | A list of replication items: new instances, property changes, events, deletions, streaming regions. Ends with item `0`. |
| `161` `ID_ISR` | Instance state: compact, frequently changing physics (positions, velocities) for many instances at once. |

Before any of that, `151` delivers the **schema**: a table that numbers every class, property, event and enum the server knows about. Item bytes refer to classes and properties by those numbers, so the schema has to arrive first and Rove decodes everything through it. A newer Roblox version can add properties without breaking Rove, because their numbers come from the server.

## Instances and references

Every instance has a `Guid`: a scope (`varuint32`) and an index (`u32`). Scope `0` means null. References between instances (a part's parent, an `ObjectValue`'s value) are Guids, and the server may refer to an instance before it has sent it, so Rove keeps unresolved references and links them when the target arrives.

A **new instance** item (`2`) carries the Guid, the class number, two loops of properties (references and strings first, then everything else), and finally the parent. A **property change** item (`3`) carries the Guid, the property number and one value. Deletions come as single (`1`) or batched (`27`) items.

### Initial join data

The bulk of the world arrives in **join data** items (`11` and `22`): Zstandard-compressed batches of whole instances. Item `22` splits them into subtypes: shared strings first, then instance batches with skip ranges, then net assets. Shared and protected strings (`46`, `47`) are sent once as a 16-byte Blake2b-128 key plus the bytes, then referenced by key, which is how a game's 2,500 scripts don't cost 2,500 copies.

When the server's done, a tag item (`16`) says so: `12` for top replication complete, `13` for join data complete. Scripts start at `13`.

## Explore it

Every packet, item, property type and attribute type Rove decodes, with its exact byte layout. Filter by name or number; select a row for its layout.

Every packet, replication item, property type and attribute type Rove decodes, with its byte layout. These tables are generated from the IDA cross-check notes.

### Top-level packets

| Id | Shuffled id | Name | Format |
|---|---|---|---|
| 14 (0x0E) | 14 | RakNet PingProbe A | u8(0x0E) + u32 (4B) |
| 15 (0x0F) | 15 | RakNet PingProbe B | u8(0x0F) + u32 (4B) |
| 16 (0x10) | 16 | ID_CONNECTION_REQUEST_ACCEPTED | Connection accepted timing hook |
| 21 (0x15) | 21 | ID_DISCONNECTION_NOTIFICATION | u8(0x15) + optional i32 reason_code (257..=321) + optional bounded text |
| 22 (0x16) | 22 | ID_CONNECTION_LOST | u8(0x16) (+ optional i32 reason_code) |
| 27 (0x1B) | 27 | ID_TIMESTAMP | u8(0x1B) + u64 remote_send_ms + u64 local_echo_ms + u8 inner_id (or u8 inner_id + u64 local_echo_ms when rep[16123]&2 != 0) + inner payload |
| 129 (0x81) | — | ID_TOP_REPLICATION | Top-container service instances + local peer scope (SessionCore::ingest) |
| 130 (0x82) | — | Legacy ignored | No-op (return 0) |
| 131 (0x83) | 181 (0xB5) | ID_DATA | u8(0x83 or 0xB5) + ID_DATA item opcodes (1..=43) terminated by u8(0x00) |
| 132 (0x84) | 176 (0xB0) | ID_REQUEST_MARKER | u8(0x84 or 0xB0) + u32 marker_id (echoed as MarkerItem 4 in ID_DATA) |
| 133 (0x85) | 231 (0xE7) | ID_PHYSICS | u8(0x85 or 0xE7) + MechanismItem root stream terminated by 0x00 Guid |
| 134 (0x86) | 189 (0xBD) | ID_TOUCHES (TouchItemS2) | u8(0x86 or 0xBD) + (Guid part_a, Guid part_b, u8 state <= 4) loop until part_a == Null (0x00) |
| 135 (0x87) | — | ID_CHAT_ALL | u8(0x87) + varuint32 scope + i32 idx + u32_string msg + up to 2 x bool |
| 136 (0x88) | — | ID_CHAT_TEAM | u8(0x88) + varuint32 scope + i32 idx + u32_string msg + up to 2 x bool |
| 137 (0x89) | — | Legacy ignored | No-op (return 0) |
| 139 (0x8B) | — | ID_CHAT_GAME_MESSAGE | u8(0x8B) + u32_string msg + up to 2 x bool |
| 140 (0x8C) | — | ID_CHAT_WHISPER | u8(0x8C) + varuint32 scope + i32 idx + Guid target + u32_string msg + up to 2 x bool |
| 141 (0x8D) | — | ID_CLUSTER (Terrain voxels) | u8(0x8D) + Guid terrain + (if Workspace.StreamingEnabled: u8 sub_id < 6 [+ i32 if sub_id == 5]) + readCompressedBitStream |
| 142 (0x8E) | — | ID_PROTOCOL_MISMATCH | u8(0x8E) -> disconnect reason 259 |
| 144 (0x90) | — | ID_SUBMIT_TICKET (C->S) | Client join authentication/ticket submission |
| 145 (0x91) | — | Legacy ignored | No-op (return 0) |
| 146 (0x92) | — | ID_PLACEID_VERIFICATION | u8(0x92) + bool verified (true -> verified; false -> disconnect reason 263) |
| 147 (0x93) | — | ID_PROTOCOL_SYNC (FFlags) | u8(0x93) + u8 skipped + u16 count + count * (u16_str key, u16_str val) (carries DebugAdaptivePVCompressor) |
| 151 (0x97) | — | ID_SCHEMA_SYNC | u8(0x97) + readCompressedBitStream network schema table |
| 152 (0x98) | 250 (0xFA) | ID_KICK (Player::Kick) | u8(0x98 or 0xFA) + u32_string message + u32_string extra_json -> disconnect reason 267 |
| 154 (0x9A) | 164 (0xA4) | ID_MICROPROFILER_DUMP | u8(0x9A) + i32 + i32 + readCompressedBitStream |
| 155 (0x9B) | 207 (0xCF) | Challenge packet | u8(0x9B or 0xCF) + u32 id1 + u32 id2 + u32_string payload |
| 161 (0xA1) | 161 | ID_ISR | u8(0xA1) + u32 step + u32 group_count + i32 default_scope + LOD groups |
| 162..=164 | 203..=205 | Channel control | u8(id) + channel framing bytes |
| 165 (0xA5) | 165 | ID_LARGE_REPLICATOR | u8(0xA5) + u8 sub_type (7 = ack, else chunk delivery) |
| 166 (0xA6) | 191 (0xBF) | ID_INPUT (AuroraInput) | u8(0xA6 or 0xBF) + AuroraInput frame data |

### `ID_DATA` replication items

| Id | Name | Direction | Layout after the opcode byte |
|---|---|---|---|
| 0 | End Item | Both | 0B — terminates ID_DATA item loop |
| 1 | Delete Items | Both | Guid target |
| 2 | New Items | Both | Guid instance + u16 class_id + PropLoop(group=2: {3,6,28,33,34,47,69}, compressed=true) + PropLoop(group=1: others, compressed=true) + ContextTrail + Guid parent (+ optional u8 intent_flags) |
| 3 | Change Property Items | Both | Guid instance + u16 prop_id + VersionHeader (S->C sub_104DBAE50: 1B bool reset only; C->S: bool has_ver [+ zigzag32]) + (Guid parent or PropertyValue(compressed=true) + ContextTrail) |
| 4 | Marker Items | Both | u32 marker_id (4B LE) |
| 5 | Other Items 1 (PingItem) | Both | u8 flags (<=0x1F) + u64 ts + u32 send_stats + (6 x u32 if flags&1, else 3 x f32 if flags&2) + 2 x u32 + u8 unreliable + (u32 if flags&4) + (f32 if flags&0x10) + (u8 + tracer if flags&8) |
| 6 | Other Items 2 (PingBackItem) | Both | Identical layout to 5 |
| 7 | Event Invocation Items | Both | Guid target + u16 event_id + schema.events[event_id] args (compressed=true) + ContextTrail |
| 8 | Request Character Items | C->S | u32 spawn_flags + u32_string avatar_token + Guid player |
| 9 | Other Items 3 (PmcConfig / Rocky) | Both | S->C: u8 sub_type == 4 (1B); C->S: u8 sub_type == 0 + 5 x u32 (21B) |
| 10 | CFrame Ack Items | C->S | Guid instance + u16 prop_id + bool has_ver (+ zigzag32 if true) + i32 ack_step |
| 11 | Join Data Items | S->C | u32 count; if > 0: readCompressedBitStream of count * JoinObject(compressed=false) + ContextTrail |
| 12 | Delete Pure Object Items | C->S | Guid target + varuint32 token |
| 13 | Stream Data Items | S->C | JoinDataItem (11) body + do { u8 hdr; code = hdr & 0xF7: 0 => StreamRegion::Id, 1 => +Y, 2 => +Z, 3 => +X, 4 => (INT32_MAX)^3 } while (hdr & 0x08 != 0) |
| 14 | Region Removal Items | C->S | StreamRegion::Id + u32 gc_token + u32 guid_count + u8 comp_flags + inline/Zstd guid_count * (Guid [+ varuint32_str(16) if has_hash]) |
| 15 | Instance Removal Items | C->S | Guid instance |
| 16 | Tag Items | S->C | i32 tag_id (12 = TopReplicationCompleted, 13 = JoinDataCompleted) |
| 17 | Stats Items | S->C | i32 version: v9+ 2xf32; v8+ bool [+ zstd u32_str]; v7+ i32 + zstd u32_str; v6+ f64 total + **4** × (i32 count + count*(u32_str + f64)) (developerTags, internalCategories, placeScriptMemoryCategories, coreScriptMemoryCategories); v3+ bool [+ 6xi32]; jobs loop; scripts loop; 5xf32 |
| 18 | Other Items 4 | C->S | u8 n: if 0xFF skip 4 * u8 + 4B; else skip 4 * n + 4B + 3 x u64 |
| 19 | Resolve Atomic Tree Items | S->C | Guid root_instance + Guid parent_instance |
| 20 | Streaming Info Items | S->C | StreamRegion::Id + i32 radius + u32 pause_version |
| 21 | Change Attribute Items | Both | Guid instance + varuint32_str attr_name (max 100) + varuint32_str value_blob ([0x01] = delete) |
| 22 | Join Data Items V2 | S->C | u8 subtype + readCompressedBitStream: 1 = SharedString stream; 2..=4 = u32 count + varuint32 skips + skip ranges + JoinObjects; 5 = NetAssets stream |
| 23 | Stream Terrain Item | — | Outbound helper only (readItem throws inside ID_DATA) |
| 24 | Stream Prefetch Info Items | S->C | StreamRegion::Id + i32 val0 + i32 val1 |
| 25 | Stream Prefetch Request Items | Both | 3 x f32 center + f64 radius + i32 priority_or_timeout (24B) |
| 26 | Stream Replication Focus Items | Both | u32 focus_id + StreamRegion::Id + i32 max_radius + f32 opt_radius + bool + bool + u32 step_id |
| 27 | Destroy Items | S->C | u32 count + count * Guid (DeserializedDestroyInstanceItem) |
| 28 | Client Quota Stream Update Items | C->S | u8 quota_flags + i32 memory_level + u16 max_regions |
| 29 | Stream Model Persistent Player Add | S->C | Guid model |
| 30 | Stream Model Persistent Player Remove | S->C | Guid model |
| 31 | Client QoS Items | S->C | u8 qos_type + u8 qos_val + (u32_string iff qos_type == 1 \|\| qos_type == 2) |
| 32 | Change Inst Item (Guacamole) | S->C | u32 id + u32 byte_len + byte_len raw bytes |
| 33 | Change ObjProp Item | C->S | Direct writer (u32 id + u32 byte_len + bytes), not in readItem switch |
| 34 | Deferred SharedString Item | — | Synthesized from JoinDataItemV2 (22 subtype 1) |
| 35 | ISRTimestamp Items | Both | i32 isr_step (4B LE, DeserializedISRTimestampItem) |
| 36 | Stream Replication Focus Remove | Both | u32 focus_id (4B LE) |
| 37 | Stream Pin Data Items | S->C | StreamDataItem (13) body (JoinData + 0..=4/0x08 region loop) + Guid target + i32 pin_id + bool pinned |
| 38 | (Unused) | None | Unassigned |
| 39 | Stream Replication Focus Frustum | S->C | u32 focus_id + 15 x f32 (64B) |
| 40 | Stream Replication Focus Frustum Remove | Both | u32 focus_id (4B LE) |
| 41 | Instance Intent Item | S->C | u32 count + count * (Guid instance, u8 intent_mask) (max S->C opcode) |
| 42 | Stream Excluded Instances Item | None | Registered name only |
| 43 | Region Terrain LOD Removal Item | C->S | StreamRegion::Id + u8 lod_level (max C->S opcode) |
| 45 | Cluster (DeserializedClusterItem) | Top 141 | Top-level 0x8D (ID_CLUSTER) only |
| 46 | Touch (DeserializedTouchItemS2) | Top 134 | Top-level 0x86 (ID_TOUCHES) only |

### Property types

| Id | Type | In ID_DATA, join data and variants | In ID_ISR |
|---|---|---|---|
| 0 | Nil (Variant) | 0B in Variant (sub_104EB0944) | Throws |
| 1, 4, 5, 23, 45 | (Unused) | Throws "Unsupported property type" | Throws |
| 2 | String | varuint32 len + lenB | varuint32 len + lenB |
| 3 | ProtectedString (v0) | 0B (no-op, Group 2) | 0B (no-op) |
| 6 | ProtectedString (Cached) | 16B Blake2b-128 hash + ContextTrail (Group 2) | 0B (no-op) |
| 7 | Enum | varuint32 token (Variant prepends u16 enum_id) | varuint32 token |
| 8 | ContentId | compressed=false: varuint32_str; compressed=true: u8 hdr (idx = hdr>>1 in schema.strings + zigzag64 if hdr&1 else varuint32_str) | 0B (no-op) |
| 9 | Bool | u8 (0 or 1, 1B) | u8 (1B) |
| 10 | Int | zigzag varint32 | zigzag varint32 |
| 11 | Float | f32 LE (4B) | f32 LE (4B) |
| 12 | Double | f64 LE (8B) | f64 LE (8B) |
| 13 | UDim | f32 scale + i32 offset (8B) | f32 + i32 (8B) |
| 14 | UDim2 | 2 x (f32 scale, i32 offset) (16B) | 2 x (f32, i32) (16B) |
| 15 | Ray | 3 x f32 origin + 3 x f32 direction (24B) | 6 x f32 (24B) |
| 16 | Faces | i32 LE (4B, & 0x3F) | i32 LE (4B, & 0x3F) |
| 17 | Axes | i32 LE (4B, & 0x07) | i32 LE (4B, & 0x07) |
| 18 | BrickColor | u16 LE (2B) | u16 LE (2B) |
| 19 | Color3 | 3 x f32 LE (12B) | 3 x f32 LE (12B) |
| 20 | Color3uint8 | 3 x u8 (3B) | 3 x u8 (3B) |
| 21 | Vector2 | 2 x f32 LE (8B) | 2 x f32 LE (8B) |
| 22 | Vector3 | 3 x f32 LE (12B) | 3 x f32 LE (12B) |
| 24 | Vector2int16 | 2 x i16 LE (4B) | 2 x i16 LE (4B) |
| 25 | Vector3int16 | 3 x i16 LE (6B) | 3 x i16 LE (6B) |
| 26 | CFrame (Matrix) | 3 x f32 pos + u8 orient_id (1..=36 -> 13B; 0 -> + 9 x f32 = 49B) | Same (13B or 49B) |
| 27 | CFrame (Quat) | 3 x f32 pos + u8 orient_id (1..=36 -> 13B; 0 -> + u16 + u32 quat = 19B) | Same (13B or 19B) |
| 28 | Object (Ref) | Guid (Group 2) | Guid |
| 29 / 30 | Tuple / ValueArray | varuint32 count + count * Variant | 0B (no-op) |
| 31 / 32 | ValueTable / ValueMap | varuint32 count + count * (varuint32_str key, Variant) | 0B (no-op) |
| 33 | BinaryString | readContentId (Group 2) | 0B (no-op) |
| 34 | SystemAddress | varuint32 (Group 2) | 0B (no-op) |
| 35 | NumberSequence | u32 count + count * (f32 time, f32 val, f32 env) (4 + 12*countB) | Same |
| 36 | NumberSequenceKeypoint | 3 x f32 (time, val, env, 12B) | 3 x f32 (12B) |
| 37 | NumberRange | 2 x f32 (min, max, 8B) | 2 x f32 (8B) |
| 38 | ColorSequence | u32 count + count * (f32 time, 3xf32 rgb, f32 env) (4 + 20*countB) | Same |
| 39 | ColorSequenceKeypoint | 5 x f32 (time, r, g, b, env, 20B) | 5 x f32 (20B) |
| 40 | Rect2D | 4 x f32 (x0, y0, x1, y1, 16B) | 4 x f32 (16B) |
| 41 | PhysicalProperties | u8 flags: (flags&1)==0 -> 1B (Null); <2 -> 5xf32 (21B); >=2 -> 6xf32 (25B) | Same (1B, 21B, 25B) |
| 42 | Region3 | 6 x f32 (min 3xf32 + max 3xf32, 24B) | 6 x f32 (24B) |
| 43 | Region3int16 | 6 x i16 (min 3xi16 + max 3xi16, 12B) | 6 x i16 (12B) |
| 44 | Int64 | zigzag varint64 | zigzag varint64 |
| 46 | SharedString | 16B Blake2b-128 key + ContextTrail | 0B (no-op) |
| 47 | ProtectedString (Bytecode) | 16B Blake2b-128 key + ContextTrail (Group 2) | 0B (no-op) |
| 48 | DateTime | i64 unix_ms LE (8B) | i64 LE (8B) |
| 49 | InstanceName | u8 hdr: hdr&0x80 -> schema.names index; else inline length + bytes | 0B (no-op) |
| 50 | OptionalCFrame (Matrix) | u8 hdr: <0x80 -> 1B (Null); ==0x80 -> 9xf32 + 3xf32 (49B); >0x80 -> 3xf32 (13B) | Same (1B, 13B, 49B) |
| 51 | OptionalCFrame (Quat) | u8 hdr: <0x80 -> 1B (Null); ==0x80 -> 6B quat + 3xf32 (19B); >0x80 -> 3xf32 (13B) | Same (1B, 13B, 19B) |
| 52 | UniqueId | u64 random (8B) + u32 time (4B) + u32 index (4B) = 16B | Same (16B) |
| 53 | PathWaypoint | 3 x f32 pos + u8 action (<3) + u32_string label | 0B (no-op) |
| 54 | Font | u16 weight + u8 style + u32_string family (\->/) + u32_string cachedFaceId | Same |
| 55 | SecurityCapabilities | u64 LE (8B) | u64 LE (8B) |
| 56 | Attributes / Buffer | varuint32 comp_len + varuint32 raw_len + raw/Zstd bytes | 0B (no-op) |
| 57 | ReplicationPV | AdaptivePV (sub_10455D1B0) when DebugAdaptivePVCompressor=true, else LegacyPV (sub_105031284, lod=0) | AdaptivePV (default) or LegacyPV (lod=0..=3) |
| 58 | FacsReplicationData | u8 flags (<=7) + 3 x u16 + u8 len + lenB (8 + lenB) | Same (8 + lenB) |
| 59 / 60 | NetAssetHandle / NetAssetRef | With schema.lr_types: varuint16 idx (0xFFFF -> Null; else u64 id + varuint32 idx); else u64 id + varuint32 idx + u64 type_word | 0B (no-op) |
| 61 | Content | varuint32 source_type: 0 -> Null; 1 -> readContentId; 2 -> Guid; 3 -> varuint32_str | Throws |
| 62 | PredictionTimestamp | u64 microseconds LE (8B) | u64 LE (8B) |
| 63 | SlimPayload (CSG) | i8 count; if > 0: count * (3xu8 pos + u32 quat) + count * u8 (1 + 8*countB) | Throws |
| 64 | (Reserved) | Throws | 0B (no-op) |
| 65 | AnimTrackPlayState | bool playing + f32 speed + f64 ref_step (13B) | Same (13B) |
| 66 | AnimTrackMetadata | bool looped + i16 priority (3B) | Same (3B) |
| 67 | AnimTrackWeight | f32 weight + f32 fade + f64 ref_step (16B) | Same (16B) |
| 68 | User | zigzag64 + varuint32 + zigzag64 + zigzag64 | Same |
| 69 | WeakObject | Guid (Group 2) | Guid |
| 70 | TweenInfo (v1) | f32 time + f32 delay + i32 repeats + u8 style (<11) + u8 dir (<3) + bool reverses (15B) | Same (15B) |
| 71 | TweenInfo (v2) | 15B base (style < 13) + (2xf32 if style==12; u8 n + n*2xf32 if style==11) | Same |

### Attribute types

| Tag | Type | Layout |
|---|---|---|
| 1 / 22 | Nil / Empty | 0B ([0x01] deletes attribute in ChangeAttributeItem 21) |
| 2 | String | u32 len LE + lenB |
| 3 | Bool | u8 (0 or 1, 1B) |
| 4 | Int (int32) | i32 LE (4B) |
| 5 | Float (f32) | f32 LE (4B) |
| 6 | Double (f64) | f64 LE (8B) |
| 7 | ValueArray | u32 count LE + count * AttributeValue (bounded depth <= 16, <= 4,096 items) |
| 8 | ValueMap | u32 count LE + count * (u32_str key, AttributeValue) |
| 9 | UDim | f32 scale + i32 offset (8B) |
| 10 | UDim2 | 2 x (f32 scale, i32 offset) (16B) |
| 11 | Ray | 6 x f32 LE (24B) |
| 12 / 13 | Faces / Axes | u32 LE (4B, & 0x3F / & 0x07) |
| 14 | BrickColor | u32 LE (4B) |
| 15 / 16 / 17 | Color3 / Vector2 / Vector3 | 3 x f32 (12B) / 2 x f32 (8B) / 3 x f32 (12B) |
| 18 / 19 | Vector2int16 / Vector3int16 | 2 x i16 (4B) / 3 x i16 (6B) |
| 20 | CFrame | 3 x f32 pos + u8 orient_id (0 -> + 9xf32 = 49B; 1..=36 -> 13B) |
| 21 | EnumItem | u32_str enum_family + u32 token LE |
| 23 | NumberSequence | u32 count + count * (f32 env, f32 time, f32 val) *(envelope first)* |
| 24 | NumberSequenceKeypoint | f32 env, f32 time, f32 val (12B) |
| 25 | ColorSequence | u32 count + count * (f32 env, f32 time, 3xf32 rgb) *(envelope first)* |
| 26 | ColorSequenceKeypoint | f32 env, f32 time, 3xf32 rgb (20B) |
| 27 / 28 | NumberRange / Rect | 2 x f32 (8B) / 4 x f32 (16B) |
| 29 | PhysicalProperties | u8 flags: 0 -> 0B (Null); 1 -> 5xf32 (20B); 2 -> 6xf32 (24B) |
| 30 | Color3uint8 | 3 x u8 (3B) |
| 31 / 32 | Region3 / Region3int16 | 6 x f32 (24B) / 6 x i16 (12B) |
| 33 | Font | u16 weight + u8 style + u32_str family + u32_str cachedFaceId |
| 34 | SecurityCapabilities | u64 LE (8B) |
| 35 | UDim3 | 3 x (f32 scale, i32 offset) (24B) |
| 36 | TweenInfo (v1) | f32 time + f32 delay + i32 repeats + u32 style (<11) + u32 dir (<3) + bool reverses (21B) |
| 37 | InstanceRef | Guid |
| 38 | Int64 | i64 LE (8B) |
| 39 | Content (URI) | u32_str uri |
| 40 | Buffer | u32 len LE + lenB |
| 42 | TweenInfo (v2) | 21B base (style < 13) + (2xf32 if style==12; u8 mode + 4xf32 if style==11) |

These tables come straight from the [IDA cross-check](https://docs.rove.wtf/notes/ida-notes), where each one was verified against the Mac Roblox client.

## Physics state (ISR)

Positions change too often to send as property changes. `ID_ISR` packets carry them in groups by level of detail:

- A 13-byte header: the step number, the group count and a default scope.
- Per group: an object count, a level of detail (0–3) and a time delta.
- Per object: Guid, class, a bitmask of which properties are present, then just those properties.

Positions, rotations and velocities use the **AdaptivePV** encoding. A header byte says which parts are zero; each non-zero vector picks a bit width from 12 to 52 bits by magnitude, and rotations use 0, 4, 5 or 6 bytes from equal-area spherical tables. A slow, upright, nearby part costs a few bytes.

Each vector starts with a 4-bit bucket (the position's gets two more bits from the header). A vector in bucket `b` can reach ±2<sup>b</sup>, and the bucket decides the width: 12 bits per axis up to bucket 5, then 20, 28, 36, 44 and 52. The sender picks the smallest bucket that fits, so precision follows size. Move the sliders and the layout changes with them; what's shown under each vector is what Rove's decoder gets back from those exact bytes.

(Interactive on the web page: sliders for a part's distance from the origin, speed and spin, showing the AdaptivePV bytes. Each vector picks the smallest bucket b whose range ±2^b holds it; the bucket sets the bit width per axis: 12 bits up to bucket 5, then 20, 28, 36, 44 and 52. A zero vector costs one header bit and no bytes.)

The rotation here is left upright (mode 0, no bytes). A tilted part adds 4, 5 or 6 bytes for it.

## Ownership

Each assembly of parts has a **network owner**. The server simulates its own parts; a client simulates its character and anything handed to it. Rove reads ownership from `NetworkOwnerV3`, comparing it to the session-local id of Terrain's owner (the server), not to the world scope. That distinction is why the character spawns and moves correctly.

For parts it owns, Rove runs its own physics and sends the results back (`ID_ISR` outbound and CFrame acks, item `10`), which is what lets `Humanoid:MoveTo` walk 30 studs and have the server accept it. For parts it doesn't own, it applies the server's poses as they arrive (`133` / `231`, up to 256 per tick), keeping any local overrides a script made.

## Streaming

With `StreamingEnabled`, the server only sends regions near a **replication focus**. Rove sends a focus item (`26`) for each region it receives, 512 studs around it, plus one streaming resume once the first region lands. Some servers withhold the character until they've seen that resume. Regions come and go: stream data (`13`), region removal (`14`) and pin items (`37`) manage them.

## Storage

Replicated instances don't become full objects until a script touches them. Each one is a compact record: interned class name and parent, plus a 40-byte packed property block with 53 binary value tags (Vector3, CFrame forms, Color3, enum, references …). Hierarchy walks, `FindFirstChild`, tag queries and spatial queries read those records directly. In lightweight mode, pristine parts more than 384 studs from the character fold back into records every 250 ms.

That's how Grow a Garden, with 109,886 replicated instances, runs in 38 MB. [Performance](https://docs.rove.wtf/performance) has the measurements.


---

# Wire format

> The primitive encodings under every Roblox packet, with a live decoder you can paste bytes into.
> Rove documentation: https://docs.rove.wtf/wire

Every packet is built from a small set of primitives. Numbers are little-endian. Lengths and counts are usually variable-length integers. Signed variable-length integers are zig-zag encoded so small negative numbers stay small.

## Primitives

| Primitive | Encoding |
|---|---|
| readUInt8 / readInt8 | u8 / i8 (1B) |
| readBool | u8 (0 or 1, 1B) |
| readUInt16 / readInt16 | u16 / i16 LE (2B) |
| readUInt32 / readInt32 | u32 / i32 LE (4B) |
| readUInt64 / readInt64 | u64 / i64 LE (8B) |
| readFloat / readDouble | IEEE-754 f32 (4B LE) / f64 (8B LE) |
| readVarUInt32 / readVarUInt64 | Unsigned LEB128 (7 bits/byte, max 5B / 10B) |
| readVarUInt16 | Unsigned LEB128 bounded <= 0xFFFF |
| readZigZagInt32 / readZigZagInt64 | (u >> 1) ^ -(u & 1) over varuint32 / varuint64 |
| readBoundedString | u32 byte_len LE (4B) + byte_len raw bytes |
| readVarIntString | varuint32 byte_len + byte_len raw bytes |
| RakString::Deserialize | u16 byte_len LE (2B) + byte_len raw bytes (packet 147) |
| Replicator::readGuid | varuint32 scope: 0 -> Null (1B); else u32 index LE (1..5 + 4B) |
| StreamRegion::Id::read | u8 is_i32: 0 -> 3 x i8 (4B total); 1 -> 3 x i32 LE (13B total) |
| readCompressedBitStream | u32 comp_len LE + u32 raw_len LE + comp_len Zstd bytes |
| readContextTrail | Per unresolved SharedString/ProtectedString (6, 46, 47): 16B key + u8 cached (1 = 0B; 0 = varuint32 len + lenB Blake2b-128) |

## Decode bytes yourself

Pick a type, paste hex, and see how Rove reads it, byte by byte. The examples are real encodings. Select a byte and drag it up or down, or use the arrow keys, and watch the value move; flip single bits in the row that appears underneath.

(Interactive on the web page: a decoder for varuint32, zig-zag, Int64, Bool, Float, Double, String, Vector3, Vector3int16, CFrame, Color3, Color3uint8, BrickColor, UDim2, NumberRange, DateTime and Guid. Paste hex and see each byte's role; for example `00 00 00 00 00 00 28 41 00 00 80 C0` is `Vector3.new(0, 10.5, -4)`.)

## Variable-length integers

`varuint32` is LEB128: seven bits per byte, low bits first, with the top bit set on every byte except the last. Small numbers, which is most counts and lengths, take one byte.

Signed values are zig-zag encoded first, so the sign moves to the lowest bit and small negative numbers stay small too. Type a number, or step it across a boundary like 127 → 128 and watch a byte appear.

(Interactive on the web page: type a number and see its 7-bit groups and bytes. Examples: 0 → `00`, 127 → `7F`, 128 → `80 01`, 300 → `AC 02`, 16384 → `80 80 01`; zig-zag: −1 → `01`, −64 → `7F`, −300 → `D7 04`.)

## Compressed blocks

Large payloads (join data, terrain clusters, the schema) are Zstandard frames with both sizes up front: `u32 compressed length`, `u32 uncompressed length`, then the frame. Rove refuses frames whose declared size is over its limit before decompressing them.

## CFrames

A CFrame is a position (three `f32`) and an orientation byte. Ids `1`–`36` name the rotations that keep a part lined up with the axes. The id is computed from where the part's right and top faces point, `6 × right + up + 1`, so only the 24 pairs that are perpendicular are real rotations. Most CFrames in a build are one of them and cost 13 bytes.

Id `0` means "the full rotation follows": nine floats for the matrix form (49 bytes) or a packed quaternion for the quaternion form (19 bytes).

The 24 valid orientation ids (right axis × up axis; the third column is their cross product):

| Right \ Up | +X | +Y | +Z | −X | −Y | −Z |
|---|---|---|---|---|---|---|
| +X | · | 2 | 3 | · | 5 | 6 |
| +Y | 7 | · | 9 | 10 | · | 12 |
| +Z | 13 | 14 | · | 16 | 17 | · |
| −X | · | 20 | 21 | · | 23 | 24 |
| −Y | 25 | · | 27 | 28 | · | 30 |
| −Z | 31 | 32 | · | 34 | 35 | · |

Id 2 (right +X, up +Y) is no rotation.

Rove's decoder builds the matrix the same way this does: the right and up vectors from the id, and the third column as their cross product.


---

# The engine

> What Rove emulates for scripts: instances, properties, events, services, scheduling, physics, pathfinding, GUI and Actors, all in Rust around the official Luau VM.
> Rove documentation: https://docs.rove.wtf/engine

Game scripts don't talk to the network; they talk to an engine. `part.Touched:Connect`, `TweenService:Create`, `workspace:Raycast`, `task.wait`, `Humanoid:MoveTo`: each of those is engine behaviour that Roblox implements in C++. Rove reimplements that surface in Rust (the "Rust host"), around the unmodified C++ Luau VM and compiler. No Python, no Roblox code.

Behaviour is matched against the real client, either by measurement or by reading its machine code; the [engine notes](https://docs.rove.wtf/notes) record each comparison.

## Instances and properties

Reads go through the replicated record first, then local changes, then the class's default. Defaults for `Instance.new` objects come from Roblox's own API dump: 3,457 values across 395 classes, so `Instance.new("Part").Size` is `4, 1.2, 2` exactly as in Studio ([property defaults](https://docs.rove.wtf/notes/property-defaults)).

The examples on this page run in a real Rove client. Change them and press run.

```lua
local part = Instance.new("Part")
print(part.ClassName, part.Name, "anchored:", part.Anchored)
print(part.Material, part.Shape, part.BrickColor.Name)
print(string.format("size %g x %g x %g", part.Size.X, part.Size.Y, part.Size.Z))
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
Part	Part	anchored:	false
Enum.Material.Plastic	Enum.PartType.Block	Medium stone grey
size 4 x 1.2 x 2
```

Property writes fire `Changed` and `GetPropertyChangedSignal` the way Roblox does, including deferral ([property notifications](https://docs.rove.wtf/notes/property-notifications)). Destroyed instances behave like Roblox's: `Parent` is locked, connections go quiet and writes are accepted but have no effect ([instance cleanup](https://docs.rove.wtf/notes/instance-cleanup)).

```lua
local part = Instance.new("Part")
part.Parent = workspace

part:GetPropertyChangedSignal("Name"):Connect(function()
  print("2. then the handler: renamed to", part.Name)
end)
part.Name = "Door"
print("1. the line after the write runs first")

task.wait()
part:Destroy()
print("3. after Destroy, Parent is", part.Parent)
print("4. parenting it again works:", (pcall(function() part.Parent = workspace end)))
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1. the line after the write runs first
2. then the handler: renamed to	Door
3. after Destroy, Parent is	nil
4. parenting it again works:	false
```

## Events and scheduling

Signal handlers run deferred, at the next resumption point, like Roblox's default. The scheduler gives each frame a 64 ms slice and splits it into phases (`PreRender`, `RenderStepped`, `Heartbeat`, `Stepped` …), so a game with hundreds of render-step handlers doesn't starve. `task.wait`, `task.delay`, `task.defer` and `task.cancel` follow Roblox's ordering rules, including cancellation of waiting threads ([runtime waits](https://docs.rove.wtf/notes/runtime-waits)).

```lua
local RunService = game:GetService("RunService")

task.defer(print, "2. deferred: when this thread yields")
task.delay(0.1, print, "4. delayed: a tenth of a second later")
print("1. the main thread")

local step = RunService.Heartbeat:Wait()
print(string.format("3. one Heartbeat later (%.0f ms frame)", step * 1000))

local waiting = task.delay(5, print, "never printed")
task.cancel(waiting)
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1. the main thread
2. deferred: when this thread yields
3. one Heartbeat later (20 ms frame)
4. delayed: a tenth of a second later
```

`task.spawn` runs its function (or resumes a thread) immediately, inside the call, up to its first yield, as in Roblox; `task.defer` queues it for the end of the current step. `task.spawn`, `task.defer` and `task.delay` all accept a coroutine as well as a function.

## Services

Client-side services exist and behave, from the everyday (`Players`, `RunService`, `UserInputService`, `TweenService`, `HttpService`, `CollectionService`, `Debris`) to the specific:

| Service | Covered |
|---|---|
| `PathfindingService` | 3D grid A* over parts, terrain and modifiers, with climbing, jump arcs and smoothing |
| `ContextActionService` | binding, priorities, bound-action info, touch buttons |
| `TeleportService` | every teleport form, settings and teleport data |
| `MarketplaceService` | ownership checks, product info, purchase prompts |
| `BadgeService` · `GroupService` | badge and group lookups |
| `Lighting` | `ClockTime` / `TimeOfDay` sync, sun and moon directions |
| `PhysicsService` | collision groups |
| `GuiService` · `StarterGui` | insets, selection, core GUI toggles |
| `TextChatService` · `Chat` | chat version, filtering |

Server-only methods fail with Roblox's own client-side error message rather than silently returning nothing.

```lua
local CollectionService = game:GetService("CollectionService")
local TweenService = game:GetService("TweenService")

local lava = Instance.new("Part")
lava.Parent = workspace
CollectionService:AddTag(lava, "Lava")
print(#CollectionService:GetTagged("Lava"), "part is tagged Lava")

local tween = TweenService:Create(lava, TweenInfo.new(0.25), { Transparency = 1 })
tween.Completed:Connect(function(state)
  print("tween", state.Name, "- transparency is now", lava.Transparency)
  lava:Destroy()
  print(#CollectionService:GetTagged("Lava"), "tagged after Destroy")
end)
tween:Play()
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1	part is tagged Lava
tween	Completed	- transparency is now	1
0	tagged after Destroy
```

### Pathfinding, live

`PathfindingService` is a 3D grid A* over the real parts in the world. This asks it directly: the page builds your floor plan out of anchored parts in a Rove client, calls `ComputeAsync`, and draws the waypoints that come back.

(Interactive on the web page: draw walls on a floor and the page asks a real Rove client's PathfindingService for the route, then draws the waypoints it returns.)

## Physics

For the parts it owns, Rove simulates the world with gravity, collisions against parts and terrain, friction and bounce. It supports:

- **Movers:** legacy `BodyVelocity`, `BodyPosition`, `BodyGyro`, `BodyForce`, `BodyThrust` and `BodyAngularVelocity`, and modern `LinearVelocity`, `VectorForce`, `AlignPosition`, `AlignOrientation`, `AngularVelocity` and `Torque`.
- **Mechanical constraints:** springs, ropes, rods, hinges and prismatic joints.
- **Humanoids:** walking, `MoveTo` with `MoveToFinished`, jumping, flying and `FloorMaterial`.
- **Impulses:** `ApplyImpulse`, `ApplyAngularImpulse` and `ApplyImpulseAtPosition`.
- **Touch:** `Touched` and `TouchEnded`.

When nothing is moving, a frame's physics costs under a microsecond. Measured live in Classic Crossroads, a Rove character spawns in about a second, falls under gravity (196.2), walks 40 studs with `MoveTo`, jumps 6.4 studs and lands, and the server accepts every move.

In a live game the solver steps on its own. `stepphysics` drives it by hand, which makes a drop easy to watch:

```lua
local floor = Instance.new("Part")
floor.Anchored = true
floor.Size = Vector3.new(40, 1, 40)
floor.Position = Vector3.new(3000, 0, 3000)
floor.Parent = workspace

local crate = Instance.new("Part")
crate.Size = Vector3.new(4, 4, 4)
crate.Position = Vector3.new(3000, 30, 3000)
crate.Parent = workspace

for frame = 1, 90 do
  stepphysics(1 / 60)
  if frame % 15 == 0 then
    print(string.format("%.2f s   height %5.2f   speed %6.2f",
      frame / 60, crate.Position.Y, crate.AssemblyLinearVelocity.Magnitude))
  end
end
floor:Destroy()
crate:Destroy()
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
0.25 s   height 23.46   speed  49.05
0.50 s   height  4.66   speed  98.10
0.75 s   height  2.50   speed   0.00
1.00 s   height  2.50   speed   0.00
1.25 s   height  2.50   speed   0.00
1.50 s   height  2.50   speed   0.00
```

## Spatial queries

`Raycast`, `Blockcast`, `Spherecast`, `Shapecast`, `GetPartBoundsInBox`, `GetPartBoundsInRadius` and `GetPartsInPart` run against real part shapes and decoded mesh geometry, with `RaycastParams` and `OverlapParams` filters. Terrain is stored as sparse 4×4×4-stud voxels (zero bytes when a game has none) and takes part in rays, sweeps and collisions.

```lua
local ramp = Instance.new("Part")
ramp.Name = "Ramp"
ramp.Anchored = true
ramp.Size = Vector3.new(20, 1, 20)
ramp.CFrame = CFrame.new(5000, 10, 5000) * CFrame.Angles(0, 0, math.rad(30))
ramp.Parent = workspace

local params = RaycastParams.new()
params.FilterType = Enum.RaycastFilterType.Include
params.FilterDescendantsInstances = { ramp }

local hit = workspace:Raycast(Vector3.new(5000, 60, 5000), Vector3.new(0, -100, 0), params)
print("hit", hit.Instance.Name, "after", string.format("%.2f", hit.Distance), "studs")
print(string.format("surface normal %.3f, %.3f, %.3f", hit.Normal.X, hit.Normal.Y, hit.Normal.Z))
print("material", hit.Material.Name)
ramp:Destroy()
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
hit	Ramp	after	49.42	studs
surface normal -0.500, 0.866, 0.000
material	Plastic
```

## GUI and text

GUI layout follows Roblox's rules: `UIListLayout`, `UIGridLayout`, `UIPageLayout`, `UITableLayout`, `UIScale`, size and aspect constraints, `ClipsDescendants`. `GetGuiObjectsAtPosition` hit-tests it. Text is measured with real font shaping (HarfRust, with bidi and line breaking), so `TextBounds` and `TextFits` match. Rove measures text but never draws it.

## Actors

Each `Actor` gets its own Luau VM, as in Roblox, with parallel Luau (`task.desynchronize`, `task.synchronize`), `SharedTable` and cross-VM messaging. Changes an Actor makes merge back into the shared world atomically.

## Values

All the datatypes behave like Roblox's, down to the details: `CFrame` (`lookAt`, `lookAlong`, `fromAxisAngle`, Euler orders, `Orthonormalize`, slerped `Lerp`), `Color3` (`fromHex`, `ToHSV`), `BrickColor` with the full palette, `NumberSequence`, `TweenInfo`, and more.

```lua
local look = CFrame.lookAt(Vector3.zero, Vector3.new(10, 0, 0))
print("LookVector", look.LookVector)

local accent = Color3.fromHex("#bca0ff")
print("hex round trip", accent:ToHex(), " BrickColor", BrickColor.new(accent).Name)

print("3-4-5:", Vector3.new(3, 4, 0).Magnitude, " X cross Y:", Vector3.xAxis:Cross(Vector3.yAxis))
print("halfway:", Vector3.zero:Lerp(Vector3.new(10, 20, 30), 0.5))
```
Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
LookVector	1, 0, 0
hex round trip	bca0ff	 BrickColor	Pastel violet
3-4-5:	5	 X cross Y:	0, 0, 1
halfway:	5, 10, 15
```

Printing a `Vector3` shows every digit of its 32-bit floats (`1.2000000476837158`) where Roblox rounds to nine (`1.20000005`). The value is the same; only the text differs.

## What isn't there

There's no renderer, so anything that needs pixels doesn't exist: `ViewportFrame` contents, screenshots, real lighting. Audio is tracked (play state, time position, events) but not decoded. Some places' custom streaming or loading handshakes can delay the character. The [rust host note](https://docs.rove.wtf/notes/rust-host) keeps the current list of open parity work.


---

# Executor API

> Every function Rove adds to Luau, grouped and searchable, with signatures and the limits that apply.
> Rove documentation: https://docs.rove.wtf/executor

Scripts you run in Rove get the standard Luau and Roblox globals plus the functions below. Names follow the common UNC conventions, so existing scripts work; many have several aliases, all listed. Everything here was read from a live Rove client, and the signatures and limits from its source.

225 executor functions and aliases. Signatures and limits are taken from Rove's source; examples ran in a real Rove client and their recorded output follows each one.

### Environment & identity

Where your code runs, who it runs as, and what it can see.

#### `getgenv`

The executor's shared global table. Values set here are visible to every script you run.

```lua
getgenv() -> table
```

- Reads and writes go through to the VM's globals.

Example:

```lua
getgenv().docsCounter = (getgenv().docsCounter or 0) + 1
print("times this ran in this client:", docsCounter)
print("it's an ordinary global to every later script")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
times this ran in this client:	1
it's an ordinary global to every later script
```

#### `getrenv`

The game's own global environment, as Roblox scripts see it.

```lua
getrenv() -> table
```

- A copy of the engine globals made at install time, with its own _G. game and workspace stay live.

Example:

```lua
local env = getrenv()
print("the game's print is the one we call:", env.print == print)
print("executor functions aren't in it:", env.hookfunction == nil)
print("it has its own _G:", env._G ~= _G)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
the game's print is the one we call:	true
executor functions aren't in it:	true
it has its own _G:	true
```

#### `getsenv`

The environment of a running LocalScript or ModuleScript.

```lua
getsenv(script: Instance) -> table?
```

- nil when the script runs in an Actor VM.
- Errors "script has no instantiated environment" if it never ran.

#### `gettenv`

Aliases: `getthreadenv`

The environment table of a thread.

#### `identifyexecutor`

Aliases: `getexecutorname`

Returns "rove" and "1.00".

```lua
identifyexecutor() -> ("rove", "1.00")
```

Example:

```lua
local name, version = identifyexecutor()
print(name, version)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
rove	1.00
```

#### `getthreadidentity`

Aliases: `getidentity`, `getthreadcontext`

The security identity of the current thread.

```lua
getthreadidentity() -> number
```

- Default 8.

Example:

```lua
print("identity", getthreadidentity())
setthreadidentity(2)
print("after setthreadidentity(2):", getthreadidentity())
setthreadidentity(8)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
identity	8
after setthreadidentity(2):	2
```

#### `setthreadidentity`

Aliases: `setidentity`, `setthreadcontext`

Changes the current thread's identity, which decides which members it may touch.

```lua
setthreadidentity(identity: number)
```

#### `checkcaller`

True when the code that called you is executor code rather than a game script.

```lua
checkcaller() -> boolean
```

- False only when the current task belongs to a game script.

Example:

```lua
print("called from executor code:", checkcaller())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
called from executor code:	true
```

#### `getcallingscript`

Aliases: `getcaller`

The script object behind the current thread, if any.

```lua
getcallingscript() -> Instance?
```

#### `isparallel`

True while a task is running desynchronized (parallel Luau).

#### `getfflag`

Aliases: `setfflag`

Read and write engine fast flags. Bounded to 512 entries.

```lua
getfflag(name) -> value? · setfflag(name, value) -> true
```

- Prefixes like FFlag, DFInt and FString are stripped from names.
- Up to 512 distinct flags; strings up to 4,096 bytes.
- Stored per VM; the engine doesn't read them back.

Example:

```lua
setfflag("DocsExampleFlag", "true")
print(getfflag("DocsExampleFlag"))
print("prefixes are ignored:", getfflag("FFlagDocsExampleFlag"))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
true
prefixes are ignored:	true
```

#### `gethui`

A hidden container for your UI that game scripts don't enumerate.

```lua
gethui() -> Instance
```

- The session's CoreGui.

Example:

```lua
local ui = gethui()
print(ui.ClassName, ui:GetFullName())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
CoreGui	CoreGui
```

#### `getfpscap`

Aliases: `setfpscap`

The client's frame-rate cap.

```lua
setfpscap(fps: number) · getfpscap() -> number
```

- 0 is uncapped; clamped to 10,000. Reports 60 until you set one.

Example:

```lua
print("cap:", getfpscap())
setfpscap(144)
print("after setfpscap(144):", getfpscap())
setfpscap(60)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
cap:	60
after setfpscap(144):	144
```

#### `isrbxactive`

Aliases: `isgameactive`, `iswindowactive`

Whether the client window has focus (true unless told otherwise).

```lua
isrbxactive() -> boolean
```

- True unless a Focus input event says otherwise.

#### `setclipboard`

Aliases: `toclipboard`, `setrbxclipboard`, `getclipboard`

The session clipboard.

```lua
setclipboard(text: string)
```

- Up to 128 KiB.

#### `messagebox`

No dialog in a headless client: the text goes to the console and it returns 1.

```lua
messagebox(text, caption?, flags?) -> 1
```

- No dialog: writes "[caption] text" to the console.

Example:

```lua
print("returned", messagebox("Saved.", "Rove", 0))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
[Rove] Saved.
returned	1
```

### Closures & hooking

Load code, wrap functions and replace them in place.

#### `loadstring`

Compiles a Luau source string into a function, with the official Luau compiler.

```lua
loadstring(source: string, chunkname = "=(loadstring)") -> (function?, error?)
```

- Inherits the caller's environment.
- Source up to 100 MiB.

Example:

```lua
local add = loadstring("local a, b = ... return a + b")
print(add(2, 3))

local nothing, message = loadstring("return +")
print(nothing, message)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
5
nil	syntax error: 1: Expected identifier when parsing expression, got '+'
```

#### `loadfile`

Aliases: `dofile`

Load or run a file from the workspace folder.

```lua
loadfile(path) -> (function?, error?) · dofile(path, ...) -> ...
```

#### `hookfunction`

Aliases: `replaceclosure`

Replaces a function everywhere it's referenced and returns a callable copy of the original.

```lua
hookfunction(target: function, hook: function) -> function
```

- Modifies target in place: C targets are re-routed; Luau targets either take the hook's body or forward to it.
- Returns a callable copy of the original.
- Errors "inactive prototypes cannot be hooked" for getprotos results.

Example:

```lua
local function damage(amount)
  return amount
end

local original
original = hookfunction(damage, function(amount)
  return original(amount) * 2
end)

print("damage(10) is now", damage(10))
print("the original still gives", original(10))
restorefunction(damage)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
damage(10) is now	20
the original still gives	10
```

#### `restorefunction`

Undoes a hookfunction.

```lua
restorefunction(f: function)
```

- Errors "function has not been hooked".

Example:

```lua
local function mood()
  return "original"
end

hookfunction(mood, function()
  return "hooked"
end)
print(mood())

restorefunction(mood)
print(mood())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
hooked
original
```

#### `hookmetamethod`

Hooks a metamethod (__index, __namecall, __newindex …) on an object's metatable.

```lua
hookmetamethod(object, name: string, hook: function) -> function?
```

- Lifts read-only on the metatable for the change and restores it.
- For userdata __namecall with no field yet, returns a generated forwarder.

Example:

```lua
local part = Instance.new("Part")
part.Name = "Secret"

local original
original = hookmetamethod(game, "__index", function(self, key)
  if self == part and key == "Name" then
    return "nothing to see"
  end
  return original(self, key)
end)

print(part.Name)
hookmetamethod(game, "__index", original)
print(part.Name)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
nothing to see
Secret
```

#### `newcclosure`

Wraps a Luau function so it reports as a C closure.

```lua
newcclosure(f: function, debugName = "newcclosure") -> function
```

- C functions are returned unchanged. The wrapper can yield.

Example:

```lua
local function plain()
  return "still works"
end

local wrapped = newcclosure(plain)
print(iscclosure(plain), iscclosure(wrapped), wrapped())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
false	true	still works
```

#### `clonefunction`

Aliases: `clonefunc`

A new function with the same behaviour and upvalues.

```lua
clonefunction(f: function) -> function
```

- Luau functions keep their environment and executor mark.

Example:

```lua
local function original()
  return "same behaviour"
end

local copy = clonefunction(original)
print("a different function:", copy ~= original)
print(copy())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
a different function:	true
same behaviour
```

#### `iscclosure`

True for C functions (including newcclosure wrappers).

Example:

```lua
print(iscclosure(print), iscclosure(function() end))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
true	false
```

#### `islclosure`

True for Luau functions.

Example:

```lua
print(islclosure(print), islclosure(function() end))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
false	true
```

#### `isexecutorclosure`

Aliases: `checkclosure`, `isourclosure`

True when the function came from the executor rather than the game.

Example:

```lua
print("a function this script made:", isexecutorclosure(function() end))
print("the game's print:", isexecutorclosure(print))
print("an executor function:", isexecutorclosure(getgenv))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
a function this script made:	true
the game's print:	false
an executor function:	true
```

#### `isnewcclosure`

True for functions made by newcclosure.

#### `getscriptclosure`

Aliases: `getscriptfunction`

The main function of a script, without running it.

```lua
getscriptclosure(script) -> function?
```

- A fresh clone each call; nil when the code isn't available.

### Metatables & namecalls

Reach past __metatable locks and read the method being called.

#### `getrawmetatable`

An object's metatable, ignoring __metatable.

```lua
getrawmetatable(value) -> table? · setrawmetatable(value, mt?) -> value
```

Example:

```lua
local mt = getrawmetatable(game)
print(type(mt), "with __index:", mt.__index ~= nil)
print("getmetatable would have given:", getmetatable(game))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
table	with __index:	true
getmetatable would have given:	false
```

#### `setrawmetatable`

Sets a metatable, ignoring __metatable.

#### `getnamecallmethod`

Aliases: `get_namecall_method`, `getnamecall`, `get_namecall`

Inside a __namecall hook: the method name being called.

```lua
getnamecallmethod() -> string?
```

- nil outside a __namecall.

Example:

```lua
local original
original = hookmetamethod(game, "__namecall", function(self, ...)
  if self == workspace and getnamecallmethod() == "GetChildren" then
    print("caught workspace:" .. getnamecallmethod() .. "()")
  end
  return original(self, ...)
end)

workspace:GetChildren()
hookmetamethod(game, "__namecall", original)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
caught workspace:GetChildren()
```

#### `setreadonly`

Freezes or unfreezes a table.

```lua
setreadonly(t: table, readonly: boolean)
```

Example:

```lua
local settings = table.freeze({ volume = 5 })
print("frozen:", isreadonly(settings))

setreadonly(settings, false)
settings.volume = 11
print("volume is now", settings.volume)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
frozen:	true
volume is now	11
```

#### `isreadonly`

Whether a table is frozen.

#### `makereadonly`

Aliases: `make_readonly`

Freezes a table.

#### `makewriteable`

Aliases: `make_writeable`

Unfreezes a table.

### Functions, stacks & the GC

Look inside functions and threads. Also available on the debug library.

#### `getconstants`

Aliases: `getconstant`

Constants of a Luau function (numbers, strings, imports).

```lua
getconstants(f | level) -> {any}
```

- Import-cache slots come back as nil holes.

Example:

```lua
local function greet(name)
  return "hello, " .. name .. "!"
end

for index, constant in getconstants(greet) do
  print(index, constant)
end
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1	hello,
2	!
```

#### `setconstant`

Replaces one constant.

Example:

```lua
local function greet()
  return "hello"
end

setconstant(greet, 1, "goodbye")
print(greet())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
goodbye
```

#### `getupvalues`

Aliases: `getupvalue`, `getupvals`, `getupval`

A function's upvalues.

```lua
getupvalues(f) -> {any} · getupvalue(f, i)
```

Example:

```lua
local lives = 3
local function hurt()
  lives -= 1
  return lives
end

hurt()
print("upvalue 1 is", getupvalue(hurt, 1))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
upvalue 1 is	2
```

#### `setupvalue`

Aliases: `setupvalues`, `setupval`, `setupvals`

Replaces upvalues.

Example:

```lua
local lives = 3
local function hurt()
  lives -= 1
  return lives
end

setupvalue(hurt, 1, 100)
print("after setupvalue:", hurt())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
after setupvalue:	99
```

#### `getprotos`

Aliases: `getproto`

Functions defined inside a function (prototypes), optionally as live closures.

```lua
getprotos(f) -> {function} · getproto(f, i, active?)
```

- getprotos returns inactive closures; calling one errors "inactive prototype cannot be called". getproto(f, i, true) gives live ones.

Example:

```lua
local function outer()
  local function inner()
    return "from the inner function"
  end
  return inner
end

print(#getprotos(outer), "function defined inside outer")
print(getproto(outer, 1, true)[1]())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1	function defined inside outer
from the inner function
```

#### `getstack`

Aliases: `setstack`

Read or write locals at a stack level.

```lua
getstack(level >= 1, index?) -> any
```

- Every raw register, temporaries included. Needs an interpreted (non-native) frame.

#### `getinfo`

Aliases: `getfuncinfo`, `getfunctioninfo`

Source, line, name, arity and upvalue counts for a function or level.

```lua
getinfo(f | level) -> table?
```

- Fields: what, source, short_src, name, linedefined, lastlinedefined, currentline, nups, numparams, is_vararg, func.
- One argument only (no option string).

Example:

```lua
local function example(a, b, ...) end

local info = getinfo(example)
print(info.name, info.what)
print("parameters:", info.numparams, " vararg:", info.is_vararg, " defined on line", info.linedefined)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
example	Lua
parameters:	2	 vararg:	1	 defined on line	1
```

#### `getfunctionhash`

A stable hash of a function's bytecode.

```lua
getfunctionhash(f) -> string
```

- 96 hex characters (SHA-384).

Example:

```lua
local a = function() return 1 end
local b = function() return 1 end
local c = function() return 2 end

print(#getfunctionhash(a), "hex characters")
print("same code, same hash:", getfunctionhash(a) == getfunctionhash(b))
print("different code:", getfunctionhash(a) == getfunctionhash(c))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
96	hex characters
same code, same hash:	true
different code:	false
```

#### `getcallstack`

The current call stack.

#### `isvalidlevel`

Aliases: `validlevel`

Whether a stack level exists.

#### `getreg`

Aliases: `getregistry`

The Lua registry.

#### `getgc`

Every function (and optionally table) the garbage collector can reach.

```lua
getgc(includeTables?: boolean) -> {any}
```

- Runs a full collection first. Functions and userdata always; tables only when asked. Executor closures are included.

Example:

```lua
local marker = function() return "find me" end

local found = 0
for _, value in getgc() do
  if value == marker then
    found += 1
  end
end
print("found our own function in the heap:", found == 1)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
found our own function in the heap:	true
```

#### `filtergc`

getgc with filters (by name, constants, upvalues, hash, keys …).

```lua
filtergc(kind: "function" | "table", options?, returnOne?: boolean)
```

- Function options: Name (exact), Constants, Upvalues (all must be present), Hash (from getfunctionhash), IgnoreExecutor (default true).
- Table options: Keys, Values, KeyValuePairs (raw equality), Metatable (identity).
- returnOne gives the first match or nil.

Example:

```lua
local function docsNeedle()
  return "needle-constant"
end

local hit = filtergc("function", { Name = "docsNeedle", IgnoreExecutor = false }, true)
print("found by name:", hit == docsNeedle)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
found by name:	true
```

#### `getallthreads`

Aliases: `getthreads`

Every live coroutine.

#### `getcurrentthread`

The running coroutine.

#### `getscriptfromthread`

The script a thread belongs to.

#### `dumpstring`

Bytecode of a source string.

```lua
dumpstring(source: string | script) -> string
```

- Source strings up to 128 KiB, compiled at debug level 2.

Example:

```lua
local bytecode = dumpstring("return 1 + 1")
print(#bytecode, "bytes of Luau bytecode, version", string.byte(bytecode, 1))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
41	bytes of Luau bytecode, version	13
```

### Scripts

The game's scripts, their bytecode and their environments.

#### `getscripts`

Every script instance in the game.

```lua
getscripts() -> {Instance}
```

- Script, LocalScript and ModuleScript, excluding CoreGui and CorePackages.

Example:

```lua
print(#getscripts(), "scripts in this world")
print(#getrunningscripts(), "running,", #getloadedmodules(), "modules required")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
0	scripts in this world
0	running,	0	modules required
```

#### `getrunningscripts`

Scripts that are currently running.

```lua
getrunningscripts() -> {Instance}
```

- Active scripts, modules being loaded, and script-owned threads.

#### `getloadedmodules`

ModuleScripts that have been required.

```lua
getloadedmodules() -> {ModuleScript}
```

#### `getscriptbytecode`

Aliases: `dumpstring`

A script's Luau bytecode.

```lua
getscriptbytecode(script) -> string?
```

#### `getscripthash`

SHA-384 of a script's bytecode, as hex.

```lua
getscripthash(script) -> string
```

- SHA-384 hex. Raises (rather than returning nil) when the code isn't available.

#### `decompile`

Turns a script back into readable Luau (uses the bundled decompiler).

```lua
decompile(script: Instance) -> string
```

- Uses the pinned Tovek decompiler, checksum-verified before it runs.
- Bytecode up to 512 KiB (versions 4–14), 10 s, output up to 4 MiB; output is compile-checked.
- Takes a script, not a function.

#### `getsenv`

A running script's environment.

```lua
getsenv(script: Instance) -> table?
```

- nil when the script runs in an Actor VM.
- Errors "script has no instantiated environment" if it never ran.

### Instances & properties

Everything in the DataModel, including what scripts normally can't see.

#### `getinstances`

Every instance, including ones not parented to the game. Doesn't expand stored records.

```lua
getinstances() -> {Instance} · getnilinstances()
```

- Reads the compact stored records; untouched instances aren't expanded.

Example:

```lua
local orphan = Instance.new("Folder")
orphan.Name = "NotInTheGame"

print(#getinstances(), "instances in total")

local found = false
for _, instance in getnilinstances() do
  if instance == orphan then
    found = true
  end
end
print("the parentless folder is in getnilinstances:", found)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
79	instances in total
the parentless folder is in getnilinstances:	true
```

#### `getnilinstances`

Instances whose Parent is nil.

#### `getinstancelist`

Aliases: `getinstancecache`

The raw instance list.

#### `cloneref`

Aliases: `clonereference`

A second reference to the same instance (not ==, but the same object).

```lua
cloneref(instance) -> Instance
```

- A new wrapper for the same instance.

Example:

```lua
local original = workspace
local clone = cloneref(workspace)

print("== says they differ:", original ~= clone)
print("compareinstances knows better:", compareinstances(original, clone))
print(clone.Name, clone.ClassName)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
== says they differ:	true
compareinstances knows better:	true
Workspace	Workspace
```

#### `compareinstances`

Whether two references point at the same instance.

```lua
compareinstances(a, b) -> boolean
```

#### `gethiddenproperty`

Aliases: `sethiddenproperty`

Read or write non-scriptable properties.

```lua
gethiddenproperty(instance, name) -> (value, isHidden) · sethiddenproperty(instance, name, value) -> isHidden
```

- Tags, NetworkOwnerV3, DefinesCapabilities and isPlayerScript are read-only.
- FallenPartsDestroyHeight is clamped to ±1e9, RootPriority to −128…127.

Example:

```lua
local fire = Instance.new("Fire")
print(gethiddenproperty(fire, "size_xml"))

sethiddenproperty(fire, "size_xml", 12)
print("fire.Size is now", fire.Size)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
5	true
fire.Size is now	12
```

#### `gethiddenproperties`

Aliases: `getproperties`

Every property of an instance, visible and hidden.

```lua
getproperties(instance) -> {[string]: any}
```

#### `isscriptable`

Aliases: `setscriptable`

Whether scripts can read a property, and making them able to.

```lua
isscriptable(instance, name) -> boolean? · setscriptable(instance, name, on) -> boolean?
```

Example:

```lua
local fire = Instance.new("Fire")
print("size_xml:", isscriptable(fire, "size_xml"), " Size:", isscriptable(fire, "Size"))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
size_xml:	false	 Size:	true
```

#### `saveinstance`

Aliases: `saveplace`

Writes the game (or one instance) as a Roblox XML .rbxlx/.rbxmx file.

```lua
saveinstance(target?, options?) -> string?
```

- Roblox XML v4 (.rbxlx / .rbxmx) with deterministic RBX… referents.
- Options include FilePath, Decompile, RemovePlayerCharacters, NilInstances and ReturnString.
- Writes into the workspace and respects its quota.

Example:

```lua
local model = Instance.new("Model")
model.Name = "Saved"
Instance.new("Part").Parent = model

local xml = saveinstance(model, { ReturnString = true })
print(#xml, "bytes of Roblox XML")
print(xml:sub(1, 46))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
3534	bytes of Roblox XML
<roblox xmlns:xmime="http://www.w3.org/2005/05
```

#### `GetObjects`

Loads an .rbxm/.rbxmx (from a file or getcustomasset URI) back into instances.

```lua
game:GetObjects(uri) -> {Instance}
```

- Accepts rbxasset://workspace/… URIs from getcustomasset.

#### `isnetworkowner`

Aliases: `getnetworkowner`

Whether this client simulates a part's assembly.

```lua
isnetworkowner(part) -> boolean
```

- Decided from NetworkOwnerV3 and the session's peer data.

Example:

```lua
local part = Instance.new("Part")
part.Parent = workspace
print("this client simulates the part it made:", isnetworkowner(part))
part:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
this client simulates the part it made:	true
```

#### `getsimulationradius`

Aliases: `getsimradius`

The local player's simulation radius.

```lua
getsimulationradius() -> number
```

- LocalPlayer.SimulationRadius, default 1000.

Example:

```lua
print(getsimulationradius())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1000
```

#### `setsimulationradius`

Aliases: `setsimradius`

Sets it (math.huge is clamped to 1e9).

```lua
setsimulationradius(radius, max?)
```

- math.huge becomes 1e9; also raises MaximumSimulationRadius.

### Signals & interaction

Fire events and touch the world as if a player did.

#### `getconnections`

The connections on a signal: call, disable, enable or disconnect each one.

```lua
getconnections(signal) -> {Connection}
```

- Newest first. Includes connections from Actor VMs.
- Each has Connected, Enabled (writable), LuaConnection, Function, Thread and Fire, Defer, Enable, Disable, Disconnect.

Example:

```lua
local event = Instance.new("BindableEvent")
event.Event:Connect(function(text)
  print("the handler got:", text)
end)

local connection = getconnections(event.Event)[1]
print("enabled:", connection.Enabled)
connection:Fire("a direct call")

connection:Disable()
event:Fire("nobody hears this")
task.wait()
print("disabled, so that Fire reached no one")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
enabled:	true
the handler got:	a direct call
disabled, so that Fire reached no one
```

#### `firesignal`

Calls a signal's handlers with your arguments.

```lua
firesignal(signal, ...)
```

- Queues each enabled handler as a new task and resumes waiters.

Example:

```lua
local part = Instance.new("Part")
part.Touched:Connect(function(hit)
  print("Touched fired with", hit.Name)
end)

firesignal(part.Touched, workspace.MemoryProbe)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
Touched fired with	MemoryProbe
```

#### `replicatesignal`

Fires a signal the way the client would replicate it to the server.

```lua
replicatesignal(signal, ...)
```

- Sends the event to the server. Arguments must match the signature the server sent.
- Up to 64 queued rows, 256 KiB in total.

#### `cansignalreplicate`

Whether a signal replicates.

#### `getcallbackvalue`

Aliases: `getcallbackfunction`, `getcallbackmember`, `getcallbackthread`

Read a callback property: BindableFunction.OnInvoke or RemoteFunction.OnClientInvoke.

#### `setcallbackvalue`

Aliases: `setcallbackfunction`, `setcallbackmember`, `setcallbackthread`

Replace one.

#### `fireclickdetector`

Clicks a ClickDetector (MouseClick, RightMouseClick, hover).

```lua
fireclickdetector(detector, distance?, event = "MouseClick")
```

- Events: MouseClick, RightMouseClick, MouseHoverEnter, MouseHoverLeave.

Example:

```lua
local part = Instance.new("Part")
part.Parent = workspace
local detector = Instance.new("ClickDetector")
detector.Parent = part

detector.MouseClick:Connect(function(player)
  print("clicked by", player.Name)
end)

fireclickdetector(detector)
task.wait()
part:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
clicked by	FixturePlayer
```

#### `fireproximityprompt`

Triggers a ProximityPrompt, skipping its hold time.

```lua
fireproximityprompt(prompt, holdDuration?, skip?)
```

- Waits HoldDuration unless skipped (needs a yieldable task). Fires the ProximityPromptService events too.

Example:

```lua
local part = Instance.new("Part")
part.Parent = workspace
local prompt = Instance.new("ProximityPrompt")
prompt.HoldDuration = 5
prompt.Parent = part

prompt.Triggered:Connect(function(player)
  print("triggered by", player.Name, "without the 5 second hold")
end)

fireproximityprompt(prompt, 0, true)
task.wait()
part:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
triggered by	FixturePlayer	without the 5 second hold
```

#### `firetouchinterest`

Aliases: `firetouchtransmitter`

Starts or ends a touch between two parts (Touched / TouchEnded).

```lua
firetouchinterest(part, other, state: 0 | 1 | boolean)
```

- 0 or true begins the touch, 1 or false ends it.

Example:

```lua
local pad = Instance.new("Part")
pad.Parent = workspace
pad.Touched:Connect(function(hit)
  print("touch began:", hit.Name)
end)
pad.TouchEnded:Connect(function(hit)
  print("touch ended:", hit.Name)
end)

local root = game.Players.LocalPlayer.Character.HumanoidRootPart
firetouchinterest(pad, root, 0)
task.wait()
firetouchinterest(pad, root, 1)
task.wait()
pad:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
touch began:	HumanoidRootPart
touch ended:	HumanoidRootPart
```

### Input

Synthetic keyboard and mouse, delivered through UserInputService and the PlayerMouse.

#### `keypress`

Aliases: `keyrelease`

Press or release a key by virtual-key code.

```lua
keypress(key) · keyrelease(key)
```

- key can be a KeyCode, its name, or a Windows virtual-key number.

Example:

```lua
local UserInputService = game:GetService("UserInputService")
local connection = UserInputService.InputBegan:Connect(function(input)
  print("InputBegan:", input.KeyCode.Name)
end)

keypress(Enum.KeyCode.E)
task.wait()
print("E is held:", iskeydown(Enum.KeyCode.E))
keyrelease(Enum.KeyCode.E)
connection:Disconnect()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
InputBegan:	E
E is held:	true
```

#### `iskeydown`

Whether a key is held.

#### `mouse1click`

Aliases: `mouse1press`, `mouse1release`

Left button.

```lua
mouse1click()
```

- Also activates a ProximityPrompt or ClickDetector under the cursor.

#### `mouse2click`

Aliases: `mouse2press`, `mouse2release`

Right button.

#### `mousemoveabs`

Aliases: `mousemoverel`

Move the cursor (absolute or relative). Clicks hit-test the 3D world and GUI under it.

```lua
mousemoveabs(x, y) · mousemoverel(dx, dy)
```

- Synthetic: drives UserInputService and the PlayerMouse, nothing reaches the OS.

Example:

```lua
local mouse = game.Players.LocalPlayer:GetMouse()
mousemoveabs(320, 240)
task.wait()
print("the PlayerMouse is at", mouse.X, mouse.Y)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
the PlayerMouse is at	320	240
```

#### `mousescroll`

Scroll wheel.

### Files

An in-memory workspace for each Luau VM, with a quota. Paths are relative; executable and archive extensions are refused.

#### `readfile`

Aliases: `readfilechunk`

Read a whole file, or a byte range of it.

```lua
readfile(path) -> string · readfilechunk(path, offset, length ≤ 65536)
```

#### `writefile`

Aliases: `appendfile`

Write or append.

```lua
writefile(path, data) · appendfile(path, data)
```

Example:

```lua
writefile("notes.txt", "first line\n")
appendfile("notes.txt", "second line\n")

print(readfile("notes.txt"))
print("exists:", isfile("notes.txt"), " size:", getfileinfo("notes.txt"), "bytes")
delfile("notes.txt")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
first line
second line
exists:	true	 size:	23	bytes
```

#### `isfile`

Aliases: `isfolder`

Checks.

#### `makefolder`

Aliases: `delfolder`, `delfile`

Create and delete.

#### `listfiles`

A folder's contents.

```lua
listfiles(path = "") -> {string}
```

Example:

```lua
makefolder("configs")
writefile("configs/aim.json", "{}")
writefile("configs/esp.json", "{}")

for _, path in listfiles("configs") do
  print(path)
end

delfolder("configs")
print("folder still there:", isfolder("configs"))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
configs/aim.json
configs/esp.json
folder still there:	false
```

#### `getfileinfo`

Size and timestamps.

```lua
getfileinfo(path) -> number
```

- The size in bytes.

#### `getcustomasset`

Aliases: `getcustomassetdata`

Turns a workspace file into an asset URI the engine can load.

```lua
getcustomasset(path) -> string
```

- Returns rbxasset://workspace/…, usable by Drawing images, Sounds and GetObjects.

Example:

```lua
writefile("icon.png", "pretend these are pixels")
print(getcustomasset("icon.png"))
delfile("icon.png")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
rbxasset://workspace/icon.png
```

#### `setworkspacequota`

Limits on file size and total workspace size.

```lua
setworkspacequota(fileBytes, totalBytes)
```

- Defaults: 100 MiB per file, 256 MiB in total, 512 entries.

### Console

A separate output window. Headless, so it goes to the client's log.

#### `rconsoleprint`

Aliases: `consoleprint`, `printconsole`, `rprintconsole`

Print.

```lua
rconsoleprint(...)
```

- Up to 128 KiB of console text; clear it to keep printing.

#### `rconsoleinfo`

Aliases: `rconsolewarn`, `rconsoleerr`, `rconsoleerror`, `consoleinfo`, `consolewarn`, `consoleerror`

Print with a level.

#### `rconsoleclear`

Aliases: `consoleclear`

Clear.

#### `rconsolesettitle`

Aliases: `rconsolename`, `consolesettitle`

Title.

#### `rconsolecreate`

Aliases: `rconsoledestroy`, `rconsoleshow`, `rconsolehide`, `rconsolereset`, `consolecreate`, `consoledestroy`, `consolehide`, `takeconsole`

Open, close, show and hide.

#### `rconsoleinput`

Aliases: `rconsoleinputsubmit`, `consoleinput`

Read a line of input.

```lua
rconsoleinput() -> string
```

- Yields until the host answers.

### Network

HTTP and WebSockets from the client.

#### `request`

Aliases: `http_request`

Any HTTP request: Url, Method, Headers, Body. Returns StatusCode, Headers, Body.

```lua
request({ Url, Method?, Headers?, Cookies?, Body? }) -> { StatusCode, StatusMessage, Success, Headers, Body }
```

- Yields. 20 s timeout, 3 redirects, 16 MiB response.
- Non-2xx answers are returned, not raised.

Example:

```lua
local response = request({ Url = "https://rove.wtf/robots.txt", Method = "GET" })
print(response.StatusCode, response.Success)
print(response.Body)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
200	true
User-agent: *
Allow: /
Sitemap: https://rove.wtf/sitemap.xml
```

#### `HttpGet`

Aliases: `httpget`

GET a URL and return the body (also game:HttpGet).

```lua
game:HttpGet(url) -> string
```

- Raises on non-2xx.

Example:

```lua
print(game:HttpGet("https://rove.wtf/robots.txt"))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
User-agent: *
Allow: /
Sitemap: https://rove.wtf/sitemap.xml
```

#### `HttpPost`

Aliases: `httppost`

POST (also game:HttpPost).

```lua
game:HttpPost(url, data, contentType?, compress?, headers?) -> string
```

#### `WebSocket.connect`

Open a WebSocket: Send, Close, OnMessage, OnClose.

```lua
WebSocket.connect(url) -> socket
```

- ws:// or wss://; up to 16 sockets, 128 KiB per message.
- socket:Send(data, binary?), socket:Close(), socket.OnMessage, socket.OnClose.

### Encoding & compression

Plus the crypt library below.

#### `base64_encode`

Aliases: `base64encode`, `base64.encode`

Base64.

Example:

```lua
local encoded = base64_encode("rove")
print(encoded, "->", base64_decode(encoded))
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
cm92ZQ==	->	rove
```

#### `base64_decode`

Aliases: `base64decode`, `base64.decode`

Base64.

#### `jsonencode`

Aliases: `jsondecode`

JSON (same rules as HttpService).

Example:

```lua
local text = jsonencode({ name = "rove", tests = 86 })
print(text)
print(jsondecode(text).tests)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
{"name":"rove","tests":86}
86
```

#### `lz4compress`

Aliases: `lz4decompress`

LZ4 block compression.

```lua
lz4compress(data) · lz4decompress(data, size?)
```

- Raw LZ4 blocks, 256 KiB each way.

Example:

```lua
local data = string.rep("replication ", 200)
local packed = lz4compress(data)

print(#data, "bytes ->", #packed)
print("round trip:", lz4decompress(packed, #data) == data)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
2400	bytes ->	31
round trip:	true
```

#### `zstdcompress`

Aliases: `zstddecompress`

Zstandard, the same codec Roblox uses on the wire.

```lua
zstdcompress(data) -> string · zstddecompress(data) -> string
```

- 256 KiB in; up to 32 MiB out.

Example:

```lua
local data = string.rep("replication ", 200)
local packed = zstdcompress(data)

print(#data, "bytes ->", #packed)
print("round trip:", zstddecompress(packed) == data)
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
2400	bytes ->	29
round trip:	true
```

#### `hmac`

HMAC over a hash algorithm.

### Teleports

Code that runs again after the client teleports.

#### `queue_on_teleport`

Aliases: `queueonteleport`, `queueontp`

Queue source to run in the next place.

```lua
queue_on_teleport(source: string)
```

- Compile-checked. Up to 16 entries, 128 KiB each.

Example:

```lua
queue_on_teleport('print("hello from the next place")')
print(#getteleportqueue(), "script queued")

clear_teleport_queue()
print(#getteleportqueue(), "after clearing")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
1	script queued
0	after clearing
```

#### `clear_teleport_queue`

Aliases: `clearteleportqueue`, `clear_queue_on_teleport`, `clearqueueonteleport`, `cleartpqueue`

Empty the queue.

#### `getteleportqueue`

What's queued.

### Actors & parallel Luau

Each Actor runs in its own Luau VM; these reach across them.

#### `getactors`

Every Actor in the game.

```lua
getactors() -> {Actor}
```

Example:

```lua
print(#getactors(), "Actors in this world")
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
0	Actors in this world
```

#### `run_on_actor`

Runs a chunk inside an Actor's VM, with the world synced both ways.

```lua
run_on_actor(actor, source: string, ...) -> ...
```

- Returns values only if the chunk finishes in its first 50 ms slice.

#### `create_comm_channel`

Aliases: `get_comm_channel`

A BindableEvent bridge between your VM and Actor VMs (up to 256 channels).

```lua
create_comm_channel() -> (id, BindableEvent) · get_comm_channel(id)
```

- Up to 256 channels.

### Physics

Rove simulates locally owned assemblies; these drive the solver directly.

#### `stepphysics`

Advances local physics by dt (also Workspace:StepPhysics).

```lua
stepphysics(dt, parts?)
```

- dt up to 2 s in at most 120 substeps, up to 4,096 parts.

Example:

```lua
local part = Instance.new("Part")
part.Position = Vector3.new(0, 100, 0)
part.Parent = workspace

stepphysics(0.5)
print(string.format("after half a second: y = %.2f", part.Position.Y))
part:Destroy()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
after half a second: y = 74.66
```

#### `setphysicsenabled`

Aliases: `isphysicsenabled`

Turns local simulation on or off.

```lua
setphysicsenabled(on: boolean) · isphysicsenabled()
```

Example:

```lua
print("simulating on its own:", isphysicsenabled())
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
simulating on its own:	false
```

### Drawing

2D overlay objects: Line, Text, Image, Circle, Square, Quad, Triangle.

#### `Drawing.new`

Creates a drawing object. Set Visible, Color, Position … and call Remove when done.

```lua
Drawing.new("Line" | "Square" | "Circle" | "Text" | "Image" | "Triangle" | "Quad")
```

- Up to 512 objects. Common: Visible, ZIndex, Transparency, Color.
- Drawing.ToSVG(width, height) renders the scene to SVG.

Example:

```lua
local line = Drawing.new("Line")
line.From = Vector2.new(0, 0)
line.To = Vector2.new(100, 50)
line.Color = Color3.fromRGB(188, 160, 255)
line.Visible = true

print("a render object:", isrenderobj(line))
print(Drawing.ToSVG(100, 50))
line:Remove()
```

Output, recorded from a real Rove client (rove 1.00 · 29 Nov 2026):

```text
a render object:	true
<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50"><line x1="0" y1="0" x2="100" y2="50" opacity="1" stroke="rgb(188,160,255)" stroke-width="1" fill="none"/></svg>
```

#### `Drawing.Fonts`

UI, System, Plex and Monospace.

#### `isrenderobj`

Whether a value is a Drawing object.

#### `getrenderproperty`

Aliases: `setrenderproperty`

Read or write a drawing's property by name.

#### `cleardrawcache`

Removes every drawing.

## Libraries

- **crypt** (Hashing, encryption and encoding): base64encode, base64decode, encrypt, decrypt, generatebytes, generatekey, hash, hmac, pbkdf2, derive, hex_encode, hex_decode
- **cache** (The instance reference cache): invalidate, iscached, replace, cloneref, compareinstances, cached
- **debug** (Luau's debug library, plus executor additions): getconstant, getconstants, setconstant, getupvalue, getupvalues, setupvalue, setupvalues, getproto, getprotos, getstack, setstack, getinfo, getfuncinfo, getfunctionhash, getcallstack, setcallstack, getregistry, getmetatable, setmetatable, getrawmetatable, setrawmetatable, isvalidlevel, setmemorycategory, resetmemorycategory, profilebegin, profileend, traceback, info
- **Drawing** (2D overlay): new, Fonts, ToSVG
- **WebSocket** (Also websocket / ws): connect, Connect
- **http** (Same as the globals): request, HttpGet, HttpPost
- **base64**: encode, decode

## Notes that apply everywhere

- **Yielding.** HTTP, WebSocket, `fireproximityprompt` (with a hold) and `rconsoleinput` wait for an answer, so call them from a task (`task.spawn`) or a script, not from inside a metamethod.
- **Files.** Every Luau VM has its own in-memory workspace. Nothing is written to your disk, and files don't outlive the client. Paths are relative and can't escape the workspace.
- **Input.** Keyboard and mouse functions drive Rove's own input system (`UserInputService`, the `PlayerMouse`, click detectors and prompts under the cursor). Nothing reaches the operating system.
- **Identity.** Threads start at identity 8.
- **Limits.** Every buffer, queue and size has a limit, and hitting one raises a clear error instead of growing without bound. The limits are listed on each function.


---

# sUNC

> Rove's live sUNC score, what the test suite measures and how Rove's API maps onto it.
> Rove documentation: https://docs.rove.wtf/sunc

sUNC is the community test suite for executor APIs. It runs a set of tests inside the executor: does `hookfunction` really replace a function everywhere, does `getconnections` return working connection objects, does `cloneref` return a distinct reference to the same instance. It reports how many pass. A test checks behaviour, not just that a name exists.

Live score at build time: **96.51%**, 83 of 86 tests (sUNC 2.1.5, executor rove 1.00, tested 2026-11-19). Full report: https://r.sunc.su/Nf07BOkppQ. Current score as JSON: https://rove.wtf/api/sunc

## What it covers

The tests are grouped the same way the [executor API](https://docs.rove.wtf/executor) is:

| Area | Examples it checks |
|---|---|
| Closures | `hookfunction`, `newcclosure`, `iscclosure`, `clonefunction`, `checkcaller` |
| Metatables | `getrawmetatable`, `hookmetamethod`, `getnamecallmethod`, `setreadonly` |
| Debug | `getconstants`, `getupvalues`, `getprotos`, `getstack`, `getinfo` |
| Environment | `getgenv`, `getrenv`, `getsenv`, `getgc`, `filtergc` |
| Instances | `getinstances`, `getnilinstances`, `cloneref`, `gethiddenproperty`, `fireclickdetector` |
| Signals | `getconnections`, `firesignal`, `replicatesignal` |
| Scripts | `getscriptbytecode`, `getscripthash`, `decompile`, `getrunningscripts` |
| Files | `writefile`, `readfile`, `listfiles`, `getcustomasset` |
| Crypt | `crypt.encrypt`, `crypt.hash`, base64, `lz4` |
| Drawing | `Drawing.new`, render properties, `cleardrawcache` |
| WebSocket | `WebSocket.connect` and its events |

## How Rove gets there

Rove's executor functions are real implementations, not stubs that return plausible values:

- **Closure functions work inside the Luau VM.** They're written in C++ next to it: `hookfunction` re-routes or rewrites the target in place, so every existing reference sees the hook.
- **The VM is the official one.** It's the same Luau as Roblox's (bytecode versions 13–14), so introspection like `getconstants` and `getprotos` sees real bytecode.
- **Instance functions reach every instance.** They read Rove's world store directly, including instances no script has touched yet.
- **Signals are real objects.** `getconnections` returns connections you can disable, fire and disconnect, including ones held by Actor VMs.

A score is a snapshot of one run on one version, and a test can fail for an edge case while the function works for everyday use. The live report linked above lists each test.

## Running it yourself

Load the sUNC script in any Rove client from **Execute**. It prints its progress and a report link at the end. It needs `loadstring` and `HttpGet`, which Rove provides.


---

# Performance & memory

> Measured memory and replication numbers from live games, and the techniques that keep a client small.
> Rove documentation: https://docs.rove.wtf/performance

A Roblox client spends most of its memory on rendering. Rove has none, so what's left is the world, the scripts and the VM, and Rove keeps those compact. These numbers are from real sessions in public games.

| Game | Instances replicated | Resident memory |
|---|---|---|
| Grow a Garden | 109,886 | 38 MB |
| Blox Fruits | 94,526 | 44 MB |
| Phantom Forces | 92,613 | 48 MB |
| Steal An Egg | 61,740 | 46 MB |
| Adopt Me! | 43,399 | 48 MB |
| Murder Mystery 2 | 34,228 | 52 MB |
| Dandy's World | 30,271 | 47 MB |
| DOORS | 24,767 | 51 MB |
| Classic Crossroads | 5,575 | 41 MB |

The biggest world here is the smallest in memory: size on the wire isn't size in RAM.

Lightweight mode, measured November 2026. RAM is resident memory once the world has loaded; joins peak higher while the initial data is decoded.

## Where the memory goes

- **Records, not objects.** A replicated instance is a compact record: interned class name, name and parent, plus a 40-byte packed property block with 53 binary value types. It only becomes a full object when a script touches it. Hierarchy walks, `FindFirstChild`, `CollectionService` tags and spatial queries read records directly, without expanding them.
- **Shared strings.** Class names, property names and parents are interned. A part named after its class stores no name at all.
- **Defaults are shared.** `Instance.new` objects point at their class's default values instead of copying them; only changed properties take space.
- **Far-part eviction.** In lightweight mode, every 250 ms, pristine parts and decorations more than 384 studs from the character fold back into records, 2,048 per pass.
- **Lazy enums.** The ~660 enum types and 5,000+ items are materialized only when a script uses one, per VM.
- **Returning memory.** Between batches the allocator (mimalloc) gives fully unused pages back to the system, so memory goes down after a spike instead of staying at the peak.

## Startup

Idle, a world of 100,000 parts holds steady at about 52 MB, 483 bytes per instance, with no startup spike. A local smoke run of 20 engine checks finishes in 65 ms at 16 MB peak. The [startup memory note](https://docs.rove.wtf/notes/startup-memory) has the full measurements for each change.

## How many clients

On the web app, each visitor runs up to 3 clients and the server runs up to 20 at once. A sandbox client takes about 26 MB, and a client in a large game 35–80 MB, so 20 fit in a few gigabytes. On your own machine, CPU (decoding during joins, scripts and physics) usually runs out before memory does.

## Tests

The suite is 1,952 tests across the crates (1,628 in the client), with zero compiler warnings. Live behaviour is checked in real sessions in Crossroads, Murder Mystery 2, Adopt Me!, Phantom Forces and others.


---

# Troubleshooting

> What Rove's error messages mean and what to do about them.
> Rove documentation: https://docs.rove.wtf/errors

Paste the message you're seeing and this page narrows to the rows that match. Ids and numbers in your message don't have to match; the words do.

(Interactive on the web page: paste an error message and the tables below narrow to the matching rows.)

## Signing in

| Message | Meaning | Fix |
|---|---|---|
| That doesn't look like a .ROBLOSECURITY cookie | The pasted text isn't a cookie value | Copy the whole value, starting with `_|WARNING:` |
| Roblox says this sign-in has expired | Roblox answered 401 | Sign in to roblox.com again and copy the new cookie |
| Roblox requires an account challenge | Roblox wants a captcha or 2-step check first | Open roblox.com in a browser with that account and complete it |
| Roblox is rate limiting; try again in a moment | Too many requests from your network | Wait a minute |

## Joining

| Message | Meaning | Fix |
|---|---|---|
| Queued for a slot in this server · check N | Status `22`: the server is full and you're in line | Wait, or pick another server |
| Still queued for that server after 3 minutes | The queue didn't move | Join any server instead of that one |
| Roblox is rate limiting joins; retrying | Status `13` | Rove retries every 6 s; stagger big batches |
| That server is full | Status `6` | Pick another server |
| Roblox rejected this join: … | Roblox's own reason (private place, banned, age rating …) | Read the reason; Rove can't change it |
| Place is not verified playable | The place isn't public or doesn't exist | Check the ID |
| `bytecode-range-negotiation-unavailable` | The server didn't accept Rove's script capability | Usually a Roblox-side change; update Rove |
| `connection-timeout` · `connection-failed` | No QUIC connection within 20 s | Network or firewall blocking UDP |
| `public-trust-asset-unavailable` | Roblox's public script-signing keys weren't found next to the client | Run the client from a full Rove install, not a copied binary |
| `public-trust-provenance-mismatch` | Those key files are the wrong size or hash | Reinstall them |

## While playing

| Message | Meaning |
|---|---|
| `server_kick` | The server kicked the client; the kick message says why |
| `connection_lost` · `disconnection_notification` | The server closed the session |
| `protocol_mismatch` | The server's protocol is newer than Rove's |
| `placeid_verification_failed` | The server didn't accept the place ID check |
| Luau engine stopped: … | The client's script engine hit a fatal error; the rest of the message says which |
| Rejoining in N s (attempt k of 3) | Auto-rejoin after a disconnect |
| Stopped rejoining: 3 disconnects within 10 minutes | Auto-rejoin gave up; something keeps closing the session |

## Scripts

| Message | Meaning |
|---|---|
| Luau is waiting for the live world | The client hasn't finished joining; the script runs when it has |
| The script is empty · Scripts are limited to 1 MiB | As it says |
| network await requires a managed scheduler thread | An HTTP or WebSocket call from somewhere that can't yield; wrap it in `task.spawn` |
| file does not exist · path escapes the VM workspace | Workspace paths are relative and stay inside the workspace |
| … exceeds … limit | You hit one of the [executor limits](https://docs.rove.wtf/executor); the message names it |

## Web app

| Message | Meaning |
|---|---|
| Rove on the web runs up to 3 clients per visitor | Stop one first |
| Every Rove server slot is busy right now | All 20 server slots are in use; try again shortly |
| Too many open Rove tabs from your network | Close a tab; each tab is a session |


---

# Engine notes

---

# Actor movement commands

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/actor-movement

Actor movement commands now join the root movement queue after their local
mutation journal is merged. This covers Move, MoveTo, Jump, ChangeState,
SetStateEnabled, PivotTo, AssemblyLinearVelocity, WalkSpeed, Gravity, and
cancellation from WalkToPoint/WalkToPart edits. The existing predictor
still determines which commands and states it implements and checks received
ownership before moving a character.

The root assigns one increasing sequence across root and Actor commands. Actor
order follows the existing scheduler's rotating visit order; commands within an
Actor keep their captured order. Each forwarded row retains actor_origin and
actor_sequence for diagnostics. Its mutation_cursor maps to the corresponding
committed root-journal boundary, including commands with no property mutation.

Replaying an Actor property journal suppresses newly generated movement commands.
The captured command is forwarded once instead. The suppression guard is scoped
and is removed even when a merge fails. This prevents replayed Jump and velocity
setters from duplicating commands or changing their original order.

When a journal row conflicts, commands after that row are rejected conservatively;
commands captured before the conflict can still be forwarded. A failed merge
rejects that Actor batch's captured commands. Rejections appear in the Actor
status's movement_forwarding report. Commands retain captured camera, jump and
velocity parameters rather than reconstructing them from later world state.

Before each Actor advances, its movement allowance is set to the root queue's
remaining capacity. The shared limit is 256 commands per response. A full queue
raises an error in the Actor's original method call, where pcall can catch it.
Jump, velocity and pivot preflight this limit before changing properties. An
Actor receives a fresh allowance on its next turn. This avoids a persistent
backlog and bounds both queue storage and merge tracing; tracing is allocated
only for Actor journals that include movement commands.

The VM owner and receive-thread queues each retain at most 512 commands. Each
physics step drains at most 256, leaving any tail for the next step. Transfers
check destination capacity before draining the VM queue, so temporary saturation
keeps accepted commands in order instead of removing them before an overflow
error. This is bounded buffering, not unlimited throughput: a producer that
continues filling the VM owner's 512-command queue still gets an explicit queue
limit error. Commands are not coalesced, because intermediate jumps and state
changes can affect later commands.

Tests run the official Luau VM against compact shared fixtures. Coverage includes
multiple Actors mixed with root commands, ordered single delivery, local physics
and feedback back into an Actor, pivot/jump replay, queue exhaustion and recovery,
mutation conflicts, suppression cleanup after errors, a 400-command prediction
burst and a 600-command transfer through a saturated queue. The existing authority
checks, static-AABB solver and supported state subset remain unchanged. There is
no fresh live-server, native Roblox, Windows, or peak-RAM result.


---

# Actor reads after received updates

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/actor-received-properties

Actor synchronization previously merged old script overrides back on top of the
root world after a received update had removed them. The root could report a new
position, color, or health while an Actor still read the old value, including
inside its property-change callback.

Synchronization now prepares notifications against the old Actor state, clears
overrides touched by accepted received property actions, and adopts the root's
committed world before publishing callbacks. Root and Actor invalidation share
the same rules for public wire aliases, BasePart frame aliases, Attachment pose
aliases, and Humanoid state feedback. Name and Parent overrides are also cleared
when those properties are received.

Only receipts newer than the Actor's received sequence and no newer than the
committed root sequence are eligible. A local mutation journal is not a received
update. Unrelated local overrides survive; subsequent script writes remain
possible; retrying an old receipt cannot discard those newer writes. Rejected
transactions never enter the accepted-receipt path.

The refresh scans hierarchy headers rather than expanding every shared record.
Invalidation only accesses nodes that already have materialized local overrides.
There is no additional persistent per-instance revision map or receipt queue.

Regression coverage includes root-authored and Actor-authored overrides,
callback reads, identical wire values, stale retries, rejected batches, names,
parents, Attachment transforms, and the compact shared-world projection path.
A separate 1,000-part test checks that synchronization leaves untouched received
records unmaterialized. This is a structural allocation check, not a live RSS
benchmark. Offline Luau tests do not establish fresh server acceptance or Windows
execution.


---

# animation loading

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/animation-loading

`Animator:LoadAnimation` now requests the asset through a Rust worker. A track can
start before loading finishes: Length becomes available when the decoded clip is
installed, then normal timeline, marker and pose playback takes over.

Supported inputs are binary RBXM and XML RBXMX KeyframeSequence files, including
gzip-wrapped data. The decoder runs in process; no Python or decoder subprocess
is involved. CurveAnimation and facial/retargeting playback remain unfinished.

## local files

Set AnimationId to `rbxasset://animations/two-keyframes.rbxmx`. The loader resolves
it under `--content-root`, `ROBLOX_CONTENT_DIR`, or the discovered Roblox content
directory. Paths cannot escape that directory. Offline commands do not use saved
account cookies or download remote assets.

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/animation-assets-smoke.luau --content-root tests/fixtures --json
```

This checks asynchronous loading, clip metadata, Motor6D/Bone playback, part
movement, clip reuse and stopping through the packaged executable.

## editable clips

`AnimationClipProvider:GetAnimationClipAsync` and
`KeyframeSequenceProvider:GetKeyframeSequenceAsync` use the same loader. Each call
returns its own detached KeyframeSequence tree, including Keyframes, nested
Poses and markers. No Animator is needed. The results keep easing, weights,
AuthoredHipHeight, NumberPose facial data and exact binary AnimationRigData fields.
Facial and retargeting data can be inspected and registered again; it is not yet
evaluated during playback.

Use `GetKeyframes`, `GetPoses`, `GetSubPoses` and `GetMarkers` to inspect direct
children. Their Add/Remove methods perform normal parenting and fire the usual
hierarchy events. Remove detaches the object without destroying it.
`RegisterAnimationClip` creates a local `hash://` preview ID; the active preview
registration methods still work. Editing a retrieved tree does not change the
cached asset or another caller's result.

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/animation-providers-smoke.luau --content-root tests/fixtures --json
```

Provider calls yield and report errors through `pcall`. Each VM permits 32 pending
results. Construction shares the compact clip data and creates at most 128 nodes
per frame, within a 256 KiB effect budget. Results are limited to 65,536 nodes and
the world's existing instance capacity. Requests expire after 60 seconds;
cancellation and failure remove partial trees over subsequent frames.
Actor-created trees replay their initialized nodes through the shared world.
`GetDescendants` builds a temporary hierarchy index for linear traversal,
preserving breadth-first sibling order and excluding destroyed nodes. Large
downloaded clips can be inspected without repeated full-world scans.
CurveAnimation retrieval, inventory paging and clip evaluators remain unfinished.

## live sessions

`rove join --script ...` gives the animation worker the same authenticated HTTP
session used for the join. `rbxassetid://123` and Roblox `/asset?id=123` URLs are
normalized to one asset request. The worker calls Roblox's asset-delivery API,
then reads the returned HTTPS content URL without forwarding the account cookie.
Only Roblox's content-delivery host and rbxcdn hosts are accepted, including on
redirects. Account/asset permissions still apply; a challenge or failed request
becomes a loading error, not a replacement clip.

Root and Actor VMs share the worker and download cache. Completion is routed to
the requesting VM generation, so a late reply cannot initialize a recreated
Actor. Manually supplied `animation_responses` still work and take precedence
over a delayed automatic completion.

## limits and errors

There is one loading thread, at most 128 cached/pending assets and 256 pending
requesters. Input is limited to 4 MiB, including gzip expansion. Existing binary
container limits also apply, including 65,536 instances. Default pose weights and
easing values are omitted from the decoded JSON without changing their meaning.
Serialized decoded results share an 8 MiB cache;
one in-flight result can temporarily add another 8 MiB. Decoder DOMs, request
objects and per-VM compiled clips are additional memory, not covered by that
serialized-cache limit. The worker applies backpressure when completed results
fill the cache. A frame receives up to four completions and normally 2 MiB of
results; one larger result is allowed by itself. Downloads have finite timeouts
and runtime shutdown does not wait on an in-flight request.

`animation_load_errors` records a reference and a stable error code. A failed
asset stops its waiting tracks; replaying one reports the failure. A malformed
or unsupported clip fails only its own completion, leaving the session and other
animations running. Signed delivery URLs, cookies and response bodies are not
included in these errors.

For an explicitly authorized remote asset check, set `ROVE_ANIMATION_COOKIE_FILE`
to the private account file and `ROVE_ANIMATION_ASSET_ID` to an accessible clip ID,
then run the ignored `authorized_asset_delivery_decodes_a_real_clip` integration
test. The normal suite uses authored local files and requires no account.


---

# animation poses

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/animation-poses

AnimationTrack now samples decoded KeyframeSequence poses and drives Motor6D and
Bone transforms in Rust. It interpolates translation and rotation, resolves joints
by the connected part names, and blends tracks per joint by priority and weight.
Unused weight blends toward the neutral transform. A high-priority track only
overrides channels it actually contains.

Sampling runs after PreAnimation and before PreSimulation. Motor targets move
connected parts after PreSimulation; Bone transformed frames include their animated
ancestors. The rig root and C0/C1 offsets stay fixed. Seeking, zero speed, reverse
playback, loops and fades all use the existing track timeline and marker events.
Stopping releases the last owned pose without repeatedly overwriting later script
edits. Renaming or rewiring a rig is picked up on the next evaluation.

One evaluation validates and commits the target batch before firing property
callbacks. Actor commands check the received sequence, target transforms, names
and topology, then solve against the root world's current position. A stale batch
is rejected and its speculative Actor poses are restored. Deferred failures appear
in `animation_pose_errors` or `joint_pose_errors`.

## try it locally

Local preview registration works through:

- `AnimationClipProvider:RegisterActiveAnimationClip(sequence)`
- `KeyframeSequenceProvider:RegisterActiveKeyframeSequence(sequence)`
- `KeyframeSequenceProvider:RegisterKeyframeSequence(sequence)`

Pass a KeyframeSequence built with Keyframe and Pose instances. The returned
`active://rove-...` or `hash://rove-...` ID snapshots the sequence inside that VM.
Set Animation.AnimationId to that ID, then use Animator:LoadAnimation and Play.
Registering identical contents reuses the cached clip; changing the sequence and
registering again creates a separate clip. These IDs do not upload anything and
are not portable to another VM or Roblox Studio.

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/animation-poses-smoke.luau --json
```

The script performs 18 checks through the official Luau VM, including registration,
blending, frame order, actual part movement and Bone world transforms. Host-supplied
`animation_responses` can also provide the existing version-1 decoded clip format.
The Rust client now loads animation assets automatically; see
[animation loading](https://docs.rove.wtf/notes/animation-loading.md) for local content and authenticated live sessions.

## limits

This implements body pose channels in KeyframeSequence clips. CurveAnimation,
NumberPose facial channels, AnimationRigData retargeting, AnimationConstraint
simulation and server acceptance remain unfinished. Local registration rejects
unsupported child types. External decoded metadata is retained but those extra
channels are not evaluated. Multiple Animators targeting the same joint are not a
native-parity guarantee.

Sparse channels hold their first/last samples outside their own keyed interval.
Constant holds until the next key; Linear, Elastic, Bounce, legacy Cubic and CubicV2
are available. The legacy cubic direction reversal is represented explicitly.
Exact easing curves, multi-rotation blending and rig matching have not been
differentially measured in Studio; passing local tests does not establish that
parity. Relevant contracts: [Animator](https://roblox.github.io/avatar-evolution/api/class/Animator),
[AnimationPriority](https://create.roblox.com/docs/reference/engine/enums/AnimationPriority),
[Pose](https://create.roblox.com/docs/reference/engine/classes/Pose) and
[local registration](https://create.roblox.com/docs/reference/engine/classes/KeyframeSequenceProvider).

The clip cache is charged against a 16 MiB input budget and stores numeric channels
without retaining duplicate JSON poses. Limits are 128 assets, 256 tracks, 65,536
pose samples per clip, 4,096 targets per frame, and 65,536 channel/binding evaluations
per frame. Existing mutation, task and VM budgets still apply. Repeated identical
evaluation failures are coalesced; error output is capped at 128 rows.


---

# Assembly angular conversions

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/assembly-inertia

The Rust host implements `BasePart:AngularAccelerationToTorque(acceleration, angularVelocity?)`
and `BasePart:TorqueToAngularAcceleration(torque, angularVelocity?)`.
The calculation follows the [BasePart API](https://create.roblox.com/docs/reference/engine/classes/BasePart#AngularAccelerationToTorque):
`torque = I * acceleration + angularVelocity × (I * angularVelocity)`.
The inverse subtracts the gyroscopic term and solves the positive-definite tensor.
Omitted angular velocity is zero; it does not implicitly read assembly velocity.

The current rigid graph determines the assembly and root. Massless members other
than the root contribute no inertia. Each included part uses the current mass
resolution, including received observations and material dependency freshness.
Primitive geometry supplies the center and covariance: blocks, balls, cylinders,
wedges, and corner wedges. Rotated local tensors and the parallel-axis theorem
combine them about the assembly's mass-weighted center. Wedges retain off-diagonal
terms. Balls use their smallest dimension; cylinders use the smaller transverse
dimension, consistent with this runtime's primitive mass rules.

Anchored assemblies and parts without a Workspace physics container return an
infinite torque vector or zero angular acceleration. Destroyed receivers, invalid
arguments, unknown mass or geometry, and nonfinite results are errors. Mesh and
union inertia are not inferred from a bounding box or render mesh. WorldModel
physics behavior and exact native edge-case agreement remain unverified.

Queries read the current world each time. They do not set properties, apply a
force, enqueue outgoing movement, or retain tensor caches. Accumulation stores one
member's tensor at a time, with a maximum of 4096 members. Existing graph traversal
also applies its own limits. Online centered accumulation avoids cancellation
from subtracting large world-origin moments; inverse solves use a scaled Cholesky
factorization. This is not a measured peak-RAM claim.

Verification uses synthetic received updates and authored Luau scripts in the
official VM. Fresh live-server behavior, native Roblox comparisons, Windows
execution, mesh inertia, and full rigid-body simulation remain separate work.


---

# Assembly grounding

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/grounded

`BasePart:IsGrounded()` now queries the current assembly anchoring state in the
Rust Luau host. An anchored part returns true; an unanchored part returns true
when its active rigid assembly contains an anchored member. Contact with a floor
does not count as grounding. This follows the
[BasePart API definition](https://create.roblox.com/docs/reference/engine/classes/BasePart#IsGrounded).

The method reuses the existing rigid-joint graph, including its enabled-joint and
Workspace/WorldModel rules. Local changes and received updates are visible to
subsequent queries, including queries inside Actor VMs. Missing anchoring or
unresolved required joint data produces an unavailable-state error instead of a
fabricated false result. This adds no new joint kinds or physics simulation.

Regression coverage includes anchored chains, disabled and destroyed joints,
separate world roots, floor contact, incomplete snapshots, invalid receivers,
Actor updates, and shared received storage. A storage test checks that querying
an assembly leaves 1,000 unrelated shared parts unmaterialized and emits no
script-authored mutations.

These are offline macOS tests using the official Luau VM. They do not establish
fresh live-server behavior, Windows execution, exact native assembly splitting,
or a measured memory reduction.


---

# attachment and bone transforms

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/attachment-transforms

The Rust host computes Attachment coordinates from the current world, including
ancestor attachments, bones, parts, models and cameras. Folders do not interrupt
the transform chain. A part uses its CFrame, independently of PivotOffset.

Implemented bindings:

- CFrame, Position, Orientation, Rotation, Axis and SecondaryAxis.
- WorldCFrame, WorldPosition, WorldOrientation, WorldRotation, WorldAxis and
  WorldSecondaryAxis. WorldRotation is read-only.
- GetAxis, SetAxis, GetSecondaryAxis, SetSecondaryAxis and GetConstraints.
- Bone.Transform, TransformedCFrame and TransformedWorldCFrame. The transformed
  properties are read-only; reference frames remain separate from bone poses.

Axis writes normalize and reproject the perpendicular axis. Position writes
preserve orientation. World writes convert through the current parent frame.
Each write validates the whole pose and mutation budget before committing it.
Actor world writes also check their ancestor pose when replayed on the root VM,
including changes made by physics feedback.

Property signals follow local writes, received updates, ancestor movement,
reparenting, model pivots, scaling and Bone.Transform changes. Only observed
properties retain notification baselines; the per-VM limit is 4,096 watched
properties. A Changed listener observes all transform properties of its receiver.
Disconnected and destroyed observers are removed on refresh. Ordinary scheduler
and connection limits also apply.

Received component updates retain a canonical received pose on affected nodes;
this is necessary because successive axis projections depend on earlier poses.
Clones materialize the current local pose without retaining receipt history.
Partial snapshots keep unknown rotations unknown. World operations require the
ancestor data they use; unavailable poses or constraint references produce errors.

This adds transform bindings and constraint lookup. It does not add an Animator,
mesh skinning, a constraint solver or proof of live server replication.

## verification

```sh
cargo test --locked --manifest-path rust-client/Cargo.toml --test attachment_transforms
cargo test --locked --manifest-path rust-client/Cargo.toml attachment_tests
rove run --snapshot tests/fixtures/world_snapshot.json --script examples/attachment-transforms-smoke.luau --json
```

Windows CI runs the same Rust tests and the 18-check script inside the release
package. The tests use analytic transforms and real Luau execution; they do not
claim a live Roblox or visual rendering test.

References: [Attachment](https://create.roblox.com/docs/reference/engine/classes/Attachment)
and [Bone](https://create.roblox.com/docs/reference/engine/classes/Bone).


---

# Attribute notifications

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/attribute-notifications

Instances expose `AttributeChanged` alongside `GetAttributeChangedSignal(name)`.
The general signal supplies the changed name; the specific signal supplies no
arguments. These signatures follow the [Roblox attribute reference](https://create.roblox.com/docs/scripting/attributes).

Received single-key updates and full attribute snapshots now plan notifications
in receipt order. A value changing from 0 to 8 and back to 0 generates both
changes. Equivalent consecutive values, stale retries, and rejected transactions
generate no extra notifications. A known nil remains distinct from unavailable
attribute data. Receiving one known key does not claim the whole map is known.

The root VM and Actor VMs share the same notification planner. Actor frame sync
carries received attribute changes before the root's local journal, preserving
received changes and local round trips even when the final value matches the
Actor's previous snapshot. Local `SetAttribute` continues to use its existing
validation and signals; the planner supplies notifications to receiving VMs.

Only touched attribute maps are copied for comparison, with no instance property
snapshot for a single-key attribute update. Unrelated creates are not copied.
Ordinary movement receipts skip this planner. A shared-world fixture checks that
one attribute update materializes only its target record among 1,000 parts.
This is an allocation assertion, not a peak RAM benchmark.

Command-loop tests use the official Luau VM and cover root and Actor callbacks,
local and received round trips, full snapshot removal, waiting coroutines,
unknown state, known nil, retries, and rollback. No fresh server session or
Windows execution is established by these offline tests. Callbacks are deferred
and read the committed state; attribute events do not carry historical values.
Scalar property-change batching is covered separately in
[property notifications](https://docs.rove.wtf/notes/property-notifications.md).


---

# batch movement and joint queries

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/bulk-move

`WorldRoot:BulkMoveTo` now runs in Rust. It validates both arrays, expands each
registered rigid component once, then commits the entire pose before callbacks.
Welded partners retain their current offsets. Ordinary BasePart CFrame assignment
uses the same transaction for parts in a Workspace or WorldModel.

The shared graph supplies `GetConnectedParts`, `GetJoints`, `GetRootPart`,
`AssemblyRootPart`, joint `Active`, and assembly mass calculations. It supports
Weld, Snap, ManualWeld, Motor, Motor6D and WeldConstraint rigid edges. Attachment
constraints appear in joint queries without becoming rigid edges. Registration
checks containers, endpoints, Enabled, alignment modes and actuator reference
attachments. JointsService registers JointInstances with Workspace endpoints.

`FireAllEvents` is the default. `FireCFrameChanged` suppresses Position,
Orientation and Rotation notifications while all fields still update. Attachment
world signals continue to follow the pose. An unchanged batch is silent. Received
CFrames clear stale local transform aliases and refresh derived notifications.
Joint Active and assembly-root signals track topology and priority changes; only
observed properties retain baselines (4,096 per VM).

Actor batches are replayed as one command. A fingerprint checks the received
sequence, current poses and incident graph before applying the command. A stale
batch leaves all root parts untouched and discards its stale Actor poses. Invalid
input, unknown required poses and exhausted mutation budgets also reject the
entire batch. Arrays must be dense, with at most 4,096 requests and 4,096 expanded
parts; the runtime's existing journal, response and scheduler limits still apply.

## current boundaries

This is local engine behavior, not proof of server-authoritative movement.
[Joint poses](https://docs.rove.wtf/notes/joint-poses.md) now handle C0/C1 edits, joint activation, deferred
Motor6D targets and Position/angle offset rebasing. Dynamic constraint forces
and animation sampling remain separate work.

Conflicting targets in one rigid component use the last requested endpoint.
Duplicate/cyclic joints, anchored-island selection and equal root priorities use
stable world order. These deterministic policies preserve the older host's
behavior; they have not been measured against Studio. Detached batch targets are
accepted. The local WorldModel container has the same query behavior as Workspace.

Documented constructor defaults are supplied for VectorForce/Torque RelativeTo,
LinearVelocity RelativeTo and alignment Mode. AngularVelocity RelativeTo still
requires explicit assignment when absent. Received missing modes, endpoints and
rotations remain unavailable rather than receiving local constructor defaults.

## run it

```sh
cargo test --locked --manifest-path rust-client/Cargo.toml --test bulk_move
cargo test --locked --manifest-path rust-client/Cargo.toml --lib bulk_move_tests
rove run --snapshot tests/fixtures/world_snapshot.json --script examples/bulk-move-smoke.luau --json
```

Windows CI runs the Rust regressions and the same 20-check script in the release
package, using the official Luau VM. The tests exercise local runtime behavior;
they do not establish live Roblox acceptance or native Studio physics parity.

API references: [WorldRoot](https://create.roblox.com/docs/reference/engine/classes/WorldRoot),
[BasePart](https://create.roblox.com/docs/reference/engine/classes/BasePart),
[JointInstance](https://create.roblox.com/docs/reference/engine/classes/JointInstance),
[VectorForce](https://create.roblox.com/docs/reference/engine/classes/VectorForce),
[Torque](https://create.roblox.com/docs/reference/engine/classes/Torque),
[LinearVelocity](https://create.roblox.com/docs/reference/engine/classes/LinearVelocity),
[AlignPosition](https://create.roblox.com/docs/reference/engine/classes/AlignPosition) and
[AlignOrientation](https://create.roblox.com/docs/reference/engine/classes/AlignOrientation).


---

# camera projection

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/camera-projection

The Rust host implements `WorldToViewportPoint`, `WorldToScreenPoint`,
`ViewportPointToRay` and `ScreenPointToRay` on Camera and ViewportCamera.
These use the current position, rotation, vertical field of view and ViewStretch.
Projection returns a Vector3 with forward depth and an on-screen boolean.
The boolean tests the device-safe viewport; it does not test occlusion.

```lua
local camera = workspace.CurrentCamera
local pixel, visible = camera:WorldToViewportPoint(worldPosition)
local ray = camera:ViewportPointToRay(pixel.X, pixel.Y)
```

Viewport coordinates start at the device-safe origin. Screen coordinates
also account for core UI insets. Ray directions are unit vectors; origins
start on the camera's near plane, with optional depth measured along the ray.
Rotated and translated cameras use the full CFrame. Local writes to CFrame
and its CoordinateFrame alias update both before callbacks run.

## host display and lens state

A snapshot or delta can carry `display` metadata:

```json
{"display":{"size":[800,600],"device_insets":[0,0,0,0],"core_insets":[0,36,0,0]}}
```

Sizes are finite and at most 32768 pixels per axis. Insets are left, top,
right, bottom; core insets must contain device insets. Invalid display
metadata rejects the entire delta before its world actions run. The older
`viewport` receipt with `device_safe_insets` and `gui_inset` is normalized into
the same display used by GUI layout. A zero-area surface leaves the camera's
last usable projection intact.

Only Workspace.CurrentCamera receives the current viewport. Inactive cameras
keep their last dimensions, while new and cloned cameras start at 1 by 1.
ViewportSize is read-only. Vertical, Diagonal and MaxAxis FieldOfViewMode
preserve their selected angle during aspect-ratio changes, within the 1..120
vertical FOV limit. DiagonalFieldOfView and MaxAxisFieldOfView setters update
the other lens angles together. Explicitly received FOV values remain
authoritative when a receipt also changes the viewport.

Actor VMs receive viewport and lens changes, and script-authored pose/lens
edits merge as atomic revision-checked batches. Display-derived changes do
not generate outbound game writes. Storage is numerical surface metadata for
previously active cameras; no per-part cache or duplicate scene is added.
Destroyed camera entries are pruned on refresh. Existing world, VM and
mutation limits still apply; this is not a total-process RAM guarantee.

## limits and verification

Received cameras need actual lens, ViewStretch, near-plane and pose metadata
for the operations that use them. Missing received values stay unavailable.
This implements perspective geometry, not rendering, VR transforms, automatic
camera lifecycle, occlusion queries, or the orthographic camera beta. An
explicit orthographic projection returns an error.
Non-unit ViewStretch is supported for Vertical and MaxAxis modes, preserving
the pinned axis. Its combination with Diagonal mode remains an explicit
unsupported operation pending native differential verification.

```sh
cargo test --locked --manifest-path rust-client/Cargo.toml --test camera_projection
cargo test --locked --manifest-path rust-client/Cargo.toml --lib camera::tests
rove run --snapshot tests/fixtures/camera_projection_snapshot.json --script examples/camera-projection-smoke.luau --json
```

Tests use the official Luau VM, analytic perspective fixtures, rotated-ray
round trips, received deltas, invalid-update rollback, resize signals, lens
modes, aliases and Actor merges. Windows CI also executes the 16-check script
from the release package. These are local compatibility checks, not live
Roblox rendering or server-acceptance measurements.

References: [Camera](https://create.roblox.com/docs/reference/engine/classes/Camera),
[FieldOfViewMode](https://create.roblox.com/docs/reference/engine/enums/FieldOfViewMode).


---

# CollectionService membership

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/collection-membership

`GetInstanceAddedSignal(tag)` and `GetInstanceRemovedSignal(tag)` now follow
known tagged instances entering and leaving the DataModel, including a tagged
child whose ancestor moves. Moving between two parents already inside the
DataModel produces neither notification. Destruction, `ClearAllChildren()`,
and Debris cleanup notify subscribers once for each affected tagged instance.
This follows the [CollectionService reference](https://create.roblox.com/docs/reference/engine/classes/CollectionService).

Received tag snapshots, `set_tags`, creates, parent changes, and removals use an
ordered notification plan prepared against the old world. The plan is published
only after the received transaction validates. Duplicate or stale receipts and
rejected transactions publish nothing. Detached tagged instances produce no
membership notifications until they enter the DataModel.

The plan carries only tag strings, IDs, and changed parent links. It does not
retain a second world index. Property-only movement bypasses the tag scan, and
ancestry checks read received headers without allocating property wrappers.
Actor VMs receive the ordered receipt through their existing frame sync, before
local mutations from that frame, rather than performing a second world copy.

Tests cover local writes, received batches, rollback, stale updates, destruction,
Actor-to-root and root-to-Actor changes, and a root callback destroying a newly
received tagged part. A shared-record test checks that 1,000 unrelated records
stay unmaterialized; this is not a process RAM benchmark.

These are authored offline fixtures running the official Luau VM. They do not
establish fresh server acceptance or Windows execution. The runtime still uses
deferred signal delivery. Unknown received tag state stays unavailable rather
than being reported as an invented empty tag set. Global `TagAdded`/`TagRemoved`
and the newer Collection query API are outside this change.

The destruction regression also exposed a separate Actor merge bug: a waiter
completed inside its VM, but its attribute write was rejected as a false revision
conflict. Scalar property, attribute, and tag journal rows now carry their result
revision privately. Replay translates revisions only after accepting the write
that produced them, so later writes in that batch follow the accepted root
version. The final accepted node revision is carried back to the fork for its
next frame. A competing root write still fails the original fence. Internal
revision fields are stripped from session output.

Actor replay also handles a local instance created and destroyed within the same
frame. The final source tombstone is accepted for replay only when a later
destroy row identifies that instance with its matching final revision. Creation
and intervening scalar writes still undergo namespace, class, ownership, and
root revision checks. This preserves both tag notifications for a short-lived
instance; a destroyed source without the matching later destroy is rejected.


---

# Default property values for Instance.new objects

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/property-defaults

When a script creates an object with `Instance.new` and reads a property it never
set, Roblox answers the class default (`TextLabel.TextColor3` is 27, 42, 53, a
`ParticleEmitter` emits white, `UICorner.CornerRadius` is 8 px). Rove used to
throw `property '...' unavailable in snapshot` for most of these.

`rust-client/src/rust_host/instance_new_defaults.rs` is a sorted table of
`(class, property, value)` with the value in Rove's tagged JSON. It holds 3,164
defaults for 331 creatable classes, generated from the community
`rbx_reflection_database` (rbx-dom), which records what Roblox itself produces
for a new instance. It is static data: no memory is used until a lookup.

## Where it applies

Only as the last step of a script's property read (`world.rs`,
`default_for_unavailable`), and only for objects created on the client.
Everything Rove already answers keeps its own value, including Rove's own
defaults such as animation priority. A missing value on an object the server
sent still errors, because it means the server didn't send it.

## Regenerating

    cd rust-client/tools/defaults-gen
    cargo run --offline --release > ../../src/rust_host/instance_new_defaults.rs

Bump the pinned `rbx_reflection_database` version in `tools/defaults-gen/Cargo.toml`
for a newer Roblox release. Notes on the conversion:

- Colour channels are written as exact multiples of 1/255 when that's what they
  are, so a default equals `Color3.fromRGB(...)`.
- Infinity (Roblox's "no limit", e.g. `LineForce.MaxForce`) is written as
  `{"$number":"inf"}`.
- Derived properties the database doesn't store are filled in:
  `UICorner.CornerRadius` (from the per-corner radii) and `BrickColor` for
  parts (Medium stone grey).


---

# editable animation curves

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/animation-curves

The Rust host implements FloatCurve, RotationCurve, Vector3Curve and
EulerRotationCurve, plus the mutable FloatCurveKey datatype. The official Luau VM
runs the scripts; curve storage and sampling stay in Rust.

FloatCurve and RotationCurve support GetKeys, GetKeyAtIndex,
GetKeyIndicesAtTime, InsertKey, RemoveKeyAtIndex, SetKeys and GetValueAtTime.
Length reports the number of keys. Input and returned keys are independent
copies. SetKeys sorts keys by time and keeps the first input at each duplicate
time; InsertKey replaces an existing key at the same time. Invalid edits leave
the existing curve intact.

Scalar samples support Constant, Linear and cubic Hermite segments. Cubic
tangents are slopes scaled by the segment duration; an unassigned tangent is
zero. Sampling outside the key range returns the nearest endpoint. Empty scalar
curves return nil. Rotation curves ignore translation, follow the shortest
rotation arc, and return identity when empty. Their cubic mode evaluates a
Hermite parameter before spherical interpolation.

Vector3Curve and EulerRotationCurve expose X(), Y() and Z(). Each finds the first
FloatCurve child with that axis name, or creates one. Sampling does not create
children. Vector samples and GetAnglesAtTime return tables whose missing channels
are nil. GetRotationAtTime treats missing angles as zero and composes radians
using RotationOrder; all six orders are implemented.

Cloning shares immutable key storage until an edit replaces it. Actor changes
carry a fingerprint of the curve they edited, so stale edits cannot overwrite a
newer root change. Clone creation records preserve the keys at clone time, and
Length notifications run after the new keys are committed.

Limits: 16,384 keys per curve, 8 MiB of accounted curve storage per world, and the
existing 1 MiB / 4,096-row mutation journal boundary. Inputs must be finite and
fit a float. Oversized or malformed changes fail before replacing stored keys.

This implements editable local curves and their sampling APIs. It does not yet
decode received ValuesAndTimes binary payloads or drive AnimationTracks from
CurveAnimation assets. Missing received key data stays unavailable; SetKeys can
explicitly replace it. Native Studio differential checks, including nonzero
rotation tangents and duplicate-key edge cases, remain to be measured.

Run `examples/animation-curves-smoke.luau` with the normal offline snapshot to
exercise the packaged executable.

API references: [FloatCurve](https://create.roblox.com/docs/reference/engine/classes/FloatCurve),
[RotationCurve](https://create.roblox.com/docs/reference/engine/classes/RotationCurve),
[Vector3Curve](https://create.roblox.com/docs/reference/engine/classes/Vector3Curve),
[EulerRotationCurve](https://create.roblox.com/docs/reference/engine/classes/EulerRotationCurve),
[FloatCurveKey](https://create.roblox.com/docs/reference/engine/datatypes/FloatCurveKey).


---

# Explicit character root transforms

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/root-transforms

Assigning CFrame on the current local character's root now emits the same
bounded PivotTo command used by a character Model:PivotTo. The ordinary local
pose transaction still runs, including connected rigid-part updates. A full
command queue or invalid root transform fails before that transaction changes
the world. Supported root frames require finite coordinates below one billion
in magnitude and a complete, right-handed orthonormal rotation.

Calling PivotTo on the root BasePart also forwards its resulting root frame.
The command uses the actual CFrame after accounting for PivotOffset, rather
than incorrectly treating the requested pivot as the part's origin.

Workspace:BulkMoveTo now forwards one command for the final root pose if its
resolved rigid-component writes include the current character root. This also
handles a CFrame assignment on a welded member that indirectly moves the root.
The existing last-endpoint-wins rule resolves conflicting requests within a
component before the root command is prepared. Unrelated parts remain local;
they never become character movement commands.

Root lookup happens once for the batch, followed by a scan of the already-bounded
prepared writes. Root coordinates and movement capacity are checked before any
part in the batch changes. A full queue therefore cannot leave unrelated parts
moved while rejecting the root. Batches with no root change need no movement
capacity, and a complete no-op emits no root command. Existing event modes and
Actor bulk-pose fingerprints remain in use.

Position, Orientation, and Rotation assignments on the current root also
forward the resulting frame. They keep the existing single-part setter
behavior: neighboring parts stay in place, and incident joint offsets are
rebased to match. Movement validation and queue capacity are checked before
either the part or its joint offsets change. Identical assignments emit no
command, and edits to other parts need no character movement capacity.

Actor root transforms are captured with their pose journal and forwarded once
after it merges. Journal replay suppresses duplicate commands. Both root paths
then use the predictor's existing received player, character, root, ownership,
anchoring, and streaming checks. Losing authority discards commands rather than
replaying them when authority returns. A valid transform cancels an earlier
MoveTo, while a later request remains active.

The received world is not rewritten by a script's transform. Accepted local
prediction feeds position and rotation back into Luau; this is not evidence
that a game server accepted the movement. No new world copy or persistent pose
history is added.

Tests cover root CFrame prediction and feedback, rotation, MoveTo cancellation,
BasePart pivot offsets, Actor single delivery, ownership and anchoring rejection,
and validation/queue failure before a connected assembly moves. Batch tests
exercise indirect welded movement, conflicting endpoints, atomic rejection,
no-op handling, unrelated parts, and Actor forwarding. Existing bulk move and
orbit regressions cover related pose transactions.

Alias tests cover all three setters, joint offsets through prediction feedback,
Actor delivery without duplicates, and queue failures without partial changes.
Full native articulation parity,
fresh live-server acceptance, Windows execution, and RSS measurements remain
separate verification work.


---

# Hierarchy notifications

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/hierarchy-notifications

Moving a subtree now sends `DescendantRemoving` and `DescendantAdded` for each
affected descendant. Ancestors shared by the old and new parent receive neither
event. Descendant removals precede `ChildRemoved`, with the moved root first.
`AncestryChanged` reaches listeners on descendants and supplies the instance
whose parent changed, followed by its new parent. `Parent` property listeners
also receive each actual transition.

The behavior follows the [Instance reference](https://create.roblox.com/docs/reference/engine/classes/Instance).
Local changes, received transactions, and Actor synchronization use the same
notification planner. Received batches preserve intermediate parent changes;
stale retries and rejected transactions publish no notifications. Children
received before their parent are announced to the new ancestors when that
parent arrives. Destruction removes each descendant once from external
ancestors and retains cleanup for signals, bindables, and remote callbacks.

The planner reads headers and records changed parent links. It builds a temporary
child index only when descendant listeners or destruction require traversal.
Movement-only receipts skip planning. Destruction notifications no longer need
a second snapshot of descendant properties. A 1,000-part shared-world fixture
checks that planning does not materialize their property wrappers; this is not
a measurement of peak process memory.

`rust-client/tests/hierarchy_runtime.rs` exercises the real command loop and
official Luau VM, including Actor callbacks, ancestry waiters, orphaned children,
ordered batches, duplicate receipts, and transaction rejection. These are
offline fixtures. No fresh game-server session or Windows execution is claimed.
Signal delivery remains deferred: callbacks read committed world state, while
event arguments retain the intermediate parent changes. Full native immediate
callback and destruction scheduling parity is outside this change.


---

# Humanoid health

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/humanoid-health

The Rust host exposes `HealthChanged`, `Died`, and `TakeDamage` on Humanoid
instances. Local health writes, received updates, and Actor synchronization
preserve each health-event payload. Property-specific Health listeners still
receive no arguments. Equal values and stale retries do not repeat events, and
rejected receipts publish nothing.

`TakeDamage` supports positive damage and negative healing. It respects force
fields beside the Humanoid, under its root part, or under an ancestor other than
Workspace. Visibility does not affect protection. Direct Health assignment
bypasses force fields. Finite extreme inputs clamp without arithmetic overflow;
invalid arguments fail before mutation. Healing requires a known MaxHealth, and
missing received Health remains unavailable.

Local MaxHealth changes notify health listeners with the resulting health.
When a lower maximum clamps Health, the existing two mutation rows retain one
health notification: the maximum row carries an internal
`_humanoid_health_silent` marker, followed by the actual Health transition.
Actor replay still uses the ordinary guarded property setters. Local death
transitions also record their event decision with `_humanoid_died`, preserving
suppression when engine state settings change before another VM catches up.
Received network rows do not use either local journal marker.

Received health is authoritative. The notification path does not clamp received
values, synthesize missing values, or generate outbound mutations. Increasing
Health above an already reached known maximum suppresses HealthChanged while
ordinary property notifications remain intact. A first received zero does not
prove a transition from alive to dead.

Died requires known positive health falling to zero or below, Workspace ancestry, and an
enabled Dead state. Ordered received reparenting is considered at the health
transition. These rules follow the
[Humanoid reference](https://create.roblox.com/docs/reference/engine/classes/Humanoid).

The receipt planner retains only touched Humanoid values and changed hierarchy
headers. It has no persistent duplicate health table, and batches without health
updates return before collecting property fields or reading instance values.

This is local runtime behavior and offline verification through the official
Luau VM. It does not establish server-authoritative damage, automatic joint
breaking, complete death-state simulation, regeneration, fresh live-server
acceptance, Windows execution, or a measured RAM reduction.


---

# Humanoid state observations

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/humanoid-state

`GetState` and state callbacks use the common HumanoidStateType enum binding.
The type now participates in enum enumeration, name/value lookup, and normal
value serialization, including Actor messages. Received numeric and tagged enum
values are checked before conversion; large integers cannot wrap into another
state.

The Rust runtime publishes ordered `StateChanged(old, new)` events for received
HumanoidStateType updates and accepted local physics feedback. A received state
clears the older local feedback override. Equal states and stale retries are
silent. Unknown initial state stays unknown; receiving a first state establishes
it without inventing an old state or transition.

Transitions also notify entry and exit for FallingDown, Ragdoll, GettingUp,
Jumping, FreeFalling, Strafing, and PlatformStanding. Running is exposed as a
speed signal driven by actual running-speed feedback. No swimming or climbing
speed is inferred from a state name. SetStateEnabled publishes the local
StateEnabledChanged event when its setting changes. The event arguments follow
the [Humanoid reference](https://create.roblox.com/docs/reference/engine/classes/Humanoid).

Physics feedback validates the Humanoid, state, speed, root, and velocity before
committing those observations or publishing events. Existing Actor VMs receive
these validated observations directly, without an extra persistent feedback
queue or a full world copy. Actor synchronization keeps root-owned state and
running-speed observations authoritative, including removal of an old feedback
override by received state. Deferred callbacks see committed values; each
StateChanged payload still retains its own old/new enum items.

The session's engine-pose operation remains separate from feedback observation
validation. This change does not claim transaction rollback across a combined
pose-plus-feedback command, native immediate signal scheduling, complete
Humanoid state simulation, or fresh server acceptance. Local state-enable
commands remain part of the existing physics-intent path.

Verification uses the official Luau VM on macOS, authored received/feedback
fixtures, Actor messages, and the offline local-physics orbit test. Windows
execution and RAM measurements are separate verification work.


---

# IDA 9.4 cross-check: rove vs. Mac `RobloxPlayer` (ARM64 + Hex-Rays)

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/ida-notes

Extracted binary artifacts live in `../rove-extract/` (`RobloxPlayer.i64`, 233k
symbols, 137 network vtables, 83 packet item classes, full Hex-Rays decompiler
and ARM64 leaf disassembly verification) with checked-in summaries in
`ida-packet-items.txt`, `ida-symbols.tsv`, and `ida-vtables.json`.

## Transport mapping

| IDA class | rove crate | status |
|---|---|---|
| `RBX::RbxTransport::Impl::QuicMultiplexedConnection` | `client-core/src/transport` (`quinn` + `wtransport`, WebTransport-style) | matches — rove joins real places over QUIC |
| `RBX::Network::RakNetConnection` / `RakNetClientConnection` | not used on the live QUIC path (legacy UDP) | documented gap, sessions work without it |
| `RBX::Network::Peer` / `Client` / `Server` vtables | `Client` / `Server` handled by `SessionCore` + `live_session` | ok |

## Core `RBX::Network::BitStream` primitives

| IDA helper | Primitive | Exact wire encoding |
|---|---|---|
| `sub_1016352F8` / `sub_10163523C` | `readUInt8` / `readInt8` | `u8` / `i8` (1B) |
| `sub_101635548` | `readBool` | `u8` (`0` or `1`, 1B) |
| `sub_10163548C` / `sub_1016353D0` | `readUInt16` / `readInt16` | `u16` / `i16` LE (2B) |
| `sub_101634FEC` / `sub_101634F30` | `readUInt32` / `readInt32` | `u32` / `i32` LE (4B) |
| `sub_101635180` / `sub_1016350C4` | `readUInt64` / `readInt64` | `u64` / `i64` LE (8B) |
| `sub_101635574` / `sub_101635630` | `readFloat` / `readDouble` | IEEE-754 `f32` (4B LE) / `f64` (8B LE) |
| `sub_1016347C4` / `sub_101634878` | `readVarUInt32` / `readVarUInt64` | Unsigned LEB128 (7 bits/byte, max 5B / 10B) |
| `sub_10163579C` | `readVarUInt16` | Unsigned LEB128 bounded `<= 0xFFFF` |
| `sub_1016349A0` / `sub_1016349E4` | `readZigZagInt32` / `readZigZagInt64` | `(u >> 1) ^ -(u & 1)` over `varuint32` / `varuint64` |
| `sub_1016358A4` | `readBoundedString` | `u32 byte_len` LE (4B) + `byte_len` raw bytes |
| `sub_101634B24` / `sub_104EAFE90` | `readVarIntString` | `varuint32 byte_len` + `byte_len` raw bytes |
| `sub_105034A48` | `RakString::Deserialize` | `u16 byte_len` LE (2B) + `byte_len` raw bytes (packet `147`) |
| `sub_104DDC584` | `Replicator::readGuid` | `varuint32 scope`: `0` -> Null (1B); else `u32 index` LE (`1..5 + 4`B) |
| `sub_105030414` | `StreamRegion::Id::read` | `u8 is_i32`: `0` -> `3 x i8` (4B total); `1` -> `3 x i32` LE (13B total) |
| `sub_104ED3A6C` | `readCompressedBitStream` | `u32 comp_len` LE + `u32 raw_len` LE + `comp_len` Zstd bytes |
| `sub_104EC5D0C` | `readContextTrail` | Per unresolved `SharedString`/`ProtectedString` (`6, 46, 47`): `16B` key + `u8 cached` (`1` = 0B; `0` = `varuint32 len` + `len`B Blake2b-128) |

## Top-level packet switch (`ClientReplicator::onReceive` & `Replicator::onReceive`)

Verified against `sub_104DABB58` (standard), `sub_104DADAFC` (shuffled alt IDs),
`sub_104EDE2F0` (`Replicator::onReceive`), and `sub_104EDC18C`
(`ProcessPacketsJob`). Routed in `rust-client/src/live_session.rs` and replayed
in `rust-client/src/capture_replay.rs`.

| Std ID | Shuffled Alt | Subsystem / Name | IDA Handler | Exact Header & Wire Format |
|---:|---:|---|---|---|
| `14` (`0x0E`) | `14` | RakNet PingProbe A | `sub_104EBE07C` | `u8(0x0E)` + `u32` (4B) |
| `15` (`0x0F`) | `15` | RakNet PingProbe B | `sub_104EBE1A8` | `u8(0x0F)` + `u32` (4B) |
| `16` (`0x10`) | `16` | `ID_CONNECTION_REQUEST_ACCEPTED` | `sub_104EDE2F0` | Connection accepted timing hook |
| `21` (`0x15`) | `21` | `ID_DISCONNECTION_NOTIFICATION` | `sub_104EC185C` | `u8(0x15)` + optional `i32 reason_code` (`257..=321`) + optional bounded text |
| `22` (`0x16`) | `22` | `ID_CONNECTION_LOST` | `sub_104EDE2F0` | `u8(0x16)` (+ optional `i32 reason_code`) |
| `27` (`0x1B`) | `27` | `ID_TIMESTAMP` | `sub_104EDC18C` | `u8(0x1B)` + `u64 remote_send_ms` + `u64 local_echo_ms` + `u8 inner_id` (or `u8 inner_id` + `u64 local_echo_ms` when `rep[16123]&2 != 0`) + inner payload |
| `129` (`0x81`) | — | `ID_TOP_REPLICATION` | `sub_104EBC9D8` | Top-container service instances + local peer scope (`SessionCore::ingest`) |
| `130` (`0x82`) | — | Legacy ignored | `sub_104EDE2F0` | No-op (`return 0`) |
| `131` (`0x83`) | `181` (`0xB5`) | `ID_DATA` | `sub_104ED5928` | `u8(0x83 or 0xB5)` + `ID_DATA` item opcodes (`1..=43`) terminated by `u8(0x00)` |
| `132` (`0x84`) | `176` (`0xB0`) | `ID_REQUEST_MARKER` | `sub_104EDE2F0` | `u8(0x84 or 0xB0)` + `u32 marker_id` (echoed as `MarkerItem` `4` in `ID_DATA`) |
| `133` (`0x85`) | `231` (`0xE7`) | `ID_PHYSICS` | `sub_104E54880` | `u8(0x85 or 0xE7)` + `MechanismItem` root stream terminated by `0x00` `Guid` |
| `134` (`0x86`) | `189` (`0xBD`) | `ID_TOUCHES` (`TouchItemS2`) | `sub_104E55A7C` | `u8(0x86 or 0xBD)` + `(Guid part_a, Guid part_b, u8 state <= 4)` loop until `part_a == Null` (`0x00`) |
| `135` (`0x87`) | — | `ID_CHAT_ALL` | `sub_104D8FA78` | `u8(0x87)` + `varuint32 scope + i32 idx` + `u32_string msg` + up to `2 x bool` |
| `136` (`0x88`) | — | `ID_CHAT_TEAM` | `sub_104D8FA78` | `u8(0x88)` + `varuint32 scope + i32 idx` + `u32_string msg` + up to `2 x bool` |
| `137` (`0x89`) | — | Legacy ignored | `sub_104EDE2F0` | No-op (`return 0`) |
| `139` (`0x8B`) | — | `ID_CHAT_GAME_MESSAGE` | `sub_104D8FA78` | `u8(0x8B)` + `u32_string msg` + up to `2 x bool` |
| `140` (`0x8C`) | — | `ID_CHAT_WHISPER` | `sub_104D8FA78` | `u8(0x8C)` + `varuint32 scope + i32 idx` + `Guid target` + `u32_string msg` + up to `2 x bool` |
| `141` (`0x8D`) | — | `ID_CLUSTER` (Terrain voxels) | `sub_104E833B8` | `u8(0x8D)` + `Guid terrain` + (if `Workspace.StreamingEnabled`: `u8 sub_id < 6` [+ `i32` if `sub_id == 5`]) + `readCompressedBitStream` |
| `142` (`0x8E`) | — | `ID_PROTOCOL_MISMATCH` | `sub_104DABB58` | `u8(0x8E)` -> disconnect reason `259` |
| `144` (`0x90`) | — | `ID_SUBMIT_TICKET` (C->S) | `ServerReplicator` | Client join authentication/ticket submission |
| `145` (`0x91`) | — | Legacy ignored | `sub_104EDE2F0` | No-op (`return 0`) |
| `146` (`0x92`) | — | `ID_PLACEID_VERIFICATION` | `sub_104DABB58` | `u8(0x92)` + `bool verified` (`true` -> verified; `false` -> disconnect reason `263`) |
| `147` (`0x93`) | — | `ID_PROTOCOL_SYNC` (FFlags) | `sub_104DBC164` | `u8(0x93)` + `u8 skipped` + `u16 count` + `count * (u16_str key, u16_str val)` (carries `DebugAdaptivePVCompressor`) |
| `151` (`0x97`) | — | `ID_SCHEMA_SYNC` | `sub_104EDC18C` | `u8(0x97)` + `readCompressedBitStream` network schema table |
| `152` (`0x98`) | `250` (`0xFA`) | `ID_KICK` (`Player::Kick`) | `sub_104DABB58` | `u8(0x98 or 0xFA)` + `u32_string message` + `u32_string extra_json` -> disconnect reason `267` |
| `154` (`0x9A`) | `164` (`0xA4`) | `ID_MICROPROFILER_DUMP` | `sub_104DAFC54` | `u8(0x9A)` + `i32` + `i32` + `readCompressedBitStream` |
| `155` (`0x9B`) | `207` (`0xCF`) | Challenge packet | `sub_104DAD44C` | `u8(0x9B or 0xCF)` + `u32 id1` + `u32 id2` + `u32_string payload` |
| `161` (`0xA1`) | `161` | `ID_ISR` | `sub_104532AD4` | `u8(0xA1)` + `u32 step` + `u32 group_count` + `i32 default_scope` + LOD groups |
| `162..=164` | `203..=205` | Channel control | `sub_104DAD8A4` | `u8(id)` + channel framing bytes |
| `165` (`0xA5`) | `165` | `ID_LARGE_REPLICATOR` | `sub_10453D020` | `u8(0xA5)` + `u8 sub_type` (`7` = ack, else chunk delivery) |
| `166` (`0xA6`) | `191` (`0xBF`) | `ID_INPUT` (`AuroraInput`) | `sub_104DE1FDC` | `u8(0xA6 or 0xBF)` + `AuroraInput` frame data |

## `ID_DATA` (`131` / `0x83`) item opcodes (`0..=46`)

Verified against `ClientReplicator::readItem` (`sub_104DAEA10`, max S->C `41`),
`ServerReplicator::readItem` (`sub_104F2A2C4`, max C->S `43`), and
`Replicator::itemTypeToString` (`sub_104DFF6D8`, `0..=46`). Implemented in
`client-core/src/replication.rs` and `client-core/src/replication_out.rs`.

| ID | Canonical Name (`sub_104DFF6D8`) | Dir | IDA Reader | Exact Wire Layout (after `u8` opcode) |
|---:|---|---|---|---|
| `0` | `End Item` | Both | `sub_104ED5310` | `0B` — terminates `ID_DATA` item loop |
| `1` | `Delete Items` | Both | `sub_104E84CF8` | `Guid target` |
| `2` | `New Items` | Both | `sub_104E97EC0` | `Guid instance` + `u16 class_id` + `PropLoop(group=2: {3,6,28,33,34,47,69}, compressed=true)` + `PropLoop(group=1: others, compressed=true)` + `ContextTrail` + `Guid parent` (+ optional `u8 intent_flags`) |
| `3` | `Change Property Items` | Both | `sub_104E80FF4` | `Guid instance` + `u16 prop_id` + VersionHeader (S->C `sub_104DBAE50`: `1B bool reset` only; C->S: `bool has_ver` [+ `zigzag32`]) + (`Guid parent` or `PropertyValue(compressed=true)` + `ContextTrail`) |
| `4` | `Marker Items` | Both | `sub_104E92A84` | `u32 marker_id` (4B LE) |
| `5` | `Other Items 1` (`PingItem`) | Both | `sub_104E9C9E0` | `u8 flags (<=0x1F)` + `u64 ts` + `u32 send_stats` + (`6 x u32` if `flags&1`, else `3 x f32` if `flags&2`) + `2 x u32` + `u8 unreliable` + (`u32` if `flags&4`) + (`f32` if `flags&0x10`) + (`u8` + tracer if `flags&8`) |
| `6` | `Other Items 2` (`PingBackItem`) | Both | `sub_104E9C9E0` | Identical layout to `5` |
| `7` | `Event Invocation Items` | Both | `sub_104E87044` | `Guid target` + `u16 event_id` + `schema.events[event_id]` args (`compressed=true`) + `ContextTrail` |
| `8` | `Request Character Items` | C->S | `sub_104F2DE10` | `u32 spawn_flags` + `u32_string avatar_token` + `Guid player` |
| `9` | `Other Items 3` (`PmcConfig` / `Rocky`) | Both | `sub_10502ECA4` / `sub_10502EBDC` | S->C: `u8 sub_type == 4` (1B); C->S: `u8 sub_type == 0` + `5 x u32` (21B) |
| `10` | `CFrame Ack Items` | C->S | `sub_104F2E050` | `Guid instance` + `u16 prop_id` + `bool has_ver` (+ `zigzag32` if true) + `i32 ack_step` |
| `11` | `Join Data Items` | S->C | `sub_104F777A4` | `u32 count`; if `> 0`: `readCompressedBitStream` of `count * JoinObject(compressed=false)` + `ContextTrail` |
| `12` | `Delete Pure Object Items` | C->S | `sub_104E84F50` | `Guid target` + `varuint32 token` |
| `13` | `Stream Data Items` | S->C | `sub_104F79B5C` | `JoinDataItem` (`11`) body + `do { u8 hdr; code = hdr & 0xF7: 0 => StreamRegion::Id, 1 => +Y, 2 => +Z, 3 => +X, 4 => (INT32_MAX)^3 } while (hdr & 0x08 != 0)` |
| `14` | `Region Removal Items` | C->S | `sub_104F83F48` | `StreamRegion::Id` + `u32 gc_token` + `u32 guid_count` + `u8 comp_flags` + inline/Zstd `guid_count * (Guid [+ varuint32_str(16) if has_hash])` |
| `15` | `Instance Removal Items` | C->S | `sub_104F85D48` | `Guid instance` |
| `16` | `Tag Items` | S->C | `sub_104EAA7A0` | `i32 tag_id` (`12` = `TopReplicationCompleted`, `13` = `JoinDataCompleted`) |
| `17` | `Stats Items` | S->C | `sub_104EA2D84` | `i32 version`: v9+ `2xf32`; v8+ `bool` [+ zstd `u32_str`]; v7+ `i32` + zstd `u32_str`; v6+ `f64 total` + **4** × `(i32 count + count*(u32_str + f64))` (`developerTags`, `internalCategories`, `placeScriptMemoryCategories`, `coreScriptMemoryCategories`); v3+ `bool` [+ `6xi32`]; jobs loop; scripts loop; `5xf32` |
| `18` | `Other Items 4` | C->S | `sub_104F2D528` | `u8 n`: if `0xFF` skip `4 * u8 + 4`B; else skip `4 * n + 4`B + `3 x u64` |
| `19` | `Resolve Atomic Tree Items` | S->C | `sub_104E94714` | `Guid root_instance` + `Guid parent_instance` |
| `20` | `Streaming Info Items` | S->C | `sub_104FAC3D0` | `StreamRegion::Id` + `i32 radius` + `u32 pause_version` |
| `21` | `Change Attribute Items` | Both | `sub_104E7FB6C` | `Guid instance` + `varuint32_str attr_name` (max 100) + `varuint32_str value_blob` (`[0x01]` = delete) |
| `22` | `Join Data Items V2` | S->C | `sub_104E8E91C` | `u8 subtype` + `readCompressedBitStream`: `1` = `SharedString` stream; `2..=4` = `u32 count + varuint32 skips + skip ranges` + `JoinObject`s; `5` = `NetAssets` stream |
| `23` | `Stream Terrain Item` | — | *(Top-level `141`)* | Outbound helper only (`readItem` throws inside `ID_DATA`) |
| `24` | `Stream Prefetch Info Items` | S->C | `sub_104FACCE4` | `StreamRegion::Id` + `i32 val0` + `i32 val1` |
| `25` | `Stream Prefetch Request Items` | Both | `sub_104FAC53C` | `3 x f32 center` + `f64 radius` + `i32 priority_or_timeout` (24B) |
| `26` | `Stream Replication Focus Items` | Both | `sub_104FAC670` | `u32 focus_id` + `StreamRegion::Id` + `i32 max_radius` + `f32 opt_radius` + `bool` + `bool` + `u32 step_id` |
| `27` | `Destroy Items` | S->C | `sub_104F39444` | `u32 count` + `count * Guid` (`DeserializedDestroyInstanceItem`) |
| `28` | `Client Quota Stream Update Items` | C->S | `sub_104F2DD44` | `u8 quota_flags` + `i32 memory_level` + `u16 max_regions` |
| `29` | `Stream Model Persistent Player Add` | S->C | `sub_104FACEB8` | `Guid model` |
| `30` | `Stream Model Persistent Player Remove` | S->C | `sub_104FAD01C` | `Guid model` |
| `31` | `Client QoS Items` | S->C | `sub_10502D3BC` | `u8 qos_type` + `u8 qos_val` + (`u32_string` iff `qos_type == 1 \|\| qos_type == 2`) |
| `32` | `Change Inst Item` (`Guacamole`) | S->C | `sub_10502CABC` | `u32 id` + `u32 byte_len` + `byte_len` raw bytes |
| `33` | `Change ObjProp Item` | C->S | `sub_10502E33C` | Direct writer (`u32 id + u32 byte_len + bytes`), not in `readItem` switch |
| `34` | `Deferred SharedString Item` | — | Internal | Synthesized from `JoinDataItemV2` (`22` subtype `1`) |
| `35` | `ISRTimestamp Items` | Both | `sub_104DE3C40` | `i32 isr_step` (4B LE, `DeserializedISRTimestampItem`) |
| `36` | `Stream Replication Focus Remove` | Both | `sub_104FACAB0` | `u32 focus_id` (4B LE) |
| `37` | `Stream Pin Data Items` | S->C | `sub_104F79D04` | `StreamDataItem` (`13`) body (`JoinData` + `0..=4`/`0x08` region loop) + `Guid target` + `i32 pin_id` + `bool pinned` |
| `38` | *(Unused)* | None | Throws | Unassigned |
| `39` | `Stream Replication Focus Frustum` | S->C | `sub_104FAD694` | `u32 focus_id` + `15 x f32` (64B) |
| `40` | `Stream Replication Focus Frustum Remove` | Both | `sub_104FAD538` | `u32 focus_id` (4B LE) |
| `41` | `Instance Intent Item` | S->C | `sub_104FAD1A0` | `u32 count` + `count * (Guid instance, u8 intent_mask)` (max S->C opcode) |
| `42` | `Stream Excluded Instances Item` | None | Throws | Registered name only |
| `43` | `Region Terrain LOD Removal Item` | C->S | `sub_104F85B44` | `StreamRegion::Id` + `u8 lod_level` (max C->S opcode) |
| `45` | `Cluster` (`DeserializedClusterItem`) | Top `141` | `sub_104E833B8` | Top-level `0x8D` (`ID_CLUSTER`) only |
| `46` | `Touch` (`DeserializedTouchItemS2`) | Top `134` | `sub_104E55A7C` | Top-level `0x86` (`ID_TOUCHES`) only |

## `PropertyType` (`0..=71`) & `ID_ISR` (`161` / `0xA1`) wire codecs

Verified across `Replicator::readPropertyValue` (`sub_104EB0C64`,
`compressed=true`), `Replicator::readVariantValue` (`sub_104EAC630`,
`compressed=false`), and
`InstanceStateSerializationManager::deserializeProperty` (`sub_104DE9410`,
`ID_ISR` `161`). Decoded in `client-core/src/{replication.rs,instance_state.rs}`,
encoded in `client-core/src/rpc.rs`, and normalized to Luau userdata/tables in
`rust-client/src/rust_host/values.rs`.

| ID | Engine `PropertyType` | `ID_DATA` / `JoinData` / `Variant` Wire Format | `ID_ISR` (`161`) Wire Format (`sub_104DE9410`) |
|---:|---|---|---|
| `0` | `Nil` (Variant) | `0B` in `Variant` (`sub_104EB0944`) | Throws |
| `1, 4, 5, 23, 45` | *(Unused)* | Throws `"Unsupported property type"` | Throws |
| `2` | `String` | `varuint32 len` + `len`B | `varuint32 len` + `len`B |
| `3` | `ProtectedString` (v0) | `0B` (no-op, Group 2) | `0B` (no-op) |
| `6` | `ProtectedString` (Cached) | `16B` Blake2b-128 hash + `ContextTrail` (Group 2) | `0B` (no-op) |
| `7` | `Enum` | `varuint32 token` (`Variant` prepends `u16 enum_id`) | `varuint32 token` |
| `8` | `ContentId` | `compressed=false`: `varuint32_str`; `compressed=true`: `u8 hdr` (`idx = hdr>>1` in `schema.strings` + `zigzag64` if `hdr&1` else `varuint32_str`) | `0B` (no-op) |
| `9` | `Bool` | `u8` (`0` or `1`, 1B) | `u8` (1B) |
| `10` | `Int` | `zigzag varint32` | `zigzag varint32` |
| `11` | `Float` | `f32` LE (4B) | `f32` LE (4B) |
| `12` | `Double` | `f64` LE (8B) | `f64` LE (8B) |
| `13` | `UDim` | `f32 scale` + `i32 offset` (8B) | `f32 + i32` (8B) |
| `14` | `UDim2` | `2 x (f32 scale, i32 offset)` (16B) | `2 x (f32, i32)` (16B) |
| `15` | `Ray` | `3 x f32 origin` + `3 x f32 direction` (24B) | `6 x f32` (24B) |
| `16` | `Faces` | `i32` LE (4B, `& 0x3F`) | `i32` LE (4B, `& 0x3F`) |
| `17` | `Axes` | `i32` LE (4B, `& 0x07`) | `i32` LE (4B, `& 0x07`) |
| `18` | `BrickColor` | `u16` LE (2B) | `u16` LE (2B) |
| `19` | `Color3` | `3 x f32` LE (12B) | `3 x f32` LE (12B) |
| `20` | `Color3uint8` | `3 x u8` (3B) | `3 x u8` (3B) |
| `21` | `Vector2` | `2 x f32` LE (8B) | `2 x f32` LE (8B) |
| `22` | `Vector3` | `3 x f32` LE (12B) | `3 x f32` LE (12B) |
| `24` | `Vector2int16` | `2 x i16` LE (4B) | `2 x i16` LE (4B) |
| `25` | `Vector3int16` | `3 x i16` LE (6B) | `3 x i16` LE (6B) |
| `26` | `CFrame` (Matrix) | `3 x f32 pos` + `u8 orient_id` (`1..=36` -> 13B; `0` -> `+ 9 x f32` = 49B) | Same (13B or 49B) |
| `27` | `CFrame` (Quat) | `3 x f32 pos` + `u8 orient_id` (`1..=36` -> 13B; `0` -> `+ u16 + u32` quat = 19B) | Same (13B or 19B) |
| `28` | `Object` (`Ref`) | `Guid` (Group 2) | `Guid` |
| `29` / `30` | `Tuple` / `ValueArray` | `varuint32 count` + `count * Variant` | `0B` (no-op) |
| `31` / `32` | `ValueTable` / `ValueMap` | `varuint32 count` + `count * (varuint32_str key, Variant)` | `0B` (no-op) |
| `33` | `BinaryString` | `readContentId` (Group 2) | `0B` (no-op) |
| `34` | `SystemAddress` | `varuint32` (Group 2) | `0B` (no-op) |
| `35` | `NumberSequence` | `u32 count` + `count * (f32 time, f32 val, f32 env)` (`4 + 12*count`B) | Same |
| `36` | `NumberSequenceKeypoint` | `3 x f32` (`time, val, env`, 12B) | `3 x f32` (12B) |
| `37` | `NumberRange` | `2 x f32` (`min, max`, 8B) | `2 x f32` (8B) |
| `38` | `ColorSequence` | `u32 count` + `count * (f32 time, 3xf32 rgb, f32 env)` (`4 + 20*count`B) | Same |
| `39` | `ColorSequenceKeypoint` | `5 x f32` (`time, r, g, b, env`, 20B) | `5 x f32` (20B) |
| `40` | `Rect2D` | `4 x f32` (`x0, y0, x1, y1`, 16B) | `4 x f32` (16B) |
| `41` | `PhysicalProperties` | `u8 flags`: `(flags&1)==0` -> 1B (`Null`); `<2` -> `5xf32` (21B); `>=2` -> `6xf32` (25B) | Same (1B, 21B, 25B) |
| `42` | `Region3` | `6 x f32` (`min` 3xf32 + `max` 3xf32, 24B) | `6 x f32` (24B) |
| `43` | `Region3int16` | `6 x i16` (`min` 3xi16 + `max` 3xi16, 12B) | `6 x i16` (12B) |
| `44` | `Int64` | `zigzag varint64` | `zigzag varint64` |
| `46` | `SharedString` | `16B` Blake2b-128 key + `ContextTrail` | `0B` (no-op) |
| `47` | `ProtectedString` (Bytecode) | `16B` Blake2b-128 key + `ContextTrail` (Group 2) | `0B` (no-op) |
| `48` | `DateTime` | `i64 unix_ms` LE (8B) | `i64` LE (8B) |
| `49` | `InstanceName` | `u8 hdr`: `hdr&0x80` -> `schema.names` index; else inline length + bytes | `0B` (no-op) |
| `50` | `OptionalCFrame` (Matrix) | `u8 hdr`: `<0x80` -> 1B (`Null`); `==0x80` -> `9xf32 + 3xf32` (49B); `>0x80` -> `3xf32` (13B) | Same (1B, 13B, 49B) |
| `51` | `OptionalCFrame` (Quat) | `u8 hdr`: `<0x80` -> 1B (`Null`); `==0x80` -> `6B quat + 3xf32` (19B); `>0x80` -> `3xf32` (13B) | Same (1B, 13B, 19B) |
| `52` | `UniqueId` | `u64 random` (8B) + `u32 time` (4B) + `u32 index` (4B) = 16B | Same (16B) |
| `53` | `PathWaypoint` | `3 x f32 pos` + `u8 action (<3)` + `u32_string label` | `0B` (no-op) |
| `54` | `Font` | `u16 weight` + `u8 style` + `u32_string family` (`\`->`/`) + `u32_string cachedFaceId` | Same |
| `55` | `SecurityCapabilities` | `u64` LE (8B) | `u64` LE (8B) |
| `56` | `Attributes` / `Buffer` | `varuint32 comp_len` + `varuint32 raw_len` + raw/Zstd bytes | `0B` (no-op) |
| `57` | `ReplicationPV` | `AdaptivePV` (`sub_10455D1B0`) when `DebugAdaptivePVCompressor=true`, else `LegacyPV` (`sub_105031284`, `lod=0`) | `AdaptivePV` (default) or `LegacyPV` (`lod=0..=3`) |
| `58` | `FacsReplicationData` | `u8 flags (<=7)` + `3 x u16` + `u8 len` + `len`B (`8 + len`B) | Same (`8 + len`B) |
| `59` / `60` | `NetAssetHandle` / `NetAssetRef` | With `schema.lr_types`: `varuint16 idx` (`0xFFFF` -> Null; else `u64 id + varuint32 idx`); else `u64 id + varuint32 idx + u64 type_word` | `0B` (no-op) |
| `61` | `Content` | `varuint32 source_type`: `0` -> Null; `1` -> `readContentId`; `2` -> `Guid`; `3` -> `varuint32_str` | Throws |
| `62` | `PredictionTimestamp` | `u64 microseconds` LE (8B) | `u64` LE (8B) |
| `63` | `SlimPayload` (`CSG`) | `i8 count`; if `> 0`: `count * (3xu8 pos + u32 quat)` + `count * u8` (`1 + 8*count`B) | Throws |
| `64` | *(Reserved)* | Throws | `0B` (no-op) |
| `65` | `AnimTrackPlayState` | `bool playing` + `f32 speed` + `f64 ref_step` (13B) | Same (13B) |
| `66` | `AnimTrackMetadata` | `bool looped` + `i16 priority` (3B) | Same (3B) |
| `67` | `AnimTrackWeight` | `f32 weight` + `f32 fade` + `f64 ref_step` (16B) | Same (16B) |
| `68` | `User` | `zigzag64 + varuint32 + zigzag64 + zigzag64` | Same |
| `69` | `WeakObject` | `Guid` (Group 2) | `Guid` |
| `70` | `TweenInfo` (v1) | `f32 time + f32 delay + i32 repeats + u8 style (<11) + u8 dir (<3) + bool reverses` (15B) | Same (15B) |
| `71` | `TweenInfo` (v2) | `15B` base (`style < 13`) + (`2xf32` if `style==12`; `u8 n + n*2xf32` if `style==11`) | Same |

### `ID_ISR` (`161` / `0xA1`) framing & `AdaptivePV` (`PropertyType 57`)

- **Packet & record framing** (`sub_104532AD4` / `sub_104DE80B0`):
  - 13-byte header: `u8(0xA1)` + `u32 packet_step` + `u32 group_count` + `i32 default_scope`.
  - Per-group 4-byte header: `u16 object_count` + `u8 lod (0..=3)` + `u8 time_delta`.
  - Per-object record: `Guid` + `u16 class_index` + `PropertyDirtySet` (`u16 bit_count <= 256` + `ceil(bit_count/64) * u64` mask) + `u16 payload_byte_len` + dirty properties bounded strictly by `payload_byte_len`.
- **Bit-exact `AdaptivePV`** (`sub_10455D1B0` + `sub_104912590` + `sub_102C7EC9C`):
  - `u8 hdr` (`bit 7 == 0`): `pos_zero = hdr & 1`, `pos_hi2 = (hdr >> 1) & 3`, `rot_mode = (hdr >> 3) & 3`, `linvel_zero = (hdr & 0x20) != 0`, `angvel_zero = (hdr & 0x40) != 0`.
  - Each non-zero vector reads `bucket = (hi2 << 4) | (b0 & 0x0F)`, bit width `W` (`0..=5 -> 12`, `6..=13 -> 20`, `14..=21 -> 28`, `22..=29 -> 36`, `30..=37 -> 44`, `38..=63 -> 52`), exact byte length `(4 + 3*W)/8` (`5, 8, 11, 14, 17, 20`B), LSB-packed signed `(qx, qy, qz)` scaled by `2^(bucket + 1 - W)`.
  - Trailing rotation (`rot_mode` `0..=3`): `0B` (identity), `4B` (`u32`, spherical table `(11, 21)`), `5B` (`u32 + u8`, table `(14, 26)`), or `6B` (`u32 + u16`, table `(16, 32)`), reconstructed via equal-area hemisphere rings and Rodrigues `exp([v]_x)`.
  - `decode_packet_adaptive` decodes strict `AdaptivePV`; `decode_packet(..., false)` retains strict error for legacy-config tests; `decode_packet_lenient(..., false)` probes `AdaptivePV` first and falls back to `LegacyPV` against record-tail alignment.

## `AttributesSerialize` (`1..=42`) binary codecs

Verified against `sub_1049C8E30` (`jpt_1049C8EE8`, fixed-LE `u32` string lengths).
Decoded in `client-core/src/replication.rs::read_attribute_value`.

| Tag | Attribute Type | Exact Wire Layout (after `u8 tag`) |
|---:|---|---|
| `1` / `22` | `Nil` / Empty | `0B` (`[0x01]` deletes attribute in `ChangeAttributeItem` `21`) |
| `2` | `String` | `u32 len` LE + `len`B |
| `3` | `Bool` | `u8` (`0` or `1`, 1B) |
| `4` | `Int` (`int32`) | `i32` LE (4B) |
| `5` | `Float` (`f32`) | `f32` LE (4B) |
| `6` | `Double` (`f64`) | `f64` LE (8B) |
| `7` | `ValueArray` | `u32 count` LE + `count * AttributeValue` (bounded depth `<= 16`, `<= 4,096` items) |
| `8` | `ValueMap` | `u32 count` LE + `count * (u32_str key, AttributeValue)` |
| `9` | `UDim` | `f32 scale` + `i32 offset` (8B) |
| `10` | `UDim2` | `2 x (f32 scale, i32 offset)` (16B) |
| `11` | `Ray` | `6 x f32` LE (24B) |
| `12` / `13` | `Faces` / `Axes` | `u32` LE (4B, `& 0x3F` / `& 0x07`) |
| `14` | `BrickColor` | `u32` LE (4B) |
| `15` / `16` / `17` | `Color3` / `Vector2` / `Vector3` | `3 x f32` (12B) / `2 x f32` (8B) / `3 x f32` (12B) |
| `18` / `19` | `Vector2int16` / `Vector3int16` | `2 x i16` (4B) / `3 x i16` (6B) |
| `20` | `CFrame` | `3 x f32 pos` + `u8 orient_id` (`0` -> `+ 9xf32` = 49B; `1..=36` -> 13B) |
| `21` | `EnumItem` | `u32_str enum_family` + `u32 token` LE |
| `23` | `NumberSequence` | `u32 count` + `count * (f32 env, f32 time, f32 val)` *(envelope first)* |
| `24` | `NumberSequenceKeypoint` | `f32 env, f32 time, f32 val` (12B) |
| `25` | `ColorSequence` | `u32 count` + `count * (f32 env, f32 time, 3xf32 rgb)` *(envelope first)* |
| `26` | `ColorSequenceKeypoint` | `f32 env, f32 time, 3xf32 rgb` (20B) |
| `27` / `28` | `NumberRange` / `Rect` | `2 x f32` (8B) / `4 x f32` (16B) |
| `29` | `PhysicalProperties` | `u8 flags`: `0` -> 0B (`Null`); `1` -> `5xf32` (20B); `2` -> `6xf32` (24B) |
| `30` | `Color3uint8` | `3 x u8` (3B) |
| `31` / `32` | `Region3` / `Region3int16` | `6 x f32` (24B) / `6 x i16` (12B) |
| `33` | `Font` | `u16 weight` + `u8 style` + `u32_str family` + `u32_str cachedFaceId` |
| `34` | `SecurityCapabilities` | `u64` LE (8B) |
| `35` | `UDim3` | `3 x (f32 scale, i32 offset)` (24B) |
| `36` | `TweenInfo` (v1) | `f32 time + f32 delay + i32 repeats + u32 style (<11) + u32 dir (<3) + bool reverses` (21B) |
| `37` | `InstanceRef` | `Guid` |
| `38` | `Int64` | `i64` LE (8B) |
| `39` | `Content` (URI) | `u32_str uri` |
| `40` | `Buffer` | `u32 len` LE + `len`B |
| `42` | `TweenInfo` (v2) | `21B` base (`style < 13`) + (`2xf32` if `style==12`; `u8 mode + 4xf32` if `style==11`) |

## Compression, VM, & RAM

- **Compression**: IDA shows `ZstdCompression` with bounded frames; `rove` uses `zstd` with explicit uncompressed caps (`client-core/src/wire.rs`).
- **VM**: Official Luau (`vendor/luau`, `Luau::CodeGen`) is embedded via `rust-runtime-sys`; IDA confirms the matching VM family (`lua_State`, `luarequire_Configuration`, bytecode v13..v14).
- **RAM**: `--lightweight` + `mimalloc` + 1 MiB cold-property disk cache measures 26–31 MB resident on a 5,000-node live place (`RAMBudgetBytes` -> `ram_budget_bytes`).


---

# Instance cleanup

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/instance-cleanup

`Instance:ClearAllChildren()` destroys each child and its descendants while
leaving the container usable. It uses the same local destruction implementation
as `Instance:Destroy()`. See the official [Instance reference](https://create.roblox.com/docs/reference/engine/classes/Instance).

`Debris:AddItem()` now uses that implementation too, both when an item's lifetime
expires and when the host's 1,000-item queue evicts its oldest entry. The earlier
Debris shortcut only marked nodes destroyed and emitted a root-ID mutation. It
skipped connections, waiters, events, and the revision fields needed to merge
Actor mutations.

The shared path now:

- Queues `Destroying` and hierarchy removal events for the complete subtree,
  preserving old ancestry until all descendant notifications are queued.
- Disconnects instance connections and releases child waits, signal waits, and
  pending bindable/remote calls through their existing cleanup handlers.
- Detaches and marks all selected nodes destroyed, preventing reparenting.
- Emits the complete destroy mutation, including Actor revision fields.
- Treats repeated destruction as a no-op.

Debris runs in the host and Actor pumps independently of the script that queued
it. Empty queues are released, and an unused Debris service creates no queue in
the tick path. Destruction errors are returned to the pump; other items due in
the same tick are still processed. The existing 100,000-node limit on a single
destroyed subtree remains in place.

Signal callbacks still use the runtime's deferred delivery. These changes do not
implement the full choice of Roblox `SignalBehavior` modes or claim complete
native event-order equivalence. Local unit and command-loop tests use authored
fixtures, including Actor-to-root journal replay; they do not connect to a live
Roblox server.


---

# Intended Humanoid movement

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/move-observations

Humanoid:Move and Player:Move now update MoveDirection immediately after their
command is accepted. Direction is a world-space unit vector, or zero for stopped
input. GetMoveVelocity preserves partial input strength and multiplies it by the
current supported WalkSpeed. Changing WalkSpeed therefore changes this intended
velocity without requiring another Move call. These follow the documented
[MoveDirection](https://create.roblox.com/docs/reference/engine/classes/Humanoid#MoveDirection)
and [GetMoveVelocity](https://create.roblox.com/docs/reference/engine/classes/Humanoid#GetMoveVelocity)
contracts within the existing horizontal walking model.

Camera-relative input uses the same captured camera transform as prediction.
Later camera edits do not rotate an already-issued command. A rejected command,
including queue exhaustion, cannot overwrite the previous input observation.
MoveDirection is read-only to scripts. Direction property callbacks fire only
when the direction changes; changing analog strength along the same direction
changes GetMoveVelocity without inventing a direction change.

Prediction feedback supplies input for MoveTo steering, arrival, cancellation,
and unavailable-target stops. It carries the consumed movement sequence. Feedback
older than a newer accepted Move cannot overwrite that newer input observation.
Input is validated before any state, speed, or velocity observation is committed.
The existing pose-plus-feedback operation remains a separate transaction boundary.

Intended movement is not derived from physical velocity: a character can request
movement while stopped by the controller or moving under explicit Physics-state
velocity. Actor commands update their own observations and, once accepted, the
root observations in global command order. Root-owned input and sequence fields
cannot be replaced by stale Actor overlays during synchronization.

The implementation retains two small vectors and one sequence per observed
Humanoid. It adds no world clone or new feedback queue. Unknown initial input is
not inferred from a nonzero MoveDirection alone; a known zero direction can yield
zero intended velocity without needing a speed. MoveTo observations update on the
prediction tick. Swimming, flight, full native scheduling/clone parity, live-server
acceptance, Windows execution, and RSS benchmarks remain separate work.


---

# joint poses

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/joint-poses

`C0` and `C1` now move the connected branch in Rust while its assembly root stays
fixed. Unchanged branches keep their observed relative poses, including
WeldConstraints. Re-enabling, connecting, reparenting or replacing a joint settles
the newly active branch at the next simulation phase.

`Motor6D.Transform` is readable as soon as it is assigned. Its pose is applied as
one batch after `PreSimulation` and before `PostSimulation`/`Heartbeat`. Repeated
assignments use the last target. An immediate offset edit uses the last applied
transform while a newer target is pending. The root VM and Actors share the same
frame order and bounded scheduler. Ordinary `task.wait` sleepers resume after
the batch; callbacks that yield or exhaust their CPU slice resume later.

Position, Orientation and Rotation edits move only the selected part and rebase
its active joint offsets. CFrame assignment still moves the whole rigid assembly.

Received joint edits solve together before callbacks. Explicit part CFrames in
that receipt take precedence, and the initial snapshot stays authoritative.
Derived part properties report `derived_received`; they do not produce authored
mutation rows. Missing required frames stay unavailable. A bad later joint
rejects the complete pose batch, keeping all parts at their previous poses.
`joint_pose_errors` reports deferred failures. A failed motor target remains
readable and can be assigned again after its missing data or budget is repaired.

Actor offset edits check their input poses, topology, root-selection inputs and
received sequence before replay. Motor checkpoints solve against current root
poses, so an earlier physics move is preserved. Rejected commands discard the
Actor's speculative poses. Other Actor VMs receive resulting property events.

## limits

This adds local kinematics for Weld, Snap, ManualWeld, Motor and Motor6D. A legacy
Motor with an unknown or nonzero CurrentAngle remains unsupported. KeyframeSequence
sampling is covered in [animation-poses.md](https://docs.rove.wtf/notes/animation-poses.md). AnimationConstraint
rigs, dynamic constraint forces and server movement acceptance remain unfinished.
The graph's deterministic cycle and root-tie rules
have not been compared with native Studio.

A batch is limited to 4,096 joints and 4,096 connected parts. Existing mutation,
VM memory and task budgets still apply. Deferred error history is capped at 128
entries per output batch. The implementation uses portable Rust and the official
Luau VM; Windows CI runs the same regression suite and packaged smoke script.

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/joint-poses-smoke.luau --json
```

The smoke script returns 18 checks. Rust tests also cover received batches,
partial metadata, stale Actor commands, callback phases and atomic budget failure.
Timing and root behavior follow the documented contracts for
[JointInstance](https://create.roblox.com/docs/reference/engine/classes/JointInstance)
and [Motor6D](https://create.roblox.com/docs/reference/engine/classes/Motor6D).


---

# Linked part colors

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/part-colors

For BasePart instances, reading `BrickColor` now derives the nearest named color
from the known `Color`. Assigning `BrickColor` writes its palette RGB through
the normal `Color` setter. Clones therefore retain the actual color, and Actor
replay uses one revision-checked Color mutation. `BrickColorValue.Value` and
other unrelated value objects keep their own behavior.

The conversion reuses the pinned BrickColor palette and the existing sum of
absolute channel distances, matching the documented
[BrickColor constructor](https://create.roblox.com/docs/reference/engine/datatypes/BrickColor).
The relationship between the two part properties is described in the
[BasePart reference](https://create.roblox.com/docs/reference/engine/classes/BasePart).
The reset/default APIs derive BrickColor's default from the existing constructor
Color default. Missing received color data stays unavailable; a received
BrickColor alone does not invent an exact Color3.

Local writes and received public or wire color changes notify BrickColor
listeners when the closest palette entry changes. A small RGB change that stays
within the same palette entry still changes Color but does not produce another
BrickColor event. Root and Actor VMs share the comparison logic. Generic Changed
listeners can therefore receive BrickColor in addition to Color; callback order
between different properties is not a native scheduling guarantee.

No extra BrickColor override or persistent per-part color cache is stored.
Palette comparisons for notifications are skipped when neither Changed nor the
specific BrickColor signal has receivers. The ordinary property planner keeps
borrowed input values, and movement-only receipts do not scan color listeners.

Verification uses authored offline fixtures with the official Luau VM, including
received subclasses, Actor writes, clone/reset behavior, unknown data, invalid
local writes, waiters, and palette-stable color changes. No Studio instance was
connected for native comparison. Fresh game-server behavior, Windows execution,
and peak process RAM are not established by this pass.

The three-channel BrickColor constructor accepts mixed integral and fractional
numbers, matching its documented numeric arguments. Regression coverage compares
125 RGB combinations and all 128 palette colors against the Color3 overload.


---

# Local physics observations in Actor scripts

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/engine-pose-observations

The character-pose and owned-body feedback adapters now forward validated engine
observations to existing Actor VMs. Previously, a root script could read the new
position while an Actor retained an older script override.

Each adapter runs its existing validation and commit path, then forwards the
committed fields to existing Actors. Physics-driven BasePart changes deliberately
emit neither Changed nor GetPropertyChangedSignal. This follows the documented
[Object signal limitations](https://create.roblox.com/docs/reference/engine/classes/Object#GetPropertyChangedSignal).
Scripts can read the current pose from simulation callbacks or ordinary queries.
The whole batch is written before dependent attachment and joint observations
are refreshed. This corrects an earlier implementation and test expectation that
emitted BasePart property signals for physics feedback.

Character updates cover CFrame, Position, Orientation, and Rotation. Owned-body
updates also cover AssemblyLinearVelocity and AssemblyAngularVelocity. The
existing character, ownership, source-revision, and batch-validation checks remain
in force. Rejected or stale batches publish no pose notifications. Engine
observations use the engine property path and do not become script-authored
movement mutations.

Observation storage is temporary and bounded by the existing 32-part batch limit.
The adapter visits existing Actor VMs directly; it does not add a persistent
receipt queue or copy the full world. Actors that are created later inherit the
current root world through normal initialization.

Tests use the official Luau VM, synthetic engine feedback, and the offline
400-step moving-target orbit. They cover existing Actor overrides, silent physics updates, repeated observations, multi-part visibility,
attachment updates, owned-body velocity, and stale/rejected input. These checks
do not establish live-server acceptance, Windows execution, exact native physics
signal scheduling, or a measured RAM reduction. The session's combined pose and
Humanoid-feedback command remains two separately validated operations.


---

# Local WalkSpeed changes

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/walk-speed

Writing the current local character's Humanoid.WalkSpeed now queues a movement
setting alongside Move, MoveTo, state changes and velocity writes. The predictor
uses the captured speed after validating the current character and received
ownership. Setting zero stops the normal horizontal walk controller. Physics
state still bypasses that controller, so WalkSpeed does not erase an explicitly
assigned free-motion velocity.

The setter accepts finite numbers from 0 through 10000, matching the existing
predictor's supported range. Type, range and queue-capacity checks happen before
the property changes. Other Humanoids retain ordinary local property writes;
this feature does not simulate their movement.

The speed persists across empty ticks, unrelated received updates and pose
corrections. A fresh received WalkSpeed observation supersedes it, even when the
received number repeats an older value. Sparse per-property revision metadata
makes that distinction without retaining a second world. An intent records the
VM's received sequence, so delayed commands from before that observation cannot
restore an obsolete speed. A later script write can override the new observation.

Replacing the character or Humanoid, or losing and then regaining received
ownership, resets the predictor to received settings. Actor writes follow the
same ordered merge and replay-suppression path as other movement commands.

The documented meaning of WalkSpeed and zero-speed behavior comes from the
[Humanoid API](https://create.roblox.com/docs/reference/engine/classes/Humanoid#WalkSpeed).
Tests use the official Luau VM and compact shared world fixtures. They do not
establish fresh live-server acceptance, native controller parity, Windows
execution, or a peak-RAM measurement. Workspace.Gravity uses its separate
[persistent Workspace setting](https://docs.rove.wtf/notes/local-gravity.md).


---

# Local Workspace gravity

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/local-gravity

A script write to Workspace.Gravity now affects the detached local character
solver, including free fall and JumpHeight-based jumps. Gravity commands share
the ordered movement queue with jumps and velocity writes. For example, a jump
between two gravity changes uses the first value for its launch calculation and
the second value for subsequent falling.

The setting belongs to Workspace rather than a particular Humanoid. It can be
accepted while the local player has no character, survives respawn, and remains
available after ownership is lost and reacquired. None of those cases permit
simulation without the existing received ownership, anchoring, streaming and
character checks. Settings do not carry into a different session scope or
Workspace.

Only one local gravity setting is retained. It records the received Workspace
value and its sparse property revision. A fresh server gravity receipt replaces
it, even if the number is unchanged. Queued writes captured before that receipt
are rejected; a later script write may set a new local value. Unrelated received
changes do not erase the setting.

Actor writes merge into the same command order. Journal replay suppresses extra
commands. Type, finite-range and queue-capacity validation occurs before the
local property changes. The supported solver range is 0 through 1000000;
negative gravity is not implemented by this solver.

This connects the [Workspace Gravity property](https://create.roblox.com/docs/reference/engine/classes/Workspace#Gravity)
to the existing character predictor, not to a general rigid-body world. Received
world values remain unchanged. Feedback exposes the predicted character motion,
and reports include active gravity and the accepted-gravity-write count.

Tests cover real Luau and Actor commands, fall position and velocity, feedback,
pre-character settings, respawn, ownership loss, ordered jumps, server
corrections, stale queued writes, invalid targets, session changes and queue
exhaustion. Live server acceptance, native Roblox parity, Windows execution and
peak RAM have not been verified for this change.


---

# model pivots and bounds

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/model-pivots

The Rust host implements `GetPivot`, `GetBoundingBox`, `GetExtentsSize` and
`GetPrimaryPartCFrame`. `PivotTo` now honors `PivotOffset` and model pivots,
including nested models, parts parented beneath parts, and cameras.

```lua
local pivot = model:GetPivot()
local box, size = model:GetBoundingBox()
model:PivotTo(pivot * CFrame.new(0, 5, 0))
```

A part's pivot combines its CFrame and PivotOffset. A model with a PrimaryPart
uses that part's pivot. A new model without a primary part initially follows
the center of its contents; setting WorldPivot or using PivotTo ends that
automatic behavior. Empty models have zero bounds and can still be moved.
Bounding boxes use the pivot's orientation and all descendant part extents.

WorldPivot edits change the pivot without moving geometry. Clones preserve
whether the source pivot was automatic or explicitly set, including an explicit
identity. Legacy TranslateBy preserves untouched automatic pivots and moves
explicit pivots along with their parts. SetPrimaryPartCFrame continues to target
the primary part's CFrame rather than its offset pivot.

PivotTo validates all targets and calculated transforms before committing a
batch. Changed callbacks then see all moved parts; Position, Orientation and
Rotation notifications are suppressed for this operation while CFrame
notifications remain. Actor moves use one journal batch with per-node revision
checks. If a target changed in the root world, the entire stale Actor batch is
rejected rather than partially applied.

Repeated model moves reuse numeric relative transforms. Cache entries are
invalidated by actual pose or hierarchy changes, and received creates, property
updates and removals are visible to the next query. Automatic nested pivots fold
their bounds from children to parents in one pass.

## bounds on work and storage

Traversal accepts at most 100,000 nodes. Numeric pivot caches retain up to
64 models and 4 MiB per VM, with least-recently-used eviction; a single model
larger than that cache budget returns an error before moving. Evicted entries
are rebuilt from current transforms when next used. Ordinary host VM, task,
response and mutation limits still apply.

A root transform batch accepts up to 8 MiB of encoded mutations and at most
16,384 pending journal rows. Actor journals retain their aggregate 1 MiB / 4,096
row limits, and each Actor batch accepts at most 4,096 targets. These are
component budgets, not a total-process RAM claim. Long
animations should yield or submit updates over multiple host ticks so mutation
output is drained within the normal response limit.

Received CFrame, Size, PrimaryPart and pivot metadata must be available when
needed. Missing fields are errors; a dormant, unreceived WorldPivot is left
unknown when a known PrimaryPart supplies the effective pivot. These methods
update local world state and author local mutations. They do not establish
server physics ownership or native Roblox solver parity.

Reference: [Model](https://create.roblox.com/docs/reference/engine/classes/Model),
[PVInstance](https://create.roblox.com/docs/reference/engine/classes/PVInstance),
[BasePart](https://create.roblox.com/docs/reference/engine/classes/BasePart).

## verification

```sh
cargo test --locked --manifest-path rust-client/Cargo.toml --test model_pivots
rove run --snapshot tests/fixtures/world_snapshot.json --script examples/model-pivots-smoke.luau --json
```

The real-Luau tests cover analytic rotated bounds, pivot offsets, cloning,
received updates, empty and nested models, event visibility, invalid-input
rollback and 800 moves across persistent runtime calls. Actor regression tests
exercise atomic merge and stale-target rejection. Windows CI also runs the
12-check smoke script from the release package.


---

# model scaling

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/model-scaling

`Model:ScaleTo(factor)` and `Model:GetScale()` run in the Rust host with the
official Luau VM. The factor is absolute: `ScaleTo(2)` twice leaves the model at
twice its original size. `Model.Scale` remains an editor-only property.

```luau
local model = Instance.new("Model", workspace)
local part = Instance.new("Part", model)
part.Anchored = true
part.Size = Vector3.new(2, 3, 4)
model:ScaleTo(2)
assert(part.Size == Vector3.new(4, 6, 8))
model:ScaleTo(1)
```

The Rust implementation handles:

- part positions and sizes around automatic, explicit, or primary-part pivots;
- pivot offsets, attachment/bone local frames, joint offsets and Motor6D transforms;
- nested model factors and explicit pivots;
- file-mesh dimensions and primitive-mesh offsets;
- sound distances, particle sizes/speeds/acceleration, beam and trail dimensions;
- Humanoid dimensions, movement speeds and jump properties;
- measured length, force, torque, stiffness and damping rules for supported
  BodyMovers and constraints, including finite and infinite force limits.

Each changed field retains its original value and the factor at which it was
recorded. Scaling back restores that value exactly. Independently edited or
new descendants start a new baseline at the current factor. Cloning remaps the
baselines into the clone; changing the clone does not alter the original.

Geometry, canonical factors, cache state, and mutation rows commit before
callbacks. Invalid numbers, overflow, unavailable required geometry, and exhausted
budgets leave them unchanged. Spatial queries and mass calculations read the
resized local geometry. This does not establish server-authoritative scaling or
add constraint simulation.

Actor VMs send a bounded scaling command with a descendant/revision read set.
Root replays the planner in order and rejects stale geometry, changed membership,
or received-world revisions. Actor clones transfer their baseline at creation,
rather than borrowing a later state. Part CFrame edits also use atomic pose
batches so their derived Position/Orientation/Rotation writes do not conflict
with their own replay.

Baseline accounting is capped at 8 MiB per world, including serialized entries
and an allowance for containers. Actor journals retain their aggregate 1 MiB /
4096-row limits. Immutable cache entries are shared across VM forks. These are
data-structure budgets, not a process RSS measurement.

## limits and evidence

Animator descendants are rejected until skeletal pose scaling is integrated.
Terrain and unsupported mesh/constraint subclasses are also explicit errors.
Received models need known canonical scale and required geometry; unavailable
snapshot fields are not replaced with invented defaults. This change scales
attachment local frames; it does not add the missing independent attachment
world-transform API.

The tests replay 453 property observations from the saved Studio
`0.745.0.7451137` physics capture, plus regressions for exact restoration, clones,
edits, bounds, mass, callbacks, rollback, Actor replay and ownership conflicts.
The capture and its probes are in `rust-client/tests/fixtures/model-scaling/`.
Those are historical reference observations, not a new Studio or live-server test.

The Windows workflow builds and tests the same Rust code using MSVC, then runs
this 15-check script from the release package:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/model-scaling-smoke.luau --json
```

API semantics: [Roblox Model reference](https://create.roblox.com/docs/reference/engine/classes/Model#ScaleTo).


---

# MoveTo completion events

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/move-to-completion

The local character predictor reports an arrival as `MoveToFinished(true)` and
an eight-second timeout as `MoveToFinished(false)`. These results reach both
ordinary Luau callbacks and signal waiters, including those in live Actor VMs.
The behavior follows the [documented event contract](https://create.roblox.com/docs/reference/engine/classes/Humanoid#MoveToFinished).

Each result carries its originating movement sequence. The feedback transport
deduplicates repeated observations and retains discrete completion results
separately from its two coalesced pose slots. Delivery waits for the corresponding
world revision. Replacing intermediate poses therefore cannot erase intermediate
completion events. Events for a replaced Humanoid are discarded instead of being
sent to the replacement character.

At most 256 undelivered completion results are retained. Overflow is an explicit
error before the new result or pose is accepted; existing results remain queued.
After draining, the rejected result can be submitted again. The runtime reports
the pending count as `physics_move_to_events_pending`. No complete world copy or
unbounded event history is added.

The Luau feedback handler validates all result rows before applying observations.
Rows require increasing positive sequences and boolean results. Each VM tracks
its own delivered sequence on the Humanoid, so repeated feedback does not fire
the event twice. Root and Actor callbacks receive the same ordered booleans.

`MoveTo(location, part)` now retains a BasePart reference and transforms the
offset by that part's current received position and rotation on each prediction
tick. The newest received CFrame or ReplicationPV supplies the pose. Omitting
the part, or passing nil, restores a world-space destination. The method also
writes WalkToPoint and WalkToPart so Luau can inspect the requested destination.
It validates arguments and queue capacity before these property writes. Actor
commands carry the part reference through the existing ordered merge path.

For received targets the predictor requires a BasePart inside the character's
received Workspace with a valid pose. Missing, removed, reparented-out, or malformed targets
stop steering; the original eight-second deadline keeps running. A usable target
can resume steering before that deadline. This is a conservative unavailable-data
policy, not a verified claim about native destruction behavior. One bounded part
identifier is retained; no target-world clone or per-tick node scan is added.

Local target edits now reach steering too. After script work and Actor merges,
the runtime samples the one active target and sends a changed pose through the
bounded movement queue. Locally created BaseParts are supported when their local
ancestry reaches the character's Workspace. Translation and rotation both affect
the destination. Local detachment or destruction sends an unavailable observation
and stops steering; receiving a new pose alone cannot reattach that target.

Each observation identifies its original MoveTo sequence and target. It cannot
restart the eight-second deadline, revive a canceled request, or change character
ownership. A newer received pose supersedes an older local pose, including an
equal-value receipt. Scripts may intentionally assign the local pose again after
that receipt. Unchanged observations are suppressed; a full queue defers sampling
until capacity returns and then forwards the latest target state. There is one
bounded watcher and one pose, without a world copy or history of target motion.
Received targets still require valid received ancestry; locally reparenting a
received part from a different Workspace is not a substitute for that evidence.

Changing WalkToPoint or WalkToPart on the local Humanoid now queues an ordered
cancellation. The assignment alone does not start a new MoveTo, and assigning
the same value does not cancel or reset its deadline. A later MoveTo can start a
new request in the same command batch. Manual Move input is unaffected when no
MoveTo is active. Values and movement capacity are checked before the property
write; edits on other Humanoids remain local property changes.

Actor destination edits follow the same merge and forwarding path, without
generating another cancellation when their property journals replay. A valid
character Model:PivotTo cancels earlier MoveTo requests while preserving a later
request in the same batch. A pivot rejected by the received-root check cannot
cancel the active request. Canceled requests no longer generate a later timeout;
this patch does not assert native parity for cancellation event timing.

This does not add pathfinding, general NPC simulation, or native parity for all
cancellation conditions. [Direct root CFrame assignments](https://docs.rove.wtf/notes/root-transforms.md)
now use the same cancellation path as accepted character pivots. Received
destination property changes remain a gap in this predictor's MoveTo handling. Arrival still
uses the existing horizontal threshold. An arrival is a locally predicted result,
not proof that the server accepted the movement. Live Roblox, Windows execution
and peak-RAM verification are separate gates.


---

# Part and assembly mass reads

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/part-mass

`Mass` and `GetMass()` use the same resolver. A local geometry or density edit
recomputes both, so an old snapshot Mass cannot override the new method result.
Received mass observations remain usable until a newer physical input or local
edit makes them stale, including observations for meshes whose geometry is
unavailable. New material inputs similarly expire old effective density data.
Roblox documents these two APIs as equivalent in the
[BasePart reference](https://create.roblox.com/docs/reference/engine/classes/BasePart#GetMass).

When a received primitive has no Mass observation, the host can derive it from
known size, shape, and density. Custom physical properties take priority;
otherwise an available effective CurrentPhysicalProperties observation supplies
the density. Material alone is insufficient for a received part because custom
materials and material overrides can affect it. Local primitives retain the
existing standard-material defaults. Unknown custom material density produces
an error.

AssemblyMass and AssemblyCenterOfMass can use these part calculations when the
assembly observations are absent. The existing rigid graph, anchoring, massless
and root-selection rules still apply. Local weld edits invalidate old assembly
observations through both local and shared received endpoints, including the
assembly a retargeted joint detached from. Missing assembly data remains an error.
Primitive centers are derived when absent, and received centers accept finite
negative and zero coordinates. Point-velocity queries benefit from the assembly
center fallback.

`CurrentPhysicalProperties` uses that effective-property resolver too. It returns
PhysicalProperties userdata, gives per-part custom values priority, and rejects
writes. CustomPhysicalProperties accepts PhysicalProperties or nil. Legacy
five-component received values decode into the six-component runtime value with
the existing zero acoustic default; malformed observed ranges remain errors.

`PhysicalProperties.new(Enum.Material)` and local material calculations share
43 mechanical defaults from Roblox's [published material table](https://create.roblox.com/docs/parts/materials#default-physical-properties).
The five documented components are captured in a source-attributed test fixture.
This also supplies the previously missing Slate density. The table omits acoustic
absorption; the implementation retains the numeric constructor's zero default,
which is not a verified native material acoustic value. Air/Water defaults are not implemented. Received parts can also resolve explicitly observed material configuration. An
incomplete received world does not establish the absence of material overrides.

Calculations run on demand without a new world cache. Existing primitive volume
models are retained; mesh/union mass is not approximated from a bounding box.
A bounded dependency history expires received Mass/CurrentPhysicalProperties
reports after relevant catalog changes, including rename and removal. These changes do not
add a force solver.

`Changed` (with `Mass`) and `GetPropertyChangedSignal("Mass")` now notify
subscribers when a known resolved mass changes. Local size/density edits,
model scaling, received property batches and Actor replay use the same resolver
as mass reads. Direct received part-property batches preserve intermediate changes, even if
their final mass equals the initial mass; callbacks read the committed world.
Material catalog changes notify parts whose mass is derived from the catalog
after the committed batch; their
intermediate dependency changes can coalesce. Repeated
equal values do not notify. Unknown mass does not produce a fabricated value or
notification. No derived `AssemblyMass` change signal is added, matching the
[documented distinction](https://create.roblox.com/docs/reference/engine/classes/Object#Changed).

Local observers retain only weak world references and one mass value per
subscribed part, with a 4096-entry limit per VM. Disconnected/destroyed observers
are pruned on refresh. Received comparisons are temporary and limited to touched,
observed parts. Only the fixed motion and mass dependency fields acquire new
revision metadata; unrelated properties do not.

Tests use the official Luau VM on macOS, including ordinary and shared storage,
Actor reads, received updates, local edits, known observations and invalid data.
There is no fresh live-server, Windows, native mass comparison or RSS result.

## Material service bindings

`GetMaterialVariant`, `GetBaseMaterialOverride`, and `SetBaseMaterialOverride`
operate on the current world. Lookup matches name and BaseMaterial beneath the
service, including nested folders, and follows rename/reparent/destruction.
Duplicate matches use received order; native duplicate selection is not pinned.
The 40 override fields listed in the [MaterialService reference](https://create.roblox.com/docs/reference/engine/classes/MaterialService)
are accessed through methods; direct script reads and writes remain unavailable.
An explicitly missing received override field remains unknown, while a new local
service begins without overrides.

For authored parts, physical resolution now follows per-part custom properties,
a named variant's custom properties, the base-material override's custom
properties, then the built-in defaults. Nil variant properties inherit. Catalog
changes update reads and derived Mass notifications, including Actor replay and
received material changes. Received parts without a usable effective-property
report can now follow the same catalog when their Material, MaterialVariant,
and nil CustomPhysicalProperties are explicitly known. A matching named variant
with custom data does not require a base override observation. Falling through
to the base material requires a known override field, even if GetService created
a local service. Missing named variants remain unknown until initial replication
is marked complete. Known empty overrides or known nil variant properties permit
built-in defaults. Reads resolve current data on demand without another cache.

Received Mass/CurrentPhysicalProperties reports retain priority until a relevant
catalog change supersedes them. Dependency stamps distinguish base overrides
from named variants. An explicit named custom value does not depend on the base
override; per-part custom values bypass catalog dependencies. Unrelated materials
keep their reports, including meshes whose geometry cannot be derived. When
material inputs are unknown, report freshness cannot be established after a
catalog change.

Received edits carry the sequence of their actual material or hierarchy
inputs, so a newer report can become usable again. Local edits remain dirty
until corresponding received configuration replaces them. Rename, reparent,
creation and removal retain invalidation history even after the old entry is
gone. Failed received transactions do not commit history. Actor forks share the
history until a change requires a copy; synchronization preserves active local
differences. Duplicate variants retain the existing received-order selection.

History retains at most 4096 keys and 256 KiB of variant-name bytes per distinct
world history, not copies of part data. Temporary catalog comparisons use
fingerprints, preserve packed unrelated world data, and run only for potentially
relevant edits. Overflow conservatively expires older reports; local overflow
keeps catalog-dependent reports unavailable for the rest of that world lifetime.
These are resource limits, not Roblox limits. Catalog queries can still derive
known supported physical properties within their own bounds. No new peak-RAM
measurement is claimed.

For a batch containing both part and material inputs, only parts with a planned
Mass notification have their observer baseline silently synchronized. An equal
Size receipt therefore cannot hide a material-driven Mass notification. Catalog
notifications use the committed result; intermediate catalog edits can coalesce.
The runtime does not yet retain constructor provenance to distinguish all native
non-explicit PhysicalProperties values from numeric authored values.

Lookup retains no second material catalog payload; the separate bounded history
retains only dependency keys and change stamps. It scans headers and reads candidate
variants, with limits of 4096 variants and 1024 ancestors per query. These checks
are resource limits, not native engine limits. No new live-server, Windows or
native material comparison is claimed.

## Assembly observation freshness

AssemblyMass and AssemblyCenterOfMass now compare their observation revision
with the physical inputs of each current rigid member and that member's
material dependency history. Received size, density, mass, massless, anchoring,
root-priority and root-name changes expire older observations. Center reads also
track local-center and pose changes; a pose change alone does not expire the
assembly's mass observation. Newer observations regain priority. Queries still
use the current rigid graph and the existing root/anchored/massless rules.

CenterOfMass observations expire after geometry changes (Size or Shape), but
remain valid across uniform density or material edits. This preserves a known
mesh center without inventing mesh geometry. Unknown changed geometry remains
an error. Point-velocity queries use the refreshed assembly center.

Mass, CenterOfMass, AssemblyMass and AssemblyCenterOfMass reject script writes,
matching their read-only API definitions in the [BasePart reference](https://create.roblox.com/docs/reference/engine/classes/BasePart).
Assembly observations reject invalid vectors and negative/nonfinite masses;
positive infinite assembly mass remains supported for anchored assemblies.

The shared store stamps only the additional assembly/center and root-selection
fields needed for these comparisons. No new per-part cache is retained. Offline
coverage includes ordinary/shared storage, Actor reads, mixed old/new reports,
unrelated assemblies, mesh centers, point velocity and metadata rollback.
Received rigid-joint and hierarchy changes now use the topology history described
below to expire observations for former as well as current members. No fresh native, live-server, Windows or peak-RAM result is claimed.

## Received assembly topology

Before and after a relevant received transaction, the host uses the same rigid
graph builder as script queries. It compares connected membership, retains
revision stamps for affected part IDs, and covers both former and new components.
Retargeting, enabling/disabling, creation/removal, ancestry changes and anchored
splits can therefore expire old AssemblyMass/AssemblyCenterOfMass observations.
A redundant edge removal that leaves membership unchanged preserves reports.
Independent components use their own relevant receipt sequences; a later unrelated
change in the same batch does not expire a newer report for another component.

Server confirmation of a local detach keeps the old observation stale even when
the effective graph already looked detached before the receipt. Confirmed joint
removals are distinguished from local Destroy operations so fresh reports can be
used again. Both topology stamps and removal confirmations roll back on a failed
received transaction. Actor worlds share the committed history; current local
joint edits retain the existing authored-state checks.

The graph can read a borrowed world directly, avoiding a cloned world just for
comparison. History uses shared IDs and copy-on-write storage, retaining at most
8192 combined part stamps/removal confirmations and 512 KiB of ID bytes. Transient
capture is limited to 4096 joint candidates, 8192 referenced parts and a bounded
identity-byte preflight. Overflow conservatively expires older reports globally;
newer reports remain usable. These are implementation limits, not native limits.
Regular pose traffic does not build topology snapshots.

Offline tests cover ordinary/shared storage, Actor reads, retargeted chains,
ancestor moves, deletion, local confirmation, redundant cycles, independent batch
ordering, rollback, packed unrelated parts and bounded history. Native/live,
Windows and peak-RAM verification remain outstanding.


---

# part collision queries

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/spatial-queries

The Rust host implements `WorldRoot:Shapecast` and `WorldRoot:GetPartsInPart`
on Workspace and WorldModel. Scripts can sweep a part through a scene or find
parts intersecting its occupied volume. Both use the current world catalog,
including received creates, property updates, removals and local edits.
Nested WorldModels have separate collision worlds.

```lua
local hit = workspace:Shapecast(character.HumanoidRootPart, Vector3.new(0,-8,0))
if hit then
    print(hit.Instance, hit.Distance, hit.Position, hit.Normal)
end

local params = OverlapParams.new()
params.ExcludeInstances = {character}
for _, part in workspace:GetPartsInPart(sensor, params) do
    print(part.Name)
end
```

Shapecast excludes the source part and ignores candidates already touching
or intersecting it at the start. Optional CFrame and Size overrides affect only
the query; they do not mutate the source or fire property signals. RaycastParams
Margin expands the source by a constant distance, while SizeGradient scales its
geometry over the sweep. Zero sizes are accepted for hypothetical queries.
GetPartsInPart requires its source to belong to the queried WorldRoot; a sweep
may use an unparented template from the same runtime.

Queries apply include/exclude and legacy descendant filters, collision groups,
CanQuery, RespectCanCollide and BruteForceAllSlow. OverlapParams additionally
supports MaxParts and Tolerance. Shapecast returns the first contact as a
RaycastResult, including the target, travel distance, target contact point,
surface normal and material.

## geometry and limits

Boxes, balls/ellipsoids, cylinders, wedges and corner wedges use their oriented
convex geometry. MeshPart/union queries require decoded `triangle_mesh`
CollisionGeometry already present in the world. Closed manifold meshes support
containment and cavities using odd/even shell parity; open meshes represent
surfaces. The host does not retrieve mesh assets, cook convex decompositions,
or infer collision geometry from an asset ID or bounding box.

Shapecast also queries received voxel and triangle Terrain geometry and honors
IgnoreWater. GetPartsInPart returns BaseParts and does not return Terrain.
These queries are local observations; they do not move a character or send
physics updates to a server.

Each query retains the source and at most one decoded candidate. There is no
persistent duplicate scene mesh cache. Limits are 100,000 catalog nodes,
65,536 vertices and 131,072 triangles per decoded mesh, and a shared bounded
geometry-work budget. Shapecast limits travel to 1,024 studs and expanded size
to 512 studs per axis. Missing geometry, invalid receipts, nonconvergence and
exhausted work budgets produce errors, not fabricated hits or misses. Large
mesh pairs can reach the work budget before all triangles are compared.

The implementation follows the documented API shape and has analytic and
real-Luau regression tests. It has not been differentially validated against
Roblox's native collision solver. Self-intersecting/nonmanifold meshes,
native mesh cooking, smooth Terrain interpolation and numerical edge cases
can differ from Roblox.

Reference: [WorldRoot](https://create.roblox.com/docs/reference/engine/classes/WorldRoot),
[RaycastParams](https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams),
[OverlapParams](https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams).

## local verification

```sh
cargo test --locked --manifest-path rust-client/Cargo.toml --test part_queries
rove run --snapshot tests/fixtures/world_snapshot.json --script examples/spatial-query-smoke.luau --json
```

The smoke script creates and destroys its own WorldModel and runs 12 checks.
Windows CI runs the same integration suite, builds the release package and
executes the bundled smoke script with `rove.exe`.


---

# Partial movement input

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/analog-movement

The horizontal movement controller now preserves Move input strength below one.
At WalkSpeed 32, an X input of 0.25 requests 8 studs per second instead of 32.
Vectors longer than one are capped, so diagonal input cannot exceed WalkSpeed.
Vertical input remains ignored by this walking controller. The same rule is used
by the standalone movement integrator.

Camera-relative input uses the captured camera's horizontal heading. Its pitch
does not reduce input strength. When looking vertically, the captured right axis
provides a horizontal heading. The frame is still validated before use, and
changing CurrentCamera after submitting a command does not change that command.

Humanoid and Player Move calls, including Actor commands, use this path. Existing
Physics-state and explicit-velocity handling are unchanged. MoveTo still uses
full walking speed outside its arrival threshold.

Roblox documents slower movement for partial thumbstick input in the
[WalkSpeed notes](https://create.roblox.com/docs/reference/engine/classes/Humanoid#WalkSpeed).
This implementation preserves that input strength in the current local solver;
it does not establish native parity for controller acceleration, unusual camera
roll, swimming, flight, or moving platforms.

Verification covers real Luau commands through the shared-world predictor,
actual position/velocity results, Running-speed feedback, Actor ordering,
captured camera orientation, vertical-camera fallback, and fixed-step local
integration. No Studio instance was connected for native comparison. There is
no fresh live-server, Windows-execution, or peak-RAM result.


---

# Physics checks against shared world data

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/shared-physics-authority

Owned-body feedback now reads ownership, anchoring, assembly-root references,
Player.Character, and joint/constraint references through the common world
property reader. That reader handles local overrides, compact shared received
records, and ordinary snapshot properties consistently.

Previously these checks read the older property map directly. A compact record
could therefore lose its owner from the check and reject a valid update. When a
local owner override was present, the same mistake could hide received anchoring,
character membership, or a connection and incorrectly accept an isolated-body
update. Some reference checks also preferred an old received value over a newer
local override.

The change preserves the isolated-body channel's existing limits and checks:
the body must have the expected owner, live under Workspace, be unanchored, and
be outside player characters and joint/constraint assemblies. Unknown ownership
is not treated as local ownership. Source-revision fences remain in place, and
the entire batch is validated before any body is moved.

Regression tests exercise both accepted and rejected shared-world feedback,
local reference additions/removals in both storage forms, and a mixed-authority
batch. The Luau integration test accepts feedback using shared received ownership
and rejects it after a received owner change. A 1,000-part fixture checks that
unrelated shared parts remain unmaterialized; this is not a live RSS benchmark.

The tests use the official Luau VM and local fixtures on macOS. They do not prove
fresh live-server acceptance or Windows execution. This change does not broaden
the isolated-body channel to other part classes or connected assemblies.


---

# Player and character lifecycle

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/player-lifecycle

The Rust host now derives `Players.PlayerAdded`, `Players.PlayerRemoving`,
`Player.CharacterAdded`, and `Player.CharacterRemoving` from committed world
updates. Scripts can wait for a character and then its parts:

```lua
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
local root = character:WaitForChild("HumanoidRootPart", 10)
if root then print(root.Position) end
```

- Existing snapshot members are initialized silently. Scripts should enumerate
  `GetPlayers()` and check `Character` when attaching to an existing session.
- A Character reference can precede its Model. The host waits for the real Model
  and cancels that pending notification if the reference changes or the Player is
  removed. It does not require the Model to have a parent, Humanoid, or root part.
- Respawns preserve removal/addition order, including several changes in one
  receipt. Repeated values, repeated full records, and stale receipt sequences
  do not cause extra lifecycle events.
- Rejected world transactions publish no lifecycle effects. The event plan and
  reference tracking commit only after the world update succeeds.
- A reflected lifecycle event accompanying its state change is delivered once.
  Its supplied arguments are retained; departures without a supplied reason use
  `Enum.PlayerExitReason.Unknown`.
- Local writes, membership changes, destruction, and Actor synchronization use
  the same lifecycle rules. Registries and subscriptions remain separate per VM.
- `CharacterAppearanceLoaded` is available as a signal but is not inferred from
  `CharacterAdded`; receiving a Model does not prove its appearance is loaded.

`WaitForChild` checks direct children, returns an existing child immediately, and
otherwise parks the coroutine. Received creation, local reparenting/renaming,
and Actor synchronization can resume it. A supplied timeout returns nil; zero
performs an immediate lookup. Destroying its parent releases a pending wait with
nil. The outstanding waiter limit is 2048 per VM, shared with InstanceHandle
waits. A wait without a timeout that is still parked after five seconds emits, once,
the native warning `Infinite yield possible on 'Workspace:WaitForChild("Name")'`.
It goes through the same console and `LogService.MessageOut` (MessageWarning)
path as `warn`. The frame loop's waiter sweep checks the deadline, so the
warning needs no extra scheduler task per wait.
Cancelled child and InstanceHandle waits cannot be restarted by a later arrival
or timeout. Registration and the shared root/Actor frame loop release cancelled
wait records and their timers, including when no world changes arrive.
Signal waits such as `CharacterAdded:Wait()` also ignore cancelled tasks when
events fire or their source is destroyed. Signal registration and inspection
discard cancelled wait records, so repeated cancellation cannot exhaust the
per-signal connection limit or count as an active waiter.

The lifecycle registry retains only player IDs, parent IDs, and character
references. Ordinary movement receipts skip the lifecycle plan. It retains no
copy of the whole world. Like other host signals, callbacks are scheduled after
the committed update; event arguments preserve transition order while property
reads see the committed world.

The official semantics are documented in Roblox's [Player reference](https://create.roblox.com/docs/reference/engine/classes/Player),
[Players reference](https://create.roblox.com/docs/reference/engine/classes/Players), and
[Instance reference](https://create.roblox.com/docs/reference/engine/classes/Instance#WaitForChild).

## Verification

Local verification on 2026-11-14 passed 129 focused checks, including 12 new
Luau lifecycle/wait tests. A receive-only Jailbreak capture replay applied 9,658
world receipts to the VM and observed 20 PlayerAdded, 4 PlayerRemoving, 30
CharacterAdded, and 14 CharacterRemoving callbacks, with zero observer errors.
The capture contained no explicit lifecycle-event records; these callbacks came
from the received world changes. No captured scripts executed and no packets
were sent. This does not establish a fresh live connection or a Windows run.
The replay started before the final mixed-field precedence correction; that
correction was verified separately by the final Luau regression test.

A second complete replay, including that correction and the root-global/remote
cleanup optimizations, produced the same counts and zero observer errors. Its
debug elapsed time was 774.4 seconds versus 1217.6 seconds previously. This is an
offline replay observation, not a controlled live performance benchmark. The
subsequent waiter-cancellation changes are covered by separate Luau tests and
were not part of that replay binary.

The final cancellation verification passed 135 focused checks: 122 unit checks
and 13 lifecycle/movement integration checks. Regression tests reproduce the
original signal-task restart and connection-limit failures, then verify cancelled
child, InstanceHandle, and signal waits, timer cleanup without world changes,
active callbacks, Actor behavior, and received positions across Luau yields.

`rust-client/tests/player_lifecycle.rs` runs real Luau integration tests covering
spawn waits, delayed references, respawns, rollback, membership, reflected events,
compact shared worlds, Actor isolation, local writes, and child-wait timeouts.
The existing Windows workflow runs all integration tests with `--all-targets`.
A local macOS pass alone does not establish a Windows pass.

`replay_player_lifecycle_capture` is an offline, receive-only replay helper. It
applies decoded receipts to the Rust world and runs a fixed Luau observer. It
does not run captured scripts, send packets, or reuse captured authentication or
integrity data. It reports actual callback counts and observer errors, separately
from fresh live-server verification.

```sh
cargo test --manifest-path rust-client/Cargo.toml --test player_lifecycle
cargo run --manifest-path rust-client/Cargo.toml --example replay_player_lifecycle_capture -- CAPTURE REPORT
```


---

# Point velocity queries

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/point-velocity

The Rust host now implements BasePart:GetVelocityAtPosition(position), including
inherited BasePart classes. It returns the current assembly's velocity at a
world-space point using `linear + angular × (point - centerOfMass)`. See the
[Roblox BasePart reference](https://create.roblox.com/docs/reference/engine/classes/BasePart#GetVelocityAtPosition).

Received parts use their assembly observations. Locally created rigid members
use the existing assembly-root selection and center-of-mass calculation. The
query reads current values each time, including shared received properties and
new observations delivered to Actor scripts. It does not author a movement
mutation or cache a second copy of the world.

Missing linear or angular velocity remains an error. The center of mass is only
needed when angular velocity is nonzero. Input must be a finite Vector3, the
receiver must be a live BasePart, and results outside finite Vector3 range are
rejected. These rules preserve unknown received state instead of inventing a
stationary assembly.

Character physics feedback updates AssemblyLinearVelocity in the root and
existing Actor VMs without emitting BasePart property-change signals. Scripts
can query the value during simulation callbacks. This corrects the earlier
notification behavior to match the documented physics exception.

Coverage includes linear and rotational motion, all three cross-product axes,
local welded assemblies, unknown inputs, overflow, destroyed receivers, Actor
callbacks, shared received updates, and a 1,000-part lazy-storage check. Tests use
the official Luau VM on macOS. Fresh live-server verification, native Roblox
behavior comparison, Windows execution, and RSS measurements are separate work.


---

# Property notifications

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/property-notifications

Scalar received property updates now preserve notification order within a
transaction. Changing a value and then restoring it produces both transitions.
Equal consecutive values and stale retries produce no duplicates, and rejected
transactions publish nothing. The explicit `property` or `key` field overrides
the same key in `fields`, matching the world transaction itself.

`ValueBase.Changed` fires only for `Value` and passes the new typed value. Other
properties on value instances still notify their `GetPropertyChangedSignal`
subscribers. Ordinary `Changed` callbacks receive a property name, and specific
property callbacks receive no arguments, following the
[Object reference](https://create.roblox.com/docs/reference/engine/classes/Object).

The root VM and Actor frame synchronization share the ordered planner. Actor
receipts preserve intermediate values across received and local batches.
`ValueBase` event payloads capture each transition; callbacks that read a property
directly still see committed state because signal delivery is deferred.

Received `Color3uint8` and `CollisionGroupReplicate` updates notify the public
`Color` and `CollisionGroup` properties. The planner compares decoded values:
changing a collision-group ID without changing its name produces no public
notification. Receiving the existing wire value can still produce a notification
when it clears a different local public override. An explicit stored public
property retains its existing precedence over the wire fallback, so a masked
wire update produces no public event. A row containing both names produces at
most one public notification. Raw transport field names are not added to the
received public `Changed` event stream. The public properties are described in
the [BasePart reference](https://create.roblox.com/docs/reference/engine/classes/BasePart).

The planner reads old values for touched keys and borrows incoming values for
comparison and event payloads, rather than copying every target's property map.
Value payloads are converted to Luau only when an enabled callback or waiter
receives them.
Received scalar and BasePart transform notifications no longer require a full
old-node snapshot. Received CFrame rows derive Position, Orientation, and Rotation
using the same conversion as property reads. Intermediate transforms survive a
batch that returns to its initial pose, and Actor VMs receive the same derived
notifications. Equal poses, stale retries, and rejected transactions stay silent.
Explicit aliases in the same received row are subordinate to its canonical frame,
matching public read precedence. Translation alone does not notify rotation.
Session forwarding borrows
received actions until Actor synchronization; it does not clone their payloads
when no Actor VM exists.

Hierarchy, Player.Character, attachment transforms, and joint poses retain their
specialized notification paths. Physics-driven signal frequency, native immediate
callback scheduling, and aliases beyond those named above are not established
by these tests. Shared-world integration also exercises normalized receipts and
projected records through the official Luau VM. This remains offline verification,
not fresh game-server or Windows execution.


---

# received movement

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/received-movement

The Rust live client now routes received app 4 / channel 5 / packet 161 (ISR)
through the world owner and into the Luau worker. These packets previously
fell through the unhandled-packet branch, leaving scripts with the initial
replicated part positions.

Each accepted record updates its own scoped instance ID. Movement and ordinary
replication share the same world/journal sequence. The receiver rejects malformed
packets before changing the world, skips unknown or mismatched instances, and
keeps a per-instance timestamp fence with u32 rollover and instance recreation
handling. It does not manufacture instances or movement acknowledgements.

The decoder supports the traced legacy PV format at all four LODs, including
position, rotation and linear/angular velocity. That format is enabled only by
the received `DebugAdaptivePVCompressor=false` configuration. Unsupported formats
are counted in `instance_state_replication`; they are not guessed.

The runtime projects `ReplicationPV` into `CFrame`, `Position` and velocity reads.
Worker updates clear older local transform overrides in the root and Actor VMs.
Fields projected from a typed PV observation carry a bounded per-action physics
marker, so these updates do not emit BasePart property-change signals. Explicit
CFrame/velocity fields and unrelated property edits retain their notifications.
The comparison state still advances through silent updates, preserving ordered
comparisons with later explicit edits in the same batch. This corrects the
initial implementation and its notification test expectations, following the
[Object signal limitations](https://create.roblox.com/docs/reference/engine/classes/Object#GetPropertyChangedSignal).
The world store stamps the received sequence on the bounded set of motion
properties. This lets shared projections choose newer PV data over an older
explicit pose, and newer explicit edits over older PV data. An explicit frame or
velocity wins a same-receipt tie. These revisions follow the existing world
transaction, including rollback and pinned old views. Unrelated properties do
not acquire new revision entries.

CFrame comparisons use transform components, ignoring PV packet metadata. An
explicit edit to the already-observed pose therefore stays silent.
Shared-world reads derive these values without retaining a second set of
canonical properties. Group timing bytes are preserved by the decoder; no
unverified clock conversion or interpolation is applied.

Regression coverage includes captured PV fields, malformed packets, out-of-order
timestamps, journal backpressure, instance recreation, the live world handler,
and a real Luau sampler that reads separate player roots across `task.wait`.
The sampler runs through both shared-world and ordinary delta delivery. Actor
checks cover old local pose overrides, current reads, mixed physics/property
rows, ordinary local writes, and successive silent and explicit observations.

For receive-only validation against a locally saved capture:

```sh
cargo run --locked --manifest-path rust-client/Cargo.toml \
  --example replay_movement_capture -- CAPTURE.json REPORT.json
```

This streams only received world/configuration/movement records and writes
aggregate movement counts. It makes no connection, sends no captured traffic,
and cannot establish fresh-server acceptance. Live reports expose the same ISR
decode/apply/reject counters.

The initial receive-path verification passed 212 distinct tests. Its original
physics-signal assertions are superseded by the behavior described above. A saved Jailbreak capture
decoded all 1,544 ISR packets without a decode failure: 6,561 records applied,
12 records skipped because their instances were unavailable, and 51 instances
changed position through ISR. Seven player root parts were still present at the
end of the capture; six had recorded movement. These are offline results, not
a new live-session or Windows execution result.


---

# received part movement

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/owned-part-physics

With physics enabled, authored CFrame and transform-alias writes can now queue
physics records for received, locally owned, isolated BaseParts. BasePart:PivotTo
and BulkMoveTo use the same pose path. The own-character controller keeps its
existing sender. Actor-produced isolated-part commands are not yet forwarded.

The VM carries the received creation sequence, world sequence and network owner
with each pose. Locally created parts have no such authority. Before forwarding
effects, a later local anchor, reparent, destruction or joint attachment cancels
pending poses. The received-world owner checks ownership, generation, anchoring,
ancestry, assembly connections and newer receipts again. Other player characters
are excluded.

The sender uses the received class's ISR property table and the negotiated
legacy PV compressor on application 4, channel 5. A local pose-scheduler clock
advances from this session's monotonic intervals. The remote clock offset stays
unknown until there is real delivery-history evidence. Records contain PV only;
they do not fabricate a Humanoid state, root binding, or delivery acknowledgment.
At most 64 authored parts are active. New writes coalesce before the next physics
step, and packets contain at most eight records. A bounded ordered queue keeps
physical poses together with their contact transitions; saturation or a batch
older than 250 ms fails explicitly instead of losing contact history.

Velocities come from decoded or compact received PV fields. A complete received
creation without PV may use the pinned constructor's initial velocities; reports
label that source `local_constructor_initial_state`. Missing, malformed or
unsupported velocity data remains unavailable.

The isolated-box model follows the Python client's `owned_part_dynamics.py`,
`owned_part_simulation.py`, and `owned_part_contacts.py`: elapsed steps are capped
at 250 ms and subdivided at 240 Hz. Gravity and one capped BodyVelocity preserve
momentum across teleports. Static box collisions are inelastic and frictionless.
Bounded initial-overlap correction uses the Python model's stable minimum-axis
choice. Unsupported rotation, angular motion, nearby dynamic or non-box geometry,
non-default collision groups, unknown material mass, and other force classes
remain explicit limitations. This is not Roblox solver parity.

Only a completed supported physical step can produce contact begins/ends against
received anchored Part listeners with TouchTransmitters. Detection uses oriented
boxes and current ownership, creation, CanTouch and Workspace facts. Teleport-only
frames do not produce touches. Loss of authority clears history without inventing
a TouchEnded. Contacts use application 4, reliable channel 7, after the
corresponding pose submission. A physical phase that starts overlapping and
separates during depenetration can emit both begin and end transitions; checking
only the final pose loses that real transient contact.

Python's `owned-contacts-validation.json` and
`wire-v13-cp9-callback-correlation.json` document the earlier successful CP9 path.
They are not evidence that this Rust port passes a live test.

Local anchor/reparent/destroy/joint edits stop previously tracked bodies as well
as pending writes. Local size, collision, material, velocity-controller and
gravity overrides not yet ported to this model also stop it. Predicted
isolated-body feedback to Luau remains separate work; the sender does not
overwrite the authoritative received world.

`owned_part_physics` reports authored writes, prepared records, actual send
returns, coalescing, rejection reasons, velocity sources and dropped records.
A send return is not proof of server acceptance. Unit fixtures compare bytes
against the independent Python codecs and Rust ISR decoder, and compare physics
results against the Python model. Runtime tests exercise actual Luau writes and
later cancellation through the shared received-world bridge. Live suite
completion must be verified separately.


---

# rove executor

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/executor

Headless Roblox executor built on rove's Rust client + the official Luau VM.

```sh
./bin/rove-exec 1818 my_script.luau 20
```

- authenticates with `secrets/roblox-cookie.txt` (`.ROBLOSECURITY`, chmod 600, dir 700)
- joins the place over the real QUIC transport (Roblox's RbxTransport path)
- replicates the world with rove's decoder (83 replication item kinds)
- runs your Luau against the received DataModel with the official VM
- `--lightweight` keeps resident RAM at ~20-45 MB even in 40k+ node places
- `ROVE_TOLERATE_UNKNOWN_SETS=1` (set by the wrapper) keeps sessions alive when
  a rare packet is skipped; the world still replicates normally

Notes:
- scripts run in the client VM; `game`, services, instances, remotes, signals,
  scheduler and live/local physics are available
- `./bin/rove-exec` enables `--physics` by default (pass `--no-physics` to opt out);
  `rove auth` verifies the cookie and `rove join` accepts `--physics` / `--no-physics`
- server-side anti-cheat that rejects non-standard clients can still block joins

## Session results (Nov 21, 2026)

| place | nodes replicated | RAM (resident) | peak | spawned | notes |
|---|---|---|---|---|---|
| 1818 Classic Crossroads | 5,575 | 40.6 MB | 73 MB | yes | full replication, physics-ready |
| 920587237 Adopt Me! | 42,117 | 40.6 MB | 215 MB | join ok | lightweight mode, 7 rare packets skipped |

Both joins authenticated as a real account over the QUIC transport and ran
authored Luau through the official VM embedded in the Rust client.

### Skip-rate after zstd list fix

- Adopt Me!: 1,105 committed / 7 rejected (0.6%), ISR decode 50/0,
  zero engine errors, session stable, 39.5 MB RAM.
- Crossroads: 0 skips, full spawn.

### 3-minute soak (Adopt Me!)

- 2,468 packets committed / 7 rejected (stable), 42,198 nodes
- RSS stayed flat at ~55-57 MB for the full session (mimalloc + lightweight)
- Script executed cleanly; zero engine errors; transport_error: none

### Phantom Forces (big FPS)

- 89,330 nodes replicated, 2,849 packets committed / 0 rejected
- 35.2 MB resident RAM (lightweight) — heavy FPS world under 36 MB
- Scripts executed; session clean end.

### BedWars (6872265039)

- 3,389 nodes, 502 packets committed / 0 rejected
- server itself closes reliable streams after ~30s for this world; session
  ends cleanly (reset-as-eof). Scripts ran; catalog raised to 16 MiB to fit
  2.5k+ game scripts (BedWars ships ~2,500 scripts).

## Final state summary (Nov 21, 2026)

Multi-game verification:
- Crossroads (1818): full spawn, 5,575 nodes, 40 MB — clean
- Adopt Me! (920587237): 42,329 nodes, 43 MB — stable 3-min soak, flat RSS
- Phantom Forces (292439477): 89,330 nodes, 35 MB — 0 rejected packets
- BedWars (6872265039): 3,389 nodes, 36 MB — server closes streams ~30s; clean end

Protocol fixes landed this session:
1. Two-list instance packets: zstd-compressed list 0 decode (was dropped)
2. Property wire types 16 (Faces bitmask) + 17 (Vector3)
3. Peer stream reset treated as clean EOF
4. Script catalog raised to 16 MiB + 16k entries for big games
5. World delta cap 8 -> 32 MiB
6. Lenient live-reception (ROVE_TOLERATE_UNKNOWN_SETS) keeps sessions alive
   through rare packets while tests stay strict

Suite: 914/914 client tests + 223/223 core tests green. Changes pushed to
github.com/alexkkork/rove (c59d341, fc6a4ed).

## Packet-fidelity push (Nov 21 late)

Captured 2.4 MB of live traffic offline and replayed against the decoder:
- 11/12 previously-failing packets now DECODE OK
- Adopt Me live: 1,564 committed / 1 rejected (was 7-12), 43,399 nodes
- Crossroads spawn OK (4,561 nodes), Phantom Forces OK (92,613 nodes)
Changes:
- cached-instance record resync via offset table
- zstd batch: first entry merges into outer create, later entries create
- unknown shared refs become empty payloads instead of failing packets
- tolerant stream-item loops (instances/pin) for live reception
- attribute arrays raised to 1M entries (Adopt Me sends big arrays)
- world-level class-changed duplicates tolerated in live mode only
All 914 client tests green; changes pushed.

## Broad game coverage (Nov 22)

Tested against top-chart games:

| game | nodes | RAM | result |
|---|---|---|---|
| Grow a Garden | 109,886 | 38 MB | ok (node cap raised 100k→400k) |
| Blox Fruits | 94,526 | 44 MB | ok, 0 rejected |
| Phantom Forces | 92,613 | 48 MB | ok, 0 rejected |
| Steal An Egg | 61,740 | 46 MB | ok |
| Dandy's World | 30,271 | 47 MB | ok |
| DOORS | 24,767 | 51 MB | ok |
| Murder Mystery 2 | 34,228 | 52 MB | ok |
| Adopt Me! | 43,399 | 48 MB | ok |

Fixes: node caps 100k→400k (and 101k→501k local), VM response limit
1→8 MiB, playability gate accepts CreatorExperienceBan rows. RIVALS still
returns status 23 from gamejoin for this account (session-level, not
decoder) — retried via join-game and join-game-instance both.

## Character physics + movement (Nov 22)

`--physics` now spawns and drives the character for real:

- Fixed ownership: NetworkOwnerV3 is a session-local id (server = Terrain's
  owner), not the world scope. Ownership is now derived from Terrain's owner
  instead of comparing to the scope.
- ISR: dirty sets larger than the schema's ISR table fall back to the class
  property list, so newer game versions decode (was 1289/1290 rejected).
- Streaming handshake no longer waits for the character it is supposed to
  unlock, and replication-focus packets are sent from received regions.

Verified in Classic Crossroads: character spawns in ~1s, falls under gravity
(y 21 -> 3), and `Humanoid:MoveTo` walks 28-31 studs with the server
accepting the move (`completed_move_to: 1`, ~10k fixed steps).

Known gap: places with custom loading screens / terrain streaming (Adopt Me,
Phantom Forces) still withhold the character model, so movement there needs
more streaming work. Everything else (world, scripts, remotes) works there.

## Physics session wrap (Nov 22)

Verified live in Crossroads across several runs:
- character spawns reliably in ~1s
- gravity simulation: y drops 21 -> 3 under 196.2 gravity
- MoveTo walking: 28-31 studs traversed, server accepted
  (completed_move_to: 1), ~1k physics steps per minute

Remaining variance is session-length dependent (a few runs ended before the
move window elapsed), not physics.

## Full physics chain verified (Nov 25)

Walk -> jump -> land -> jump again, all server-acked in one session:
- walked 40 studs (MoveTo, server acked)
- jumped 6.4 studs mid-walk, landed, jumped again 6.4 studs
- 131s session, all 914 client tests + 223 core tests green

Fixes: jump ground-snap window widened to 2.5 studs while walking (fast
walk oscillates the foot gap), region-gate relaxed to pose-based evidence.

## Engine-gap sweep (Nov 26)

Ran real sessions across Crossroads, MM2, and Adopt Me while deleting every
recurring script error. Notable closed gaps:

- `VirtualUser` + `PlayerMouse` (Hit/Target/Origin/UnitRay/TargetSurface/X/Y/
  ViewSizeX/Y) with a real camera-ray pick; synthetic clicks fire the
  ProximityPrompt/ClickDetector under the cursor within activation distance.
- `RunService:BindToRenderStep`/`UnbindFromRenderStep` + prediction/step id/
  version info; `InputAction`/`InputContext` with key dispatch; 550 missing
  `Enum` families; `TextChatService.ChatVersion`; `Teams`; `ContentProvider`;
  `ReplicatedFirst`; `LocalizationService`/`Translator`; `Stats` gauges;
  `GuiService` insets/mutators; `Players:GetUserThumbnailAsync`.
- `Color3uint8` tolerant decoding, null/typeless attribute holders retyped in
  place, `$Attribute*` children materialized for snapshot and delta attributes,
  legacy `FindPartOnRay*`, `GetOrigin`, Terrain bounds, `CameraSubject`,
  destroyed-instance writes/signal connects, `CFrame.p`, lowercase vector axes.
- `GuiObject`/`GuiBase2d`/`InputBinding` engine defaults so streaming UI and
  PlayerModule stop faulting on omitted properties.
- Scheduler: 64 ms VM slice and half-slice frame phases (games with hundreds
  of RenderStepped handlers no longer abort callbacks).
- Physics: Terrain is a ground collider and bodies spawned inside geometry are
  lifted onto the surface, so characters stand still instead of falling out of
  the world.

Results: MM2 35k nodes / 77 MB / 0 errors; Adopt Me 43k nodes / ~1 error
(loading-script bytecode only); Crossroads 0-3 errors depending on run.
All 929 client + 223 core tests green.

Build note: the Homebrew rustc/cmake are x86_64 and crash under Rosetta with
"unable to load libxcrun". Use `./bin/cargo`, which pins the native arm64
toolchain, cmake and the SDK sysroot:

```
./bin/cargo build --release --bin rove --manifest-path rust-client/Cargo.toml --target-dir rust-client/target-arm
```

The pinned Tovek decompiler binary is checked in, so `decompile()` works.

## memory work (Waves 1–5)

Live peak RSS on Crossroads fell from ~141 MB to ~75-95 MB with the same
behaviour, and steady state sits at 20-30 MB. Completed RAM and per-tick
allocation architecture across `client-core` and `rust-client`:

- **Native arm64 release builds & 16 KiB cold pages**: compiling natively via
  `./bin/cargo` avoids Rosetta overhead, `property_revisions` uses compact
  `u64` entries instead of JSON numbers, and cold property storage uses 16 KiB
  pages so sparse reads fault in smaller spans.
- **40-byte `PackedProperties` binary shape codecs (`client-core/src/packed_properties.rs`)**:
  replicated node properties and `PackedMetadata` replace per-node
  `serde_json::Value` maps with a 40-byte `PackedProperties` struct combining a
  16-shard weak-interned `PropertyShape` (`Box<[Arc<str>]>`), 53 lossless binary
  value tags (`Vector2`/`Vector3`, `Color3`, `UDim`/`UDim2`, `BrickColor`,
  `Enum`, `$ref`, `CFrame` axis/quaternion/matrix forms, `NumberRange`, `Rect`,
  `Faces`, `DateTime`, `rbxassetid://` IDs, and common-string indices), an
  inline 22-byte `TypedBytes` buffer (zero heap allocations on small property
  sets) with weak-interned `Arc<[u8]>` heap slices for larger sets, and shared
  overflow payloads.
- **`Arc<str>` string interning & `Arc<[u8]>` wire key sharing**: `WorldStore`
  interns `class_name`, `name` (sharing `class_name` directly when
  `Name == ClassName`), and `parent` (reusing live parent `NodeRecord.id`
  `Arc<str>`s) in a weak-bucketed `InternPool` with bounded round-robin expiry
  pruning; `PackedProperties` interns property keys as `Arc<str>`; and
  `received_store` shares a single `Arc<[u8]>` key across `Space.rows` and
  `Space.order` with zero-allocation `&[u8]` slice lookups and `< 1/4`
  shrink-on-delete.
- **Lazy `&'static str`-backed `Enum` / `EnumItem` VM materialization (`enums.rs`)**:
  `EnumType` and `EnumItem` borrow `&'static str` metadata directly from the
  static catalog (`Copy`, zero Rust heap strings) and materialize/cache Luau
  userdata on demand in per-VM registry tables instead of eagerly allocating all
  ~660 enum types and ~5,000+ enum items per root VM and Actor VM.
- **Non-materializing `ProjectedNode` queries**: untouched replicated instances
  remain compact `NodeEntry` stubs (`OnceCell<Box<Node>>`). Hierarchy and
  selector walks (`FindFirstChild*`, `FindFirstAncestor*`, `IsDescendantOf`,
  `QueryDescendants`), `getinstances` / `getnilinstances` / `getscripts`
  (`instance_cache.rs`), `CollectionService` tag lookups, `PathfindingService`
  spatial-bucketed obstacle/modifier extraction, `joint_graph` ancestry/endpoint
  checks, and delta-filtered `material_history` / `assembly_history` read
  `NodeMap` headers and projected fields without materializing `Node` wrappers.
  `GetAttribute` likewise reads shared records and `$Attribute` holders without
  forcing wrapper expansion.
- **Extended `prune_far` eviction & `NodeData::compact_slot`**: every 250 ms
  (384-stud XZ radius, 2,048-node budget per pass from the character), pristine
  far parts (`Part`, `MeshPart`, `WedgePart`, `CornerWedgePart`, `TrussPart`,
  `UnionOperation`) and pristine far decorative/constraint leaf children
  (`Decal`, `Texture`, `SurfaceAppearance`, `SpecialMesh`, `BlockMesh`,
  `CylinderMesh`, `PointLight`, `SpotLight`, `SurfaceLight`, `ParticleEmitter`,
  `Beam`, `Trail`, `WeldConstraint`, `RigidConstraint`) drop their `Box<Node>`
  wrapper back to `ProjectedNode`. `NodeData::compact_slot` frees empty
  `Box<NodeData>` allocations (`local_revision == 0`) and shrinks cleared
  override/attribute/tag maps, while `NodeEntry::compact_destroyed` compacts
  destroyed wrappers.
- **Zero-alloc hot-path lookups, streaming `script_catalog`, lazy `TopologyCache`, and allocator relief**:
  `SignalHub` (`SignalKeyRef`) and `World::methods` (`(&str, &str)` with
  `OnceLock`-cached `class_chain`) use `hashbrown::HashMap` `Equivalent`
  lookups with zero per-call key allocations and empty-entry shrinking;
  `script_catalog` computes SHA-256 digests and byte counts through streaming
  `io::Write` adapters and shrinks digest maps on despawn; `owned_part_poses`
  keeps `TopologyCache` lazy on idle 60 Hz ticks while `owned_part_scene` shares
  `WorldView` `Arc<str>` IDs and `isr_sender` / `physics_sender` use stack
  GUIDs and exact-sized wire buffers; and `memory_maintenance` runs rate-limited
  per-thread `mi_collect(false)` (every 250 ms under `allocator-mimalloc`) and
  process-wide `malloc_zone_pressure_relief(null, 0)` on macOS (`malloc_trim(0)`
  on Linux/glibc, every 2 s) between batches to return wholly unused allocator
  pages without evicting live allocations.

## Physics, teleports, and executor surface (Wave 9, Nov 27)

- **Default live physics & non-bricking recovery (`bin/rove-exec`, `join_cli.rs`, `live_session.rs`)**:
  `bin/rove-exec` passes `--physics` by default (`--no-physics` disables it).
  `locate_character_root` resolves `Humanoid.RootPart` -> `Character.PrimaryPart` ->
  child `HumanoidRootPart` -> `Torso`/`UpperTorso` so R15, classic R6, and
  streamed rigs start prediction reliably without `PrimaryPart`. Pre-ready
  handshakes return cleanly, single owned-part ISR encode errors reject only
  that part, and transient prediction errors record `last_physics_warning`
  instead of permanently latching `physics_error`.
- **Rotated colliders, R6/streamed defaults, `Flying`, and `BodyMoverVelocity` (`live_physics.rs`, `physics_properties.rs`)**:
  decodes all 24 wire `rotation_id` shorthands, 6-byte packed quaternions, and
  9-float rotations for both character poses and world AABB colliders (fixing
  rotated `SpawnLocation`s, floors, roads, and walls); treats `Workspace`
  `Gravity` (`196.2`) as constructor-known even without `top_container_flags`;
  accepts all `HumanoidStateType` values (`0..=18`) with zero-gravity `Flying`
  (`6`); and sustains `BodyMoverVelocity` intents for `BodyVelocity` and
  `LinearVelocity` fly scripts.
- **Live remote `ID_PHYSICS` (`133`/`231`) VM forwarding (`live_session.rs`, `live_runtime.rs`)**:
  coalesces up to 256 dirty remote player and server-owned unanchored part poses
  per tick and applies `CFrame`, `Position`, `Orientation`, `Rotation`,
  `AssemblyLinearVelocity`, and `AssemblyAngularVelocity` (with rigid/character
  limb rebasing) on the VM thread via `world::set_engine_property`, while
  preserving local script overrides ("bring player to me").
- **In-VM physics solver, impulses, and character teleports (`local_physics.rs`, `movement.rs`, `part_velocity.rs`)**:
  adds `WorldRoot:StepPhysics(dt, parts?)`, `stepphysics`, `setphysicsenabled`,
  and `isphysicsenabled` with an `O(1)` (`< 1 µs`, zero-alloc) idle per-frame
  fast exit; simulates legacy `BodyMover`s (`BodyVelocity`, `BodyPosition`,
  `BodyGyro`, `BodyForce`, `BodyThrust`, `BodyAngularVelocity`), modern
  constraints (`LinearVelocity`, `VectorForce`, `AlignPosition`,
  `AlignOrientation`, `AngularVelocity`, `Torque`), standalone `Humanoid`
  movement/jumping/`Flying`, and `Touched`/`TouchEnded`; adds
  `BasePart:ApplyImpulse`, `ApplyAngularImpulse`, `ApplyImpulseAtPosition`,
  `Humanoid:EquipTool`, `UnequipTools`, and `FloorMaterial`; and fixes
  `HumanoidRootPart.Position =`, `PivotTo`, `MoveTo`, `f32` rotation drift
  orthonormalization, and remote character bringing.
- **Executor globals & `TeleportService` (`instance_helpers.rs`, `interactions.rs`, `services.rs`)**:
  adds executor-marked `setsimulationradius` / `setsimradius` (clamping
  `math.huge` to `1e9` and updating `LocalPlayer`), `getproperties`,
  `gethiddenproperties`, extended `gethiddenproperty` / `sethiddenproperty`,
  assembly-root `isnetworkowner`, `firetouchtransmitter` (plus boolean toggles),
  immediate non-yielding `fireproximityprompt` skip, auto-provisioned
  `TeleportService` + `TeleportOptions`, `Player` ping/group/appearance helpers
  (`GetNetworkPing`, `IsFriendsWith`, `IsInGroup`, `GetRankInGroup`,
  `GetRoleInGroup`, `HasAppearanceLoaded`, `ClearCharacterAppearance`), and
  `Workspace:GetServerTimeNow()` / `GetRealPhysicsFPS()` / `GetNumAwakeParts()` /
  `DistributedGameTime` / `FallenPartsDestroyHeight`.
- **Verification**: 1,905 default / 1,909 `embedded-worker` tests green across
  `rust-client` (1,585), `client-core` (259), `terminal` (46 default / 50
  `embedded-worker`), `rust-runtime-sys` (8), and `animation-codec` (7) with 0
  compiler warnings; release `rove run` completes all 19 checks in
  `examples/rust-host-smoke.luau` in `0.041 s` at `14.2 MiB` peak memory
  footprint (`26.4 MiB` max RSS).

## Parallel Luau, Actors, `saveinstance`, `Terrain` voxels, camera, constraints, services, and UI (Wave 10, Nov 28)

- **Parallel Luau & sUNC Actor / CommChannel APIs (`scheduler.rs`, `actors.rs`)**:
  adds per-task `task.desynchronize()`, `task.synchronize()`, and executor-marked
  `isparallel()`, plus non-materializing `getactors()`, on-demand cross-VM
  `run_on_actor(actor, chunk, ...)` with incremental world/journal sync, and
  bounded 256-channel `create_comm_channel()` / `get_comm_channel(id)`
  `BindableEvent` bridges across the root VM and child `ActorVm`s.
- **`saveinstance` / `GetObjects`, `HttpPost`, FFlags, and `messagebox` (`source_helpers.rs`, `host_io_bindings.rs`)**:
  adds `saveinstance` / `saveplace` Roblox XML v4 (`.rbxlx`/`.rbxmx`)
  serialization (non-materializing `with_node` reads, deterministic `RBX...`
  `<Ref>` linking, `Decompile`, `RemovePlayerCharacters`, `NilInstances`,
  `ReturnString`, workspace quota enforcement), `DataModel:GetObjects` /
  `GetObjects` XML hydration, `HttpPost` / `HttpPostAsync` / `httppost`,
  bounded 512-entry `getfflag` / `setfflag`, and headless `messagebox`.
- **Zero-idle-RAM sparse `Terrain` voxels & physics integration (`geometry.rs`, `geometry_part_queries.rs`, `local_physics.rs`)**:
  adds lazy weak-world-keyed `4x4x4`-stud sparse voxel storage (`0 B` when
  unused, shrinking back to `0 B` on `Clear()`), 15 coordinate and voxel editing
  methods (`WorldToCell*`, `CellToWorld`, `CellCenterToWorld`, `FillBlock`,
  `FillBall`, `FillCylinder`, `FillWedge`, `FillRegion`, `ReplaceMaterial`,
  `ReadVoxels`, `WriteVoxels`, `Clear`, `CountCells`), 3D Amanatides-Woo DDA
  `Raycast` + `Blockcast`/`Spherecast`/`Shapecast` + box/radius overlap
  integration (honoring `IgnoreWater`), and nearby solid voxel collider landing
  in `local_physics.rs`.
- **`Camera` wallchecks & pose controls (`camera.rs`)**:
  adds zero-stub-materialization `Camera:GetPartsObscuringTarget` (OBB, `Ball`,
  `Cylinder`, `WedgePart`, `CornerWedgePart` + ancestor `ignoreList`) and
  Poppercam `GetLargestCutoffDistance`, plus `GetRenderCFrame`, `PanUnits`,
  `TiltUnits`, `Zoom`, `Interpolate`, and non-intrusive `Focus`/`CameraType`/VR
  property fallbacks.
- **`Tool` combat/equip lifecycle, `Humanoid` accessories, joints, and mechanical constraints (`movement.rs`, `joint_graph.rs`, `local_physics.rs`)**:
  adds `Tool:Activate` / `Deactivate`, `Equipped` / `Unequipped` +
  `ContextActionService.LocalToolEquipped` / `LocalToolUnequipped` and
  bidirectional `Grip` basis sync; `Humanoid:GetAccessories` / `AddAccessory`
  (`AccessoryWeld`) / `RemoveAccessories`; `BasePart:GetJoints` / `BreakJoints` /
  `CanCollideWith` / `Resize` and `Model:BreakJoints`; and 2-stage mechanical
  constraints (`SpringConstraint`, `RopeConstraint`, `RodConstraint`,
  `HingeConstraint`, `PrismaticConstraint`, `NoCollisionConstraint`),
  `CustomPhysicalProperties` bounce/friction, dynamic part-vs-part collisions,
  and `Workspace.FallenPartsDestroyHeight` void cleanup.
- **Expanded services & modern UI layout constraints (`services.rs`, `gui.rs`)**:
  adds `MarketplaceService`, `BadgeService`, `GroupService`, `Lighting` (solar
  vectors + `ClockTime`/`TimeOfDay`/`MinutesAfterMidnight` sync), `Chat`,
  `SocialService`, `AvatarEditorService`, `PhysicsService` collision-group CRUD,
  `DataModel:BindToClose` / `GetJobsInfo`, zero-materialization `UIScale` /
  `UISizeConstraint` / `UIAspectRatioConstraint` / `UIPageLayout` (`Next`,
  `Previous`, `JumpTo`, `JumpToIndex`, page signals) / `UITableLayout`, and
  `GuiService:GetScreenResolution` / `SelectedObject` / `AutoSelectGuiEnabled`.
- **Verification**: 1,948 default / 1,952 `embedded-worker` tests green across
  `rust-client` (1,628), `client-core` (259), `terminal` (46 default / 50
  `embedded-worker`), `rust-runtime-sys` (8), and `animation-codec` (7) with 0
  compiler warnings (`RUSTFLAGS="-D warnings"` across `--all-targets`); release
  `rove run` completes all 20 checks in `examples/rust-host-smoke.luau` in
  `0.065 s` at `16.0 MiB` peak memory footprint (`28.9 MiB` max RSS), and
  `memory_bench 100000` stays at `52.1 MiB` peak memory footprint idle (`62.6 MiB`
  RSS, `483 B/node`) with zero startup bloat.

Remaining limits: streaming windows driven by the server's own highlight sets
are not implemented yet, places with custom loading/terrain-streaming gates can
still withhold character spawn until their custom handshake completes, and
local unit/smoke suites verify the embedded Luau VM and Rust host rather than
live server anti-cheat acceptance (this is not a `100% sUNC` or anti-cheat
bypass claim).


---

# Runtime waits and cancellation

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/runtime-waits

`task.cancel()` now closes the coroutine through the official Luau VM before
removing its scheduler entry. The thread becomes dead and cannot be resumed
manually; stack-only objects can be collected even if a script retains its thread
handle. Previously the host only removed the scheduler entry, leaving the stack
alive and resumable. See the official [task reference](https://create.roblox.com/docs/reference/engine/libraries/task)
and [Luau coroutine.close design](https://rfcs.luau.org/function-coroutine-close.html).

The VM rejects attempts to close a running coroutine or an ancestor that is
currently resuming another coroutine. Rejection leaves scheduler state untouched.
Closing unmanaged or already errored coroutines does not create scheduler tasks
or diagnostic records; tracked tasks still publish their cancellation outcome
once.

The host also checks that a task is still parked before delivering a delayed
result. These guards and registration cleanup remain necessary for abandoned
waits, independently resumed tasks, and releasing pending records promptly.

Cancellation is respected by:

- `WaitForChild` and `InstanceHandle:Wait`, including later arrival and timeout.
- Signal waits, including event delivery and destruction of the signal source.
- `BindableFunction:Invoke`, including callback completion and destruction.
- `RemoteFunction:InvokeServer`, including received results and destruction.
- `require`, including the first caller and concurrent callers waiting on the
  same ModuleScript.

Cancelling a BindableFunction caller does not cancel its independently scheduled
callback. Cancelling a require caller does not cancel shared module execution:
remaining callers still receive the result or error, and the module cache still
records it. Cancelled require waiters are pruned when another caller joins and
discarded at completion; synchronous loading failures clear their wait records.

The shared root/Actor frame loop releases cancelled child waits, their timers,
and pending bindable/remote caller records without needing new world traffic.
Registration also prunes abandoned records before checking capacity. Signal
records are pruned when that signal is used or diagnostics are collected.

Cancelled remote calls still waiting in the local outbound queue are removed.
This cannot undo an operation already sent to a server. A matching reply received
before cleanup is consumed without resuming the cancelled caller; other callers
retain their full return tuples, including nils. Batch validation and receiver/
request-ID matching still happen before any replies are delivered.

These are local runtime and scheduler changes. Their regression tests run real
Luau with controlled callbacks and simulated remote results; they do not establish
fresh live-server acceptance or a Windows execution result.

## Late BindableFunction callbacks

`BindableFunction:Invoke()` now parks until `OnInvoke` is assigned, matching the
documented wait behavior in the official [BindableFunction reference](https://create.roblox.com/docs/reference/engine/classes/BindableFunction).
Arguments are retained as one Luau tuple while waiting and moved into the
callback task on dispatch. Nil arguments and trailing nil returns are preserved.

Clearing `OnInvoke` makes future calls wait again. Replacing or clearing it does
not replace a callback already selected for a dispatched call. Queued calls are
dispatched in invocation order, and cancelled callers are discarded first.
Destroying the function releases active waiting callers with a destruction error.
Callbacks remain private to their world and VM, including Actor VMs.

The existing limit of 512 outstanding calls per VM includes calls waiting for
assignment. Cancelled calls release their retained tuples during registration
cleanup or the frame pump. A single cached wrapper runs callbacks under the
scheduler; assignment does not execute authored callback code inside the setter.

Verification passed 154 focused checks: 139 unit checks and 15 host integration
checks. The new integration fixtures exercise received BindableFunctions across
commands and separate root/Actor callback state. Six late-binding regressions
failed before implementation. These results are local macOS execution, not a
fresh live-server or Windows test.

The subsequent VM-closure fix passed 170 focused checks, including root/Actor
command tests and a weak-reference garbage-collection regression. That regression
proves stack-only objects become collectible; it is not a process RAM benchmark.


---

# rust host migration

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/rust-host

The default `rust-host` feature selects the Rust engine and persistent host. It skips
the old C++ engine build entirely. The official Luau VM and compiler remain
in C++; their Rust boundary and ABI checks live in `rust-runtime-sys`.
No Python process is used by this runtime or its build path.

The Rust host owns world handles, local properties, typed values, services,
signals, the task scheduler, script/module lifecycles, Actor VMs and their
local mutations, remote-call routing, input, GUI layout and hit-testing,
Drawing objects, animation/tweens, 3D pathfinding, spatial and
connected-assembly queries, file/console/crypto helpers and network I/O.
Instance selectors/default resets, engine settings globals, and the local
Player.Idled timer also run in Rust. Local primitive mass uses the part's
current size, shape and material, while absent received properties remain
unavailable.
The existing Rust transport, received-world storage, physics solver and
browser frontend use the same bounded host request/response protocol.

`Raycast`, `Blockcast`, `Spherecast`, `Shapecast`, `GetPartBoundsInBox`,
`GetPartBoundsInRadius`, `GetPartsInPart` and `ArePartsTouchingOthers` use
occupied primitive and decoded mesh geometry, with current-world updates,
`RaycastParams` / `OverlapParams` (`:AddToFilter` and separated per-type
fields), hypothetical poses and shape growth. Sparse `4x4x4`-stud `Terrain`
voxels (`WorldToCell`, `WorldToCellPreferSolid`, `WorldToCellPreferEmpty`,
`CellToWorld`, `CellCenterToWorld`, `FillBlock`, `FillBall`, `FillCylinder`,
`FillWedge`, `FillRegion`, `ReplaceMaterial`, `ReadVoxels`, `WriteVoxels`,
`Clear` and `CountCells`, `0 B` idle RAM when unused) participate directly in
3D DDA raycasts (honoring `IgnoreWater`), shape sweeps, spatial overlap
queries and local physics collisions.
See [part collision queries](https://docs.rove.wtf/notes/spatial-queries.md) for supported geometry and limits.

`PathfindingService` (`CreatePath`, `FindPathAsync`, `ComputeRawPathAsync`,
`ComputeSmoothPathAsync`) and `Path` (`ComputeAsync`, `GetWaypoints`,
`CheckOcclusionAsync`, `Status`, `Blocked`, `Unblocked`) run a bounded 3D
multi-layer grid A* solver in Rust over non-materialized `Workspace`
collidable `BasePart`s (`Block`, `Ball`, `Cylinder`, `WedgePart`,
`CornerWedgePart`), `Terrain` voxels/meshes and `PathfindingModifier`
zones. Paths support step climbing, `TrussPart` climbing (`AgentCanClimb`),
parabolic jump arcs (`AgentCanJump`), line-of-sight smoothing and
`WaypointSpacing` subdivision, with GC-pruned `Path` instance bounds.

Client-local service bindings cover `ContextActionService` (`BindAction`,
`BindActionAtPriority`, `UnbindAction`, `UnbindAllActions`,
`GetBoundActionInfo`, `GetAllBoundActionInfo`, touch-button metadata and
`GetButton`), `Selection` (`Get`, `Set`, `Add`, `Remove`, `SelectionChanged`),
`SoundService` (reverb/doppler/rolloff properties and `PlayLocalSound`),
`ProximityPromptService` (visibility/enabled state and prompt/hold signals
paired with `fireproximityprompt`, `fireclickdetector`, `firetouchinterest` and
`firetouchtransmitter`), `TeleportService` (`Teleport`,
`TeleportToPlaceInstance`, `TeleportToPrivateServer`, `TeleportAsync`,
`TeleportPartyAsync`, `GetLocalPlayerTeleportData`, `SetTeleportSetting`,
`GetTeleportSetting`, `SetTeleportGui`, `GetTeleportGui`, `TeleportOptions` and
bounded `teleport_requests` effects), `MarketplaceService`
(`UserOwnsGamePassAsync`, `PlayerOwnsAsset`, `PlayerOwnsBundle`,
`GetProductInfo`, `GetDeveloperProductsAsync` and purchase prompt signals),
`BadgeService` (`UserHasBadgeAsync`, `GetBadgeInfoAsync`), `GroupService`
(`GetGroupsAsync`, `GetGroupInfoAsync`), `Lighting` (`GetMinutesAfterMidnight`,
`SetMinutesAfterMidnight`, bidirectional `ClockTime` / `TimeOfDay` sync,
`GetSunDirection`, `GetMoonDirection`, `GetMoonPhase`), `Chat`
(`FilterStringAsync`, `FilterStringForBroadcast`, `CanUserChatAsync`,
`CanUsersChatAsync`, `Chat`), `SocialService` (`CanSendGameInviteAsync`,
`PromptGameInvite`), `AvatarEditorService` (`SearchCatalog`), `PhysicsService`
(collision-group registration and collidability), `PolicyService`
(`GetPolicyInfoForPlayerAsync`), `UserService` (`GetUserInfosByUserIdsAsync`
over live `Players`), `Players` / `Player` (`GetNetworkPing`, `IsFriendsWith`,
`IsInGroup`, `GetRankInGroup`, `GetRoleInGroup`, `HasAppearanceLoaded`,
`ClearCharacterAppearance`, `OnTeleport`), `DataModel` (`BindToClose`,
`GetJobsInfo`, `GetObjects`, `HttpGet`/`HttpGetAsync`, `HttpPost`/`HttpPostAsync`),
`Workspace` (`GetServerTimeNow`,
`GetRealPhysicsFPS`, `GetNumAwakeParts`, `DistributedGameTime`,
`FallenPartsDestroyHeight`, `StepPhysics`), `LogService` (`MessageOut`,
bounded `GetLogHistory`, `ClearOutput`), `Debris` (`AddItem` tick queue),
`StarterGui` (`SetCoreGuiEnabled`, `GetCoreGuiEnabled`, `CoreGuiChangedSignal`,
`SetCore`, `GetCore`), `GuiService` (`GetScreenResolution`, `SelectedObject`,
`AutoSelectGuiEnabled`, insets/mutators), `CollectionService` (non-materializing
tag queries) and `HttpService` (`JSONEncode`, `JSONDecode`, RFC 4122 v4
`GenerateGUID`, RFC 3986 `UrlEncode`).

Bounded in-VM physics simulation (`local_physics.rs`) exposes
`WorldRoot:StepPhysics(dt, parts?)` (and executor globals `stepphysics`,
`setphysicsenabled` and `isphysicsenabled`) alongside an `O(1)` zero-allocation
idle fast exit during per-frame stepping. When active, it steps unanchored
rigid welded assemblies, legacy `BodyMover`s (`BodyVelocity`, `BodyPosition`,
`BodyGyro`, `BodyForce`, `BodyThrust`, `BodyAngularVelocity`), modern mover and
mechanical constraints (`LinearVelocity`, `VectorForce`, `AlignPosition`,
`AlignOrientation`, `AngularVelocity`, `Torque`, `SpringConstraint`,
`RopeConstraint`, `RodConstraint`, `HingeConstraint`, `PrismaticConstraint`,
`NoCollisionConstraint`), standalone `Humanoid`
controllers (`Move`, `MoveTo` with `MoveToFinished`, `Jump`, zero-gravity
`Flying`), `CustomPhysicalProperties` restitution bounce and Coulomb friction,
static/dynamic AABB and sparse `Terrain` voxel collisions,
`Workspace.FallenPartsDestroyHeight` void cleanup, and `Touched`/`TouchEnded`
signals. `BasePart` and `Model` also support `ApplyImpulse`,
`ApplyAngularImpulse`, `ApplyImpulseAtPosition`, `GetJoints`, `BreakJoints`,
`CanCollideWith` and `Resize`, while `Tool` (`Activate`, `Deactivate`,
`Equipped`/`Unequipped`, bidirectional `Grip` basis sync) and `Humanoid`
(`TakeDamage` honoring `ForceField`, `EquipTool`, `UnequipTools`,
`GetAccessories`, `AddAccessory`, `RemoveAccessories` and `FloorMaterial`)
cover character equipment and accessories. Character and
model transforms decode all 24 wire `rotation_id` shorthands and 6-byte packed
quaternions, Gram-Schmidt orthonormalize `f32`-drifted rotations, support R6
`Torso`/`UpperTorso` root fallbacks, forward `BodyVelocity`/`LinearVelocity`
fly intents to live character prediction, and preserve local overrides when
bringing remote characters.

Value and container parity includes `CFrame` (`lookAt`, `lookAlong`,
`fromRotationBetweenVectors`, `fromMatrix`, `fromAxisAngle`, ordered Euler
angles, `Orthonormalize`, quaternion SLERP `Lerp`), `Color3` (`fromRGB`,
`fromHSV`, `fromHex`, `ToHSV`, `ToHex`, `Lerp`), `UDim` / `UDim2` (`fromScale`,
`fromOffset`, `Lerp`), `BrickColor` (128-entry Studio palette, named
constructors, `palette`, `random`), `Ray` (`Origin`, `Direction`, `Unit`,
`ClosestPoint`, `Distance`), `Rect`, `NumberRange`, `CatalogSearchParams`,
`PathWaypoint`, `PhysicalProperties` and `SharedTable` (`#` length,
generalized Luau iteration, `new`/`clone`/`cloneAndFreeze`/`clear`/
`increment`/`size`/`isFrozen`/`update`, plus `SharedTableRegistry` across
Actor VMs with `Arc`-shared backing buffers). `TweenService:Create`
interpolates `UDim`, `UDim2`, `Rect`, `NumberRange`, `Vector2`, `Vector3`,
`Vector2int16`, `Vector3int16`, `Color3`, `CFrame`, booleans and numbers.

[Model pivots and bounds](https://docs.rove.wtf/notes/model-pivots.md) now use Rust as well. GetPivot,
GetBoundingBox, GetExtentsSize and PivotTo account for primary-part offsets,
automatic versus explicit model pivots, nested geometry and cached relative
transforms. Authored moves commit before callbacks and merge atomically from
Actor VMs.

[Camera projection](https://docs.rove.wtf/notes/camera-projection.md) uses the host display, device/core
insets and each camera's current pose and lens. Perspective projection and
screen rays, `GetPartsObscuringTarget` wallchecks, `GetLargestCutoffDistance`
Poppercam occlusion, `GetRenderCFrame`, `PanUnits`/`TiltUnits`/`Zoom`,
`Interpolate`, active/inactive viewport state, FOV modes and atomic lens edits
run in Rust without materializing untouched `ProjectedNode` stubs and propagate
to Actor VMs. `PlayerGui` and `CoreGui` expose
`BasePlayerGui:GetGuiObjectsAtPosition`, honoring visibility, rotation,
`ClipsDescendants`, `UIScale`, `UISizeConstraint`, `UIAspectRatioConstraint`,
`UIListLayout`, `UIGridLayout`, `UIPageLayout` and `UITableLayout`.

Actors keep separate Luau states and share the configured aggregate VM
memory budget, with Parallel Luau thread state (`task.desynchronize`,
`task.synchronize`, `isparallel`), `getactors`, `run_on_actor`, and cross-VM
`create_comm_channel` / `get_comm_channel` `BindableEvent` bridges. Their
remote request IDs are routed back to the issuing VM;
unknown or mismatched responses do not complete a waiter. World metadata
changes emit the same service and loaded-state signals as the old host.

[Editable animation curves](https://docs.rove.wtf/notes/animation-curves.md) provide scalar, rotation,
vector and Euler-rotation key editing and sampling in Rust. Clones retain
independent edits, and Actor commands reject stale curve state.

[Model scaling](https://docs.rove.wtf/notes/model-scaling.md) adds absolute ScaleTo/GetScale, original-value
restoration, clone baselines, dimensional force/constraint rules, and atomic
Actor replay. Animator pose scaling remains an explicit unsupported case.

| Area | Rust source |
| --- | --- |
| Persistent VM host, frame pacing and task scheduling | `rust-client/src/rust_host/session.rs`, `frame_phases.rs`, `scheduler.rs` |
| Instances, properties, world updates and services | `world.rs`, `world_nodes.rs`, `world_node_entry.rs`, `services.rs`, `interactions.rs`, `render_steps.rs` |
| Typed values, `CFrame`, palettes and `SharedTable` | `cframe.rs`, `numeric.rs`, `value_types.rs`, `sequences.rs`, `misc_values.rs`, `temporal.rs`, `shared_tables.rs` |
| Events, callbacks, scripts, bytecode and Actors | `signals.rs`, `remotes.rs`, `lifecycle.rs`, `script_bytes.rs`, `decompile_binding.rs`, `actors.rs` |
| Movement, local physics, spatial queries, pathfinding, input and playback | `movement.rs`, `local_physics.rs`, `part_velocity.rs`, `geometry.rs`, `geometry_part_queries.rs`, `pathfinding.rs`, `input.rs`, `playback.rs` |
| Camera projection, GUI hit-testing and Drawing | `camera.rs`, `gui.rs`, `drawing.rs` |
| Closures, GC filtering, simulation/property helpers and VM inspection | `closures.rs`, `instance_helpers.rs`, `raw_vm_debug.rs`, `vm_closures.rs`, `instance_cache.rs` |
| Portable font shaping and text layout | `rust-client/src/engine_services/local_text.rs`, `text_shaping.rs` |
| Workspace files, compression, crypto and network bindings | `source_helpers.rs`, `source_crypto.rs`, `host_io_bindings.rs` |
| Official VM compilation and ABI checks | `rust-runtime-sys` |

All short module paths in this table are under `rust-client/src/rust_host`.

TextService and GUI text measurement use HarfRust and the selected content
directory on every platform. Synchronous GUI layout and asynchronous service
requests share one runtime's font provider, with separate measurement caches
for separate runtimes. `TextBounds` and `TextFits` account for wrapping, padding,
UIScale and bounded TextScaled fitting; automatic sizing uses the same font
advances. This measures text; it does not rasterize glyphs.

The backend uses Unicode bidi, script itemization and line-break opportunities,
and keeps graphemes together during emergency wrapping. It retains at most eight
font faces and 2 MiB of cached font file bytes; synchronous measurement entries
are capped at 128 entries / 512 KiB. A request accepts at most 4 KiB of text,
128 rich-text runs, 16 font variants and 8 MiB of font file data, with bounded
shaping work. These are component limits, not total-process RAM limits.
Missing families/faces/glyphs return errors.

VM-local `Drawing` (`Line`, `Text`, `Image`, `Circle`, `Square`, `Quad`,
`Triangle`) supports `Drawing.Fonts`, `isrenderobj`, `getrenderproperty`,
`setrenderproperty`, `cleardrawcache`, bounded `Drawing.ToSVG` export,
PNG/JPEG/WebP image-header validation and implicit `Image.Size` detection, and
multiline `TextBounds` approximation. Drawing's width-table text approximation
is separate from HarfRust font shaping, and full Roblox rendering parity
remains outside this runtime.

`ROBLOX_CONTENT_DIR` selects the content directory. The local CLI modes also
accept `--content-root PATH`, which takes precedence. The portable integration
tests and `examples/text-service-smoke.luau` use the OFL-licensed Noto fixtures
under `tests/fixtures/fonts` and need no Roblox installation.

## remaining parity work

The Rust host is now the default. Legacy API parity is still incomplete;
this is not a claim of a fully compatible Roblox engine or 100% sUNC.
In particular:

- Closure hooking (`hookfunction` / `restorefunction` / `hookmetamethod` /
  `clonefunction` / `newcclosure`), prototype/constant/stack inspection, GC
  heap enumeration and filtering (`getgc`, `filtergc`, `getfunctionhash`),
  `RSB1` container unpacking (`opcode-203` normalization and 2-part `$bytes_hex`
  `Source` payloads), script-bytecode helpers (`getscriptbytecode`,
  `getscripthash`, `dumpstring`), signal/instance-cache/simulation helpers
  (`firesignal`, `getconnections`, `replicatesignal`, `cansignalreplicate`,
  `cloneref`, `compareinstances`, `getinstances`, `getnilinstances`,
  `getscripts`, `getsimulationradius` / `setsimulationradius` / `setsimradius`,
  `isnetworkowner`, `getproperties`, `gethiddenproperties`,
  `gethiddenproperty` / `sethiddenproperty`, `firetouchinterest` /
  `firetouchtransmitter`, immediate `fireproximityprompt` skip, `stepphysics`,
  `setphysicsenabled` / `isphysicsenabled`, `isparallel`, `getactors`,
  `run_on_actor`, `create_comm_channel` / `get_comm_channel`, `saveinstance` /
  `saveplace` `.rbxlx`/`.rbxmx` serialization paired with `DataModel:GetObjects` /
  `GetObjects`, `HttpPost` / `HttpPostAsync` / `httppost`, `getfflag` /
  `setfflag`, `messagebox`),
  LZ4 raw-block compression (`lz4compress` / `lz4decompress`), local
  cryptography (`crypt.hex`, streaming RFC 2104 `crypt.hmac`, RFC 2898
  `crypt.pbkdf2` / `crypt.derive`, SHA-2/SHA-3/Keccak/BLAKE2/BLAKE3 `crypt.hash`,
  AES-128/192/256), window-focus and frame-cap controls (`isrbxactive` /
  `isgameactive` / `iswindowactive`, `setfpscap` / `getfpscap`), and VM-local
  virtual mouse/keyboard helpers (`mouse1click`, `mousemoveabs`, `keypress`,
  etc.) are implemented via `rust-runtime-sys` and `rust-client/src/rust_host`.
  Installed executor closures are tagged with `mark_executor_closure` so
  `isexecutorclosure` reports `true`, `filtergc(..., { IgnoreExecutor = true })`
  excludes them, and `getrenv()` exposes only engine globals.
- Stack inspection uses the official local-variable API. Authored source is
  compiled with local debug metadata; stripped bytecode cannot supply
  missing local names or arbitrary private VM register state.
- Actor text/chat requests and Actor client-invoke replies retain the old
  host's unbridged limitations. No fabricated host or server reply is used.

## verification

`identifyexecutor()` and its `getexecutorname()` alias return this runtime's
name (`rove`) and package version. `gethui()` returns the session's actual
local CoreGui root, so UI children use the existing instance and rendering paths.
`checkcaller()` distinguishes authored threads from lifecycle-owned game script
threads, including inherited task/coroutine context; changing the thread identity
number does not change its origin. `debug.getinfo().is_vararg` uses numeric 0/1.

Long authored workloads can explicitly set `ROVE_SCRIPT_CPU_MS` (1..300000)
and optionally `ROVE_SCRIPT_NONYIELDING_MS` (1..30000, capped at the total).
The second setting requires the first. These host settings opt authored source
jobs into 5 ms resumable slices with a bounded cumulative execution budget;
child tasks inherit their owner's policy. Ordinary limits remain unchanged.
Non-yieldable callbacks still have a hard deadline, and a callback that reaches
it is terminated instead of being replayed. Waiting time is excluded from the
execution budget. These limits are separate from the CLI's wall-clock timeout.

Live CLI reports include the runtime's bounded event history alongside the
final script status. Output dropped by that history remains explicitly marked;
neither process completion nor a partial log establishes a passing test score.

Verified locally on 2026-11-28 on macOS arm64 (1,948 default / 1,952
`embedded-worker` tests across `client-core` (259), `rust-runtime-sys` (8),
`animation-codec` (7), `terminal` (46 default / 50 `embedded-worker`) and
`rust-client` (1,628) with zero failures and zero compiler warnings, including
the `allocator_ownership` check). The default release build runs `hello.luau`
(`0.006 s`, `13.9 MiB` peak memory footprint, `25.1 MiB` max RSS) and all 20
checks in `rust-host-smoke.luau` (`0.065 s` `elapsed_seconds`, `16.0 MiB` peak
memory footprint, `28.9 MiB` max RSS, including temporary child `ActorVm`
execution). On
`memory_bench`, 50,000 received parts run at `33.3 MiB` peak footprint idle
(`35.4 MiB` / `0.056 s` folder-batched `Position.X` walk, `52.4 MiB` / `0.066 s`
full `GetDescendants` walk) and 100,000 received parts run at `52.1 MiB` peak
footprint idle (`62.6 MiB` RSS, `483 B/node`, zero startup bloat; `55.6 MiB` /
`0.123 s` folder-batched walk, `95.7 MiB` / `0.62 s` full `GetDescendants`
walk; see [startup memory](https://docs.rove.wtf/notes/startup-memory.md)).
The smoke covers local construction/mass, property resets, canonical Instance
identity, handles, engine type names, settings, signal tuples, 3D obstacle
pathfinding, `CFrame` and datatype helpers, `SharedTable` iteration, local
engine services, `UDim2` tween and `Sound` state, executor/crypto/`Drawing`
helpers, local physics/impulses, player/character teleports,
`setsimulationradius`, `TeleportService`, `Workspace:GetServerTimeNow()`,
Parallel Luau + `Actor` / `CommChannel` bridges, `saveinstance` + `GetObjects`
XML round-trips, `Terrain` voxels + `Raycast`, `Camera:GetPartsObscuringTarget`,
`Tool`/`Accessory`/`Resize`/`BreakJoints`, `SpringConstraint`/`RopeConstraint`,
`MarketplaceService`/`Lighting`, and `UIPageLayout`/`UIAspectRatioConstraint`.

```sh
./bin/cargo test --locked --manifest-path rust-client/Cargo.toml --lib --tests -- --test-threads=1
./bin/cargo test --locked --manifest-path rust-runtime-sys/Cargo.toml --test vm_boundary -- --test-threads=1
./bin/cargo build --release --locked --manifest-path rust-client/Cargo.toml --bin rove
target/release/rove run --snapshot tests/fixtures/world_snapshot.json --script examples/hello.luau --json
target/release/rove run --snapshot tests/fixtures/world_snapshot.json --script examples/rust-host-smoke.luau --json
```

The suites exercise the real linked Luau VM, persistent execution, snapshots
and deltas, source loading, Actor isolation/routing, resource limits,
loopback HTTP/WebSockets and the UI protocol. These local tests verify the
embedded VM and Rust host; they do not test live server anti-cheat acceptance
or guarantee a fixed peak RAM figure across arbitrary places.

The legacy comparison build uses `--no-default-features` and additionally
requires Python for its old metadata generation step. Both hosts use the
same checked-in VM sources; their build/link boundaries are separate.

On macOS, `--features 'rust-host allocator-mimalloc' --test allocator_ownership`
checks the active VM allocator, its reallocation path, and a real Luau userdata
allocation. The old C++ malloc/new probe only applies to the legacy backend.
This check verifies allocator ownership; it does not measure peak process RAM.

Attachment and Bone coordinate bindings, received updates and Actor replay are now in Rust. See [attachment transforms](https://docs.rove.wtf/notes/attachment-transforms.md) for the supported properties and limits.


---

# Script velocity and Physics state

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/character-dynamics

A script write to the current local character root's `AssemblyLinearVelocity`
now emits an ordered movement intent as well as its ordinary local property edit.
The live predictor consumes the intent after checking the current received
player, character, root, network owner, anchoring, and streaming evidence. Edits
to other parts remain local property edits; this path does not simulate arbitrary
owned bodies or welded assemblies. Vector components must be finite and within
one million studs per second. Queue capacity is checked before the property edit.

`Humanoid:ChangeState(Enum.HumanoidStateType.Physics)` now disables the predictor's
horizontal walk controller. Gravity and static collision stepping continue,
and movement/jump commands do not automatically leave this state. Running or
Freefall requests restore the existing automatic controller. The predictor also
consumes enable/disable requests for these three states. Other state requests
are counted as rejected rather than being presented as implemented simulation.
This follows the [documented Physics state](https://create.roblox.com/docs/reference/engine/enums/HumanoidStateType#Physics),
which supplies no Humanoid force and requires an explicit state change to exit.

An explicit velocity survives empty scheduler ticks until a physics step uses
it. In ordinary controller mode the existing walk controller can replace its
horizontal components on subsequent steps. Physics mode preserves them until
collision, another velocity write, or a received correction changes them. This
is still the existing bounded static-AABB solver, not Roblox's full Humanoid
controller, contact friction model, or articulated character solver.

Accepted simulation feedback carries the Physics state, actual velocity, and
position back to Luau. It retains the existing silent BasePart physics-update
rules. A fresh received state supersedes a manual state, including repeated
values. Fresh velocity-only receipts correct velocity without rewinding the
predicted position to an older pose. Stale receipts do not clear a newer manual
state. A replacement character resets the old walking target and controller.
Ownership loss discards queued motion; reacquisition cannot replay it.

The bridge uses the existing bounded intent queue and a few scalar predictor
fields. No additional world copy or persistent movement log is retained. Actor
commands now use the [ordered forwarding path](https://docs.rove.wtf/notes/actor-movement.md), including
feedback back into the originating Actor VM.

The existing MoveTo arrival and timeout checks now deliver
[MoveToFinished callbacks and waiters](https://docs.rove.wtf/notes/move-to-completion.md), with a bounded
event queue that survives pose coalescing.

[Local WalkSpeed writes](https://docs.rove.wtf/notes/walk-speed.md) now reach the predictor as ordered
settings and are replaced by fresh received speed observations.

[Partial movement inputs](https://docs.rove.wtf/notes/analog-movement.md) preserve their strength below
one, including commands relative to a pitched camera.

[Local Workspace gravity](https://docs.rove.wtf/notes/local-gravity.md) affects falling and jump-height
calculations while preserving received authority and ordered command handling.

[Direct root CFrame writes and root BasePart pivots](https://docs.rove.wtf/notes/root-transforms.md) reach
the predictor through the existing character-pivot command and feedback path.
BulkMoveTo batches and welded-member CFrame writes also forward their resolved
root pose when they actually move the current local character root.

[MoveDirection and GetMoveVelocity](https://docs.rove.wtf/notes/move-observations.md) now expose intended
walking input separately from physical velocity, with immediate Move updates and
sequence-checked prediction feedback for MoveTo.

Verification uses the official Luau VM, compact shared received fixtures, local
prediction, feedback, and the existing orbit regression. This is not a fresh
live-server, native Roblox, Windows, or RSS result. No server acceptance is
inferred from a locally predicted or encoded frame.


---

# Streaming VM startup snapshot

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/startup-memory

Live sessions (`rove join --session-seconds … --script`) and `rove replay-stream`
start the VM from a startup snapshot plus a projected view of the same received
world revision. Each received property is already shared through that view, so
`compact_snapshot` removes the `properties`, `origins` and `property_revisions`
sections from every node the view resolves.

Before this change, startup first copied the whole received world into one JSON
document (`WorldStore::to_snapshot`), normalized every node, and only then
compacted it. That document cost about 5.4 KiB per part. It also set the
process's peak RSS, and `build_runtime_snapshot` capped it at 20,000 nodes, so
larger places failed at startup with "world snapshot exceeds 20000 nodes".

## What changed

- `WorldView::for_each_snapshot_node` and `WorldView::snapshot_header`
  (client-core `world.rs`) produce the `to_snapshot` nodes one at a time, in the
  same order.
- `build_runtime_snapshot_from_view` (client-core `runtime_snapshot.rs`) runs
  the same per-node validation and normalization as `build_runtime_snapshot`.
  Both builders now share one `NodeBuilder`. A `reduce` callback runs on each
  finished node before the next one is produced. The node limit is the received
  store's own limit (400,000). `type_catalogs: false` leaves out `class_events`
  and `class_property_types`, which only the legacy C++ host reads and
  `compact_snapshot` already removed for the Rust host.
- `live_runtime::shared_startup_snapshot` streams the startup snapshot and drops
  the shared property sections from each node as it is built. `LiveRuntime` and
  `rove replay-stream` use it.
- `compact_snapshot` still runs against the projected view. It now rejects a
  pre-compacted node that the view can't resolve, so an early strip can never
  silently lose properties.

The whole-document `build_runtime_snapshot`, including its 20,000-node cap, is
unchanged for offline `rove replay` and the existing callers.

## Measured

`rust-client/examples/memory_bench.rs` builds a world of N parts through ordered
create deltas, as live reception does (each part has 9 properties, with 100
parts per Folder). It then projects the world, initializes the host and runs a
script that walks every descendant. `ROVE_BENCH_DOCUMENT=1` selects the old
document path.

```
bin/cargo build --release --locked --manifest-path rust-client/Cargo.toml --example memory_bench
/usr/bin/time -l rust-client/target/release/examples/memory_bench 50000 script.luau
```

| parts  | path     | startup-snapshot RSS | peak footprint |
|--------|----------|---------------------:|---------------:|
| 15,000 | document |             96.7 MiB |      103.9 MiB |
| 15,000 | stream   |             37.2 MiB |       38.5 MiB |
| 50,000 | document |            276.3 MiB |      314.2 MiB |
| 50,000 | stream   |             78.4 MiB |       87.5 MiB |

The 50,000-part world exceeds the old cap, so a live session would have
rejected it. The document row only measures the cost of that path.

## Tests

`runtime_snapshot::tests::streamed_view_snapshot_matches_document_builder_and_lifts_node_limit`
checks that the streamed snapshot equals the whole-document snapshot exactly.
It also checks that the reducer sees every node, that catalogs can be left out,
that reducer errors propagate, and that a world of 20,501 nodes streams while
the document builder still rejects it.

## Nodes built from the projected view (Rust host)

The Rust host could already build every node from the projected view when the
startup snapshot's `nodes` array is empty, but only unit tests used that path.
`shared_startup_snapshot` now uses it with the Rust host:

- `build_runtime_snapshot_from_view_selecting` keeps only the DataModel and
  service-root headers, which `RuntimeDeltaNormalizer::bind_snapshot_services`
  reads. Every other node is still validated and normalized, then dropped.
- The snapshot carries a `_rust_view_nodes` marker. `compact_snapshot`
  verifies the kept headers against the projected view, removes the marker,
  empties `nodes` and returns the number of view nodes.
- Other hosts keep the compact per-node headers.

This also removes a second size limit. The host rejects startup documents
over 8 MiB, and with per-node headers (about 100 serialized bytes each) a
live world of roughly 80,000 instances hit it ("world snapshot must be an
object no larger than 8 MiB"). A 100,000-part world now starts.

Two semantic differences had to be aligned first. A received `attributes`
or `collection_tags` section without an explicit `attributes_known` or
`collection_tags_known` flag counted as complete in the header path, but as
unknown in the view path. The view path (`rust_host/world.rs`) now uses the
header rule.

`rust-client/tests/startup_paths.rs` starts the same received world both ways
and compares what a Luau probe sees in each. The probe covers full names,
classes, parents (including service roots), child order, duplicate names,
names taken from the Name property, attributes, tags, `GetTagged` and
`LocalPlayer`. It found both differences before the fix.

| parts   | startup path              | peak footprint, trivial script | heavy script |
|---------|---------------------------|-------------------------------:|-------------:|
| 50,000  | document (original)       |                              - |    314.2 MiB |
| 50,000  | compact headers           |                              - |     87.5 MiB |
| 50,000  | view-built nodes          |                       50.4 MiB |     79.8 MiB |
| 100,000 | compact headers           |   fails (8 MiB startup limit)  |        fails |
| 100,000 | view-built nodes          |                              - |    142.3 MiB |

The "heavy" script walks and reads every descendant. Its remaining cost is
the Luau instance wrappers it creates (about 580 B per instance), not startup.

## Smaller received records

Each received instance is an `Arc<NodeRecord>`. The record was 128 bytes, so
with the Arc header the allocation was 144 bytes and mimalloc rounded it up to
its 160-byte size class. The record is now 112 bytes, which fits the 128-byte
class:

- `class_name` is a thin `ClassName` (`Arc<Arc<str>>`, one word) instead of a
  fat `Arc<str>`. The intern pool keys class handles by their interned
  string's address, and they deref to that `Arc<str>`, which default `Name`
  values still share.
- The presence flags live in the top byte of the created-sequence word
  (`seq_flags`). Sequences are local receipt counters, and anything above
  2^56 is an explicit error instead of a truncation.

`world::tests::node_record_fits_the_128_byte_allocation_class` guards the
layout. `packed_sequence_and_flags_are_independent_and_bounded` covers the
packing and the class sharing.

At 100,000 parts, the store dropped from 57.7 to 54.3 MiB (about 35 B per
instance), and peak footprint with a trivial script dropped from 83.1 to
77.9 MiB.

## Script reconciliation no longer expands every record

The host keeps untouched received instances as lazy entries (a shared record
handle plus flags). Reading a field through `NodeMap::values()` expands an
entry into a full `Node` wrapper with its own id, class, name and parent
strings, about 165 B per instance.

`lifecycle::reconcile` runs on every pump. To find live script ids it scanned
`nodes.values()` and filtered by class, which expanded every instance in the
world on the first pump. `ROVE_MEMORY_DIAGNOSTICS=1` reported 101,013 of
101,013 nodes materialized after init. The scan now uses
`matching_class_ids` and `is_live`, which read class and destroyed state
straight from the lazy entry. After init, and after 20 frame-pumping
executions, 13 nodes are materialized.

`lifecycle_tests::reconcile_over_projected_world_keeps_untouched_records_unmaterialized`
guards this. On the old code it fails with "507 of 507" materialized.

| parts   | peak footprint before | after    |
|---------|----------------------:|---------:|
| 50,000  |              50.4 MiB | 38.7 MiB |
| 100,000 |              77.9 MiB | 61.5 MiB |

(Trivial script, with the smaller records from the previous section.)

The benchmark has two new switches for this kind of hunt.
`ROVE_BENCH_WORLD_ONLY=1` measures `World::from_snapshot` alone, before VM
init. `ROVE_BENCH_REPEAT=N` runs the script N times.

## Property reads no longer expand records

`get_property_from_world` fetched the node with `NodeMap::get`, so every
property read (`part.Position`, `part.Transparency`, ...) expanded and cached
a full wrapper. `IsA` did the same through `ensure_property_scriptable`
(along with eight other class-only lookups in `instance_helpers`, `lifecycle`
and `service_requests`), and those now use `NodeMap::class_name`.

`NodeMap::with_node` and `NodeEntry::with_node` hand a read-only closure the
cached Node when one exists. For an untouched received record, they build the
same Node that `node()` would and drop it afterwards. Writes still expand
exactly the node they change.

A 50,000-part script that sums `Position.Y` over every BasePart returns the
same value. It now ends at 70.2 MiB instead of 78.3 MiB, with 13 instead of
50,013 nodes materialized.

`world_tests::property_reads_on_projected_records_do_not_expand_wrappers`
checks values and laziness. On the old path it fails with "5 -> 205".

## Instance wrappers share the record's ID

The Luau userdata behind each Instance (`InstanceHandle`) kept its own `String`
copy of the node ID. It now holds an `Arc<str>` taken from
`NodeMap::shared_id`, which for received instances is the store's own ID
allocation. Walking 50,000 parts with `GetDescendants` dropped from 70.1 to
69.0 MiB, about 22 B per wrapper. The rest of the roughly 400 B per wrapper
is Luau and mlua bookkeeping: the userdata, mlua's per-userdata
`Rc<RwLock<_>>` box, and the weak cache table's ID-string key.

## Child lookups are no longer quadratic

`NodeMap::children` (used by `GetChildren`, `FindFirstChild`, `WaitForChild`
and member-style child access) deliberately kept no all-world index. A small
bounded cache covered a few repeated parents, and every other call scanned
the whole node order. A script that calls `FindFirstChild` on every
descendant was therefore quadratic: 8,000 instances took 0.99 s, and 50,000
ran past the 2-second budget.

The map now builds a compact `ChildIndex` (parent ID -> positions in the order
slice) after `CHILD_INDEX_AFTER_SCANS` (4) full scans with no mutation in
between:

- Every `&mut self` entry point (`get_mut`, `insert`, `remove`,
  `prune_far`, `compact_destroyed`, `values_mut`) drops it.
- It records the order slice's pointer and length and rebuilds for any other
  slice.
- Every child it returns is re-verified with `NodeEntry::is_child`, and it
  falls back to a scan on any mismatch.
- Actor forks start without one.

The cost is about 4 bytes per live child plus one boxed key per parent
(roughly 0.4 MiB at 50,000 parts), and only while scripts query children
repeatedly between mutations.

| instances | `FindFirstChild` on every descendant, before | after   |
|-----------|---------------------------------------------:|--------:|
| 2,000     |                                      0.061 s | 0.003 s |
| 8,000     |                                      0.99 s  | 0.011 s |
| 50,000    |                     over the 2 s budget (~40 s) | 0.071 s |

`world_nodes::tests::child_index_matches_full_scans_across_mutations` compares
the index with a full scan across reparenting, destruction, insertion,
removal, a different order allocation and forks.

`GetDescendants` grouped the whole world by parent (a temporary
`HashMap<String, Vec<&str>>`) on every call, so calling it once per model was
quadratic too. `NodeMap::indexed_descendants` builds the child index on first
use (each call was O(world) anyway) and walks only the subtree. It keeps the
same breadth-first order, no-repeat and cycle guard, synthetic
attribute-holder skipping and 400,000 cap, and it re-verifies every edge,
falling back to the old grouping on any mismatch.
`world_nodes::tests::indexed_descendants_match_the_grouping_traversal` compares
it with a copy of the old algorithm over cycles, destroyed nodes, skipped
subtrees, limits and a reparent.

| instances | `GetDescendants` on every Folder, before | after   |
|-----------|-----------------------------------------:|--------:|
| 5,000     |                                  0.030 s | 0.009 s |
| 20,000    |                                  0.349 s | 0.040 s |
| 50,000    |                                        - | 0.107 s |

## Local instances share their constructor defaults

`Instance.new` copied every constructor default into the node. As
`serde_json` values, that is 20-45 KiB per Part: each tiny nested value
(`{"$vector3":[..]}`, `{"$enum":{..}}`) is a full 11-slot BTreeMap leaf
(640 B blocks). Creating 3,000 local Parts reached 166 MiB RSS, and the
live heap held 87,175 such blocks.

- `NodeData.properties` is now a `rust_host::property_map::PropertyMap`: the
  node's own values plus a pointer to the class's static catalog records,
  with tombstones for removed defaults and copy-on-write `get_mut`. It
  behaves exactly like the copied map: same keys, values, sorted iteration,
  serialization and `Index` panics. `property_map::tests` checks every
  operation against a copied `Map`. `Clone()` still materializes a full map,
  so its semantics are unchanged.
- The local create mutation row carries only the node's own values plus
  `_constructor_defaults: true`. The Actor import
  (`apply_actor_create_for_replay`) rebuilds the shared defaults from it
  (`create_row_properties`). Replies and Actor status rows are expanded back
  to the full form (`expand_create_row`), so external observers see the same
  JSON as before.
- `mutations` in a reply are capped at 2 MiB of serialized rows (the prefix
  is kept, and `mutations_truncated` reports how many were dropped).
  Previously a script that built a few thousand local instances in one step
  failed the whole call with "persistent response exceeds 8 MiB". Nothing in
  the host replays reply mutations; Actors read them from the world effects
  during the step.

| 3,000 local Parts | RSS after the script | peak footprint |
|-------------------|---------------------:|---------------:|
| before            |            166.4 MiB |      >160 MiB  |
| shared defaults   |             93.5 MiB |       99.8 MiB |
| + compact rows    |             64.9 MiB |       55.9 MiB |

`Clone()` keeps its full-map pipeline (pivot, scale, attachment and joint
preservation, reference remapping) and then stores the result with
`PropertyMap::from_full`. Values equal to the class default are not kept,
missing defaults become hidden, and `to_map()` is exactly the built map.
`write_row_properties` writes clone and `Instance.new` create rows as the
node's own values plus `_constructor_defaults` and `_hidden_defaults`;
`create_row_properties` and `expand_create_row` honour both.
`world_tests::compact_create_rows_round_trip_constructor_defaults` and
`property_map::tests::from_full_round_trips_any_map_against_defaults` check
the round trips with real Part defaults.

| 3,000 clones of a local Part | RSS after the script | live heap |
|------------------------------|---------------------:|----------:|
| before                       |            161.6 MiB | 67.35 MiB |
| shared defaults              |             95.8 MiB | 13.18 MiB |
| + compact clone rows         |             71.2 MiB |         - |

## Local overrides use a small sorted map

Writing a property on a received instance (or naming and parenting a local
one) stores it in `NodeData.local_overrides`, which was a `serde_json::Map`.
That is a BTreeMap whose first leaf is a 640-byte block even for one entry.
`rust_host::small_map::SmallMap` keeps the entries in one sorted, exactly
sized boxed slice with the same `get`/`insert`/`remove` results, sorted
iteration and serialization (`small_map::tests::behaves_like_a_json_map`
checks each operation against `Map`). A `Vec`'s first growth would reserve
four 56-byte slots (a 224-byte block) for what is usually one entry; exact
sizing makes one entry a 64-byte block plus its key, and the slice header is
16 bytes instead of 24 (`small_map::tests::storage_is_exactly_sized_and_the_header_is_two_words`).

| one `Transparency` write on each of 50,000 received parts | live heap | RSS      | 640 B blocks |
|-----------------------------------------------------------|----------:|---------:|-------------:|
| before                                                    |  95.3 MiB | 155 MiB  |       50,257 |
| after                                                     |  75.5 MiB | 122 MiB  |          255 |

Exact growth then removed the per-part 224-byte block (debug build,
`Transparency` written on each of 20,000 received parts: 20,008 blocks of 224
bytes became 6; live heap 36.4 to 33.3 MiB, RSS 71.6 to 63.7 MiB, about 153 B
per written part). It applies equally to `attributes` and `revisions`.

With the three maps' headers at 16 bytes and `PropertyMap`'s hidden-key list
also a boxed slice, `NodeData` is 128 bytes, down from 160: 32 B less for every
written received part, local instance and clone (in the same run, 20,000
blocks moved from the 160-byte class to the 128-byte class;
`world_tests::node_data_fits_the_128_byte_allocation_class`). Adding a new key
reallocates the slice, which is cheap at these sizes.

After that, a write still cost 376 B per part (measured by size class against
a read-only run): the expanded host wrapper (`NodeEntry::node_mut`: a 128-byte
boxed `Node` plus its own ID, class, name and parent strings, about 180 B), the
128-byte `NodeData`, and the override entry and key (80 B).

## Writes keep the shared record plus an overlay

A write that changes no header field (anything but `Name` and `Parent`, from a
script or from engine feedback) no longer expands the wrapper. The entry's
8-byte slot (`world_node_entry::Slot`) holds empty, a boxed full `Node`, or,
with its low bit set, a boxed `NodeData` overlay over the still-shared record,
so the entry stays 32 bytes in a 48-byte `Rc` block. `NodeMap::data_mut` gives
the overlay to `set_property`, `set_engine_property` and `bump_local_revision`
with the same cache bookkeeping as `get_mut`.

Readers:

- Header reads (ID, class, name, parent, flags) use the shared record.
- `with_node` (and so `get_property`) copies the overlay into its temporary
  `Node`; `has_tag`, `attribute` and `local_revision` read it in place.
- `NodeMap::is_materialized` answers "does this node have local state"
  without expanding; `stub_cannot_have_property`, pathfinding and joint reads
  use it instead of `peek(..).is_some()`.
- Anything that needs a `&Node` (`get`, `peek`, `materialized_values`) expands
  the overlay into a full wrapper first, moving the same `NodeData` box, so no
  walk over local state can miss it. `prune_far` skips overlays (they hold
  writes, so they are never pristine) without expanding them.

`world_tests::writes_on_received_records_keep_the_shared_record_plus_an_overlay`
writes, reads back and writes again from reads on 50 parts (all stay
overlays), checks that a copied map (an Actor fork) writes its own overlay,
that `peek` expands one with its data intact and with identical reads, and that
a `Name` write still expands.

| 20,000 received parts, debug build      | per written part | 128 B blocks | 8 B blocks |
|-----------------------------------------|-----------------:|-------------:|-----------:|
| full wrapper per write                  |            376 B |       60,276 |     64,540 |
| overlay                                 |            208 B |       40,276 |      3,540 |

208 B is the 128-byte `NodeData`, the 64-byte override entry and its 16-byte
key. Writing, reading back and writing again keeps the same numbers. Reading a
written part takes about the same time as reading an untouched one (8.8 us
against 10.4 us per read in the debug build). At 50,000 parts a write on every
part adds 10.9 MiB of live heap (47.6 to 58.5 MiB); full wrappers at 376 B per
part would add about 17.9 MiB (calculated, not measured at this size).

`NodeData.revisions` (per-property wire revisions) is now a `SmallMap<u64>`
(24 bytes inline) instead of a `HashMap` (48). That takes `NodeData` from 184
to 160 bytes, out of the 192-byte allocation class: 32 B less per written or
local instance (calculated from the size classes, not separately measured).
`world_tests::node_data_fits_the_160_byte_allocation_class` guards it.

`NodeData.attributes` (attributes set locally or on materialized instances)
is now a `SmallMap` too. Before the change, one `SetAttribute` on each of
3,000 local Folders added 5.05 MiB of live heap (about 1.7 KB per instance,
two extra 640-byte blocks each). The same one-entry map change cut
`local_overrides` from a 640-byte leaf to about 80 bytes; the after-number
for attributes was not measured because the disk was nearly full.
`HashMap` iteration order was arbitrary; the sorted map is deterministic.

Moving parts kept expanding them until four readers on the CFrame path were
changed to read without caching a wrapper: `pivots::live` (now
`NodeMap::is_live`), `owned_part_transform::prepare` and the pose-batch
validation in `apply_pose_command` (now `with_node`), and
`compact_node_if_needed`, which checks the local data in place
(`NodeMap::local_data_matches`, given a plain `fn` so it cannot reach the
map). Pose, scale and curve writes use `data_mut`. The overlay test also moves
two parts (`CFrame`, `Position`, rotated `CFrame`) and checks every alias read
and that no overlay was expanded.

Each moved part still keeps about 4.3 KB (2,000 parts, one `CFrame` write each,
measured as allocator `used_bytes` three steps later: 4.51 to 12.75 MiB). Almost
all of it is the four transform overrides the pose path stores (`CFrame`,
`Position`, `Orientation`, `Rotation`; `movement::part_fields`): every nested
JSON object (`{"$cframe":{..}}`, `{"$vector3":[..]}`) is a 640-byte BTreeMap
leaf, five per part. The three aliases can be derived from `CFrame` on read
(`part_transform_aliases::alias` already does), but the pose rows and several
readers of `local_overrides` expect them stored, so dropping them needs those
readers checked first. The allocator also kept about 13 MiB more committed than
used after the move (freed pose rows sharing pages with live overrides).

## `Destroy` no longer scans the world

`hierarchy_events::prepare` (run for every Destroy and reparent) grouped the
whole world by parent to find the affected subtree. It now asks
`World::live_children`, which is `NodeMap::children` over the receipt order
and so the child index.

The index also no longer drops on every `get_mut`/`remove`. It journals up
to 256 mutated IDs, and child queries re-check those individually: a stale
edge is skipped, and a record that gained this parent is inserted at its
order position. Inserts, pruning and order changes still rebuild it.
`GetDescendants` rebuilds when anything is dirty.

| world size | 1,500 `Destroy` calls, before | after   |
|------------|------------------------------:|--------:|
| 1,000      |                       0.21 s  | 0.044 s |
| 4,000      |                       0.60 s  | 0.054 s |
| 16,000     |          over the 2 s budget  | 0.143 s |
| 50,000     |          over the 2 s budget  | 0.399 s |

The rest of the per-`Destroy` cost was `material_history::capture`. It
alternates `first_live_id_of_class("MaterialVariant")` and
`("MaterialService")` against a single-entry class cache that every
`get_mut`/`insert` also cleared, so each call scanned the world. The cache
now keeps up to 8 classes and a mutation forgets only the touched node's
class (`world_nodes::tests::class_cache_holds_several_classes_and_forgets_only_the_touched_class`).
1,500 destroys in a 50,000-instance world went from 0.399 s to 0.080 s
(16,000: 0.032 s). 3,000 local creates take 0.025 s at both 1,000 and 50,000
instances.

`print`/`warn` looked up every LogService with `of_class`, a scan of the
whole world per call: 2,000 prints took 0.565 s at 50,000 instances
(0.017 s at 1,000). `NodeMap::class_ids` caches the IDs of a class with the
same class-scoped invalidation and is now used for LogService, and for the
Player and Terrain scans in `movement` (inside an ancestry walk) and
`instance_helpers`. 2,000 prints now take 0.0075 s at 50,000 instances.

Every pump also scanned the world twice. `lifecycle::reconcile` listed
Script/LocalScript IDs with `matching_class`, and `actors::step_with_received`
walked the receipt order looking for Actors. Reconcile now uses
`NodeMap::class_ids_any`, which keeps the same interleaved table order as the
scan and is cached until a node of those classes changes or anything is
inserted or removed (a rehash can reorder the table). The Actor walk is
skipped when the cached Actor list is empty. `actors::has_planned_vm`
(also once per pump) uses the same cached Actor list instead of scanning
every record for the class.

| instances | per-pump overhead, before | after    |
|-----------|--------------------------:|---------:|
| 1,000     |                  ~0.03 ms | 0.033 ms |
| 20,000    |                   ~1.2 ms | 0.043 ms |
| 50,000    |                   ~4.6 ms | 0.094 ms |

`instance_cache_table` (run by every `instance()` call, cache hits included)
no longer sweeps dead-world buckets on a hit; it sweeps only when it creates
a cache. A hit also checks that its world is still alive, because a dead
world's address can be reused by a new one. Wrapping 808,000 instances
(40 `GetDescendants` over 20,000 parts) takes about 0.7 us per instance.

`humanoid_health::protected` (each `TakeDamage` and each received Health
change) walked every instance looking for ForceFields; it now checks the
cached `class_ids("ForceField")` with the same live-parent rule.

## Zero-JSON packed binary reads, 24-byte host entries, and steady-state fast paths

- **Lossless 53-bit `f64` `CFrame` packing & eager wire create packing**:
  `PackedProperties` now encodes `$cframe` payloads with full `f64` positions
  and compact/identity/quaternion rotations directly in `TypedBytes` (instead of
  spilling to `OverflowProperties` + zstd), adds contiguous 8-byte `u64` key
  prefixes on `PropertyShape`, and shrinks per-thread `DecodedPathCache` to 32
  entries / 64 KiB. `replication::new_instance` eagerly packs multi-property
  creates (`>= 96 B`) into `Arc<PackedProperties>` and avoids intermediate
  `json!` deep-clones; `RuntimeDeltaNormalizer` and `ProjectionContext` share
  `ClassPropertyTypeIndex` and `ServiceRootsMap` via `Arc` without per-delta
  map clones.
- **24-byte `NodeEntry` & shared `node_order` `Arc<str>` handles**:
  Packing all entry flags into `world_node_entry::Slot` shrinks `NodeEntry`
  from 32 B to 24 B (`Rc<NodeEntry>` mimalloc class 48 B -> 40 B), and
  `World::from_snapshot` reuses `ReadOnlyNode::shared_id()` +
  `bootstrap_projected_stub`, eliminating 100,000 duplicate `Arc<str>`s at
  100,000 parts. Despawn/removal paths across `WorldStore`, `NodeMap`,
  `instance_state::Receiver`, `Mailbox`, and `Scheduler` shrink excess capacity
  back down via `shrink_to`.
- **Zero-JSON typed property reads (`ReadOnlyNode` -> `ProjectedNode` -> Luau)**:
  `ReadOnlyNode` and `ProjectedNode` expose direct binary slice decoders
  (`property_bool`, `property_i64`, `property_f64`, `property_str`,
  `property_cow_str`, `property_vec2`, `property_vec3`, `property_color3`,
  `property_cframe`, `projected_position_vec3`, `projected_size_vec3`,
  `projected_cframe`, `metadata_u64`). `InstanceHandle::__index` filters
  class-scoped `Attachment` and `InputObject` keyed getters in `O(1)` and
  decodes untouched `BasePart` properties straight from `TypedBytes` into
  `mlua::Value` across both direct and deferred hook paths with zero `Node`
  wrappers and zero `serde_json::Value` allocations.
- **Catalogs, spatial broadphase, 60Hz physics/GUI, and pump skips**:
  `runtime_sources` and `engine_classes` cache pinned class/player-script
  catalogs in `OnceLock` and `.rodata` slices; `geometry` rejects non-overlapping
  parts via world-space AABB / ray-slab broadphase before ancestor walks or
  narrowphase; `LivePhysicsSimulator` shares `Arc<[Aabb]>` colliders across 60Hz
  substeps; `gui` uses stack layout structs + reusable `LayoutScratch`; and
  `scheduler`, `lifecycle::reconcile`, and `actors` skip unchanged frames in
  `O(1)`.

## Overall, 50,000 and 100,000 received parts

Peak memory footprint, maximum RSS, and CPU timings measured on macOS arm64
(`--release`). "Trivial" returns `#workspace:GetChildren()`; "folder walk"
iterates `workspace:GetChildren()` -> `folder:GetChildren()` and sums
`part.Position.X` across every part (100 handles live per folder); "`hello.luau`"
evaluates `#workspace:GetDescendants()`; "heavy walk" walks
`workspace:GetDescendants()` and sums `part.Position.X` over every `BasePart`.

| parts | stage / workload | peak footprint | max RSS | Luau walk CPU | process `real` (`user` + `sys`) |
|------:|------------------|---------------:|--------:|--------------:|--------------------------------:|
| 50,000 | original whole-document start (heavy) | 314.2 MiB | - | - | - |
| 50,000 | streamed per-node headers (heavy) | 87.5 MiB | - | - | - |
| 50,000 | view-built nodes (heavy / trivial) | 79.8 / 50.4 MiB | - | - | - |
| 50,000 | lazy property reads + shared IDs (heavy / trivial) | 67.7 / 38.7 MiB | - | - | - |
| **50,000** | **Wave 8: trivial (`#workspace:GetChildren()`)** | **33.3 MiB** | **43.5 MiB** | - | **0.33 s** (`0.25 + 0.06 s`) |
| **50,000** | **Wave 8: folder walk (50k `Position.X` reads)** | **35.4 MiB** | **45.5 MiB** | **0.056 s** | **0.35 s** (`0.29 + 0.05 s`) |
| **50,000** | **Wave 8: `examples/hello.luau` (`#GetDescendants()`)** | **53.6 MiB** | **64.0 MiB** | - | **0.68 s** (`0.29 + 0.06 s`) |
| **50,000** | **Wave 8: heavy walk (`GetDescendants` + 50k `Position.X`)** | **52.4 MiB** | **62.5 MiB** | **0.066 s** | **0.55 s** (`0.36 + 0.09 s`) |
| 100,000 | pre-Wave 8 view-built nodes (heavy / trivial) | 142.3 / 61.5 MiB | - | - | - |
| **100,000** | **Wave 8: trivial (`#workspace:GetChildren()`)** | **52.2 MiB** | **62.3 MiB** | - | **0.66 s** (`0.53 + 0.12 s`) |
| **100,000** | **Wave 8: folder walk (100k `Position.X` reads)** | **55.6 MiB** | **65.8 MiB** | **0.123 s** | **0.83 s** (`0.68 + 0.13 s`) |
| **100,000** | **Wave 8: `examples/hello.luau` (`#GetDescendants()`)** | **91.0 MiB** | **101.4 MiB** | - | **0.79 s** (`0.64 + 0.14 s`) |
| **100,000** | **Wave 8: heavy walk (`GetDescendants` + 100k `Position.X`)** | **91.3 MiB** | **101.4 MiB** | **0.159 s** | **1.02 s** (`0.79 + 0.19 s`) |

At 100,000 parts (`101,001` nodes), the received `WorldStore` stage is **47.8 MiB**
(**333 B/node**, down from 57.7 -> 54.3 MiB), and reading `Position.X` across all
100,000 parts adds only 0.3 MiB over holding the `GetDescendants()` handle table.

## Still open

- **Instance wrappers (about 228 B of Luau heap each, plus mlua's 48 B box).**
  Measured with 20,201 live handles: the weak cache costs about 125 B of Luau
  heap per handle (removing the insert cut 6,050 to 3,580 KiB), mostly the
  interned ID-string key and its hash slot.
  Plan: give every node a small stable integer handle (a `u32` slot that
  `NodeMap` hands out and never reuses while any wrapper for that node could
  exist), key the cache by that integer, and store the integer instead of the
  `Arc<str>` in `InstanceHandle`. Identity stays per ID, because a slot maps
  to exactly one ID for the node's lifetime and destroy/recreate keeps the
  ID's slot. Expected saving is about 60-80 B per wrapper. It needs a test
  that a wrapper obtained before and after a destroy/recreate of the same ID
  stays `==`, as today.
- **Failed member lookups (about 50 us against 1.4 us for a hit).** More than
  half is Luau's C++ exception throw and unwinding. Plan: answer common
  misses without throwing where Roblox semantics allow it (for example
  `FindFirstChild`-style paths that already return nil). Keep the error path
  itself unchanged, since switching Luau to `longjmp` changes how errors
  cross mlua's Rust frames and needs its own review.
- **Pose writes per step.** Every `CFrame` write appends a full `set`
  mutation row (about 500 B) to the step's effects. More than 16,384 of them
  in one non-yielding step fails with "pose mutation row limit exceeded"
  (for example 2,000 parts moved 10 times in one loop), and memory grows
  about 40 MiB per 80,000 writes until the step ends. A `CFrame` write also
  costs about 15 us against about 2 us for `Transparency`/`Size` (flat in
  world size). Plan: coalesce repeated `set` rows for the same ID and
  property that come after every consumer's cursor. Actor sync reads rows by
  position during the step (`actor_shadow`, `mutation_cursors`), so rows
  already consumed must not be rewritten. Then raise or remove the limit.
  Coalescing is harder than it looks. Several in-step readers depend on row
  positions: movement intents record a `mutation_cursor`, MaterialService
  edits rows after a saved cursor, humanoid health tags the last row, and
  curves count rows. Removing a row shifts every later cursor, and updating an
  earlier row in place moves a later value before cursors recorded after it.
  A fix needs those readers to switch to stable row sequence numbers first.
  A CPU sample of the write itself (`movement::set_part_transform`) puts
  about 35% in `pivots::bulk_move::commit`. Another part is reading the
  received transform when overflow zstd blocks are present:
  `PackedProperties::get` decompresses its shared zstd payload whenever it
  misses `DecodedPathCache`. That cache is deliberately bounded (32 entries,
  64 KiB), so moving thousands of distinct overflow-backed parts per frame
  trades CPU for that fixed RAM ceiling.


---

# sunc update

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/sunc-update

this is the current rust runtime snapshot, with the official luau vm.

- the engine bindings and host now run in rust by default.
- scripting includes the latest scheduler, script tracking, debug and signal work.
- world updates cover movement, physics, attributes, tags and property events.
- the terminal ui adds game search, a luau console, artwork and ram/ping graphs.
- the windows package includes the MIT license and dependency notices.

## follow-up fixes

- `GetFullName()` leaves `game` out of descendant paths and keeps detached ancestors.
- the actor test now expects only the new VM's connection after replacement, and checks that old handles cannot change it.
- game scripts can use `FloatCurveKey` and `RotationCurveKey`, including inside actors.
- both command-line entry points use the same user agent. the VM bridge includes the C++ header required by MSVC.
- physics tests include receipt revisions and anchoring state, advance queued callbacks, and check every Actor command batch even when callbacks span frames.

## verification

the first regression fix passed all 914 macOS runtime tests on `3ca894c`, using rust 1.92.0. both command-line entry points also passed compilation after the shared-identity fix.

the [windows workflow](https://github.com/alexkkork/roblox-client/actions/workflows/rust-desktop.yml) checks the core, official VM, all client test targets, terminal frontend and real worker protocol. a separate job builds the release package and runs the packaged examples on windows. failed tests remain failures, and the full client suite reports all failing targets in one run.

these are offline build and runtime checks, not a new live sunc score or a live windows game-session test.

the optional decompiler needs the separately installed Tovek backend. this repo includes its MIT notice and pinned installation metadata, not the executable.


---

# windows

> Engine note from the Rove documentation: https://docs.rove.wtf/notes/windows

use 64-bit windows 10 or 11. the normal build is rust with the official luau vm. python and a separate openssl install aren't needed.

## build

install the rust msvc toolchain, cmake, and visual studio build tools with **desktop development with c++** and a windows sdk. open a new powershell in the checkout:

```powershell
.\build-windows.ps1
```

if powershell blocks downloaded scripts, inspect the file and run `Unblock-File .\build-windows.ps1`. the script builds and copies the executable, ui, and sample world into `dist/rove-windows-x64`. the `rust desktop` github workflow runs on windows and uploads the same package after its tests pass.

## run

in the extracted package folder:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/hello.luau --json
.\rove.exe serve --snapshot tests/fixtures/world_snapshot.json
```

open the local url printed by `serve`. keep the `ui` folder beside `rove.exe`; it also accepts `--ui-root PATH`. these commands use a local fixture and do not join a live game.

## text and fonts

font measurement now runs in rust on windows too. it reads installed font files for textservice, gui automatic sizing, and the read-only `TextBounds` and `TextFits` properties. wrapping preserves unicode graphemes; shaping handles kerning, combining marks, and joined scripts.

the client looks for the newest content directory under `%LOCALAPPDATA%\Roblox\Versions`. set `ROBLOX_CONTENT_DIR` or pass `--content-root PATH` to the local run, replay, repl, console, or serve commands to select a different content directory. a missing font or glyph gives an explicit error; there is no silent system-font substitution or font download.

the package also has open noto fonts for an offline check, without a roblox installation:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/text-service-smoke.luau --content-root tests/fixtures --json
```

that command's sourcesans alias is a test fixture, not a production font replacement. measurements are not a pixel-perfect roblox rendering claim. each runtime retains up to 2 mib of cached font file data and 512 kib of measurement entries; shaping metadata and active requests use additional memory.

## collision queries

`Shapecast` sweeps a part through the local world. `GetPartsInPart` finds parts whose occupied geometry overlaps it. both run in rust, including rotated primitives, decoded meshes, filters, and world updates. missing mesh collision data stays an error. these queries don't move the character or replace the physics solver.

the package includes a self-contained 12-check script:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/spatial-query-smoke.luau --json
```

## model transforms

model pivots and bounds also run in rust. the package has a 12-check script for `GetPivot`, `GetBoundingBox`, `GetExtentsSize`, offsets, cloning, and nested transforms:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/model-pivots-smoke.luau --json
```

## camera projection

camera screen coordinates and rays run in rust too. they use the host viewport, camera rotation, field of view, and device/core ui insets. lens modes and viewport changes also reach actor vms. this is camera geometry; it does not draw the scene.

the package includes a 16-check offline script:

```powershell
.\rove.exe run --snapshot tests/fixtures/camera_projection_snapshot.json --script examples/camera-projection-smoke.luau --json
```

## model scaling

`ScaleTo` and `GetScale` resize local model geometry, joints, effects, and physical properties in rust. scaling back restores the saved originals, including on clones. animator pose scaling is still unavailable.

the package includes a 15-check script:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/model-scaling-smoke.luau --json
```

## attachments and bones

local and world attachment coordinates, axis setters, bone poses, and constraint lookup run in rust. ancestor movement and received updates also refresh property signals. this adds rig math; animation playback and constraint simulation are separate features.

the package includes an 18-check script:

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/attachment-transforms-smoke.luau --json
```

## batch moves and joint queries

`BulkMoveTo`, connected-part and joint queries, assembly roots and joint activity run in rust. batch moves validate the complete rig before changing it; Actor replay rejects stale poses. this is local movement, with the limits in [bulk-move.md](https://docs.rove.wtf/notes/bulk-move.md).

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/bulk-move-smoke.luau --json
```

## joint offsets and motor poses

`C0` and `C1` move the connected branch with its root fixed. `Motor6D.Transform` waits until after `PreSimulation`. received poses and Actor replay use the same Rust solver. details and current limits are in [joint-poses.md](https://docs.rove.wtf/notes/joint-poses.md).

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/joint-poses-smoke.luau --json
```

animation tracks now move Motor6Ds and Bones, with local sequence registration,
blending and fades. the [animation guide](https://docs.rove.wtf/notes/animation-poses.md) covers the limits.

```powershell
.\rove.exe run --snapshot tests/fixtures/world_snapshot.json --script examples/animation-poses-smoke.luau --json
```

## private files and console

the console uses a random token and a loopback-only tcp port. its endpoint file is private and disappears when the process closes. account files and their directory must allow access only to your windows user, system, and administrators. create a dedicated directory before saving any credentials:

```powershell
$private = Join-Path $env:LOCALAPPDATA 'rove\secrets'
New-Item -ItemType Directory -Force $private | Out-Null
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$acl = New-Object System.Security.AccessControl.DirectorySecurity
$acl.SetSecurityDescriptorSddlForm("O:${sid}D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;${sid})")
Set-Acl -LiteralPath $private -AclObject $acl
```

save the cookie as `roblox-cookie.txt` inside that directory, then pass its path with `--credential-file`. existing files copied with their old permissions may need their acl corrected too. keep credentials out of commands and logs.

for a local console alongside the preview:

```powershell
.\rove.exe serve --snapshot tests/fixtures/world_snapshot.json --lease-root "$env:LOCALAPPDATA\rove" --socket "$private\console.json"
```

in a second terminal:

```powershell
.\rove.exe submit --socket "$env:LOCALAPPDATA\rove\secrets\console.json" --script examples/hello.luau
.\rove.exe leave --socket "$env:LOCALAPPDATA\rove\secrets\console.json"
```

windows ram readings use the process working set and its recorded peak. the lua memory option limits the vm allocator, not total ram. cold-property paging uses a private temporary file with delete-on-close.

the native windows checks cover the vm, local scripting, crypto, memory readings, console authentication, file permissions, browser startup, and font-backed text layout. they don't prove live roblox server acceptance or full engine compatibility. unsupported operations remain explicit errors.

