# Rove compatibility and mlua comparison

Compared `alexkkork/rove` commit `2cc9b06f52eb7f6eefe9472e7c74facfbeeff521`
with this branch. Rove is MIT-licensed; its Roblox-checked tests informed the
small compatibility changes below. See `UPSTREAM-NOTICES.md` for attribution.
This is not a claim of complete parity or a performance benchmark.

## Requested features

| Area | Current branch and next work |
| --- | --- |
| Constructors and property types | Instance and datatype constructors, reflection/type conversion and property setters already exist. Rove has additional checked argument/error rules; compare each against existing tests before adapting. |
| Environments | This runtime has its own script environments and VM hooks; Rove's executor/environment model is different. Isolation and yield behavior need targeted regression tests, not a wholesale swap. |
| HttpService JSON | `runtime_ext.rs` already implements JSON encode/decode including tagged numeric and buffer values; it has Studio-based tests. Compare remaining edge cases separately. |
| Attributes/tags | Existing implementations include name/type checks and events. Compare error messages and invalid inputs individually. |
| Datatypes | Many CFrame, Vector, Color3, UDim2, DateTime and Random methods already exist. Vector3 extrema, signed angle and fuzzy comparison were adapted using Rove's Roblox-checked cases; additional methods, error behavior and API-dump capability checks need individual tests. |
| DateTime | Rove's tested whole-second ISO output, timestamp truncation and Unix constructor range checks are adapted in `ltypes.rs`. Full microsecond storage, local-time semantics, constructor rules and Boost-compatible ISO parsing remain unported; current storage is millisecond precision. |
| Lowercase reads | The runtime already resolves lowercase member reads and prioritizes exact children; it now avoids case-folding a child name. Distinct alias function identities still require further comparison. |
| Mass | Current `Mass`, `AssemblyMass` and `GetMass` calculations already operate in float32. They use simplified density/assembly approximations, not the entirety of Rove's physics model. |
| Player:Kick | Implemented in `players_chat.luau` and the player session, with a per-session regression. Live disconnect behavior should still be verified on device. |
| HTTP headers | Rove's HttpGet and UNC request headers are attached to its executor APIs, not equivalent to Studio HttpService requests. This branch does not expose those executor APIs; it has Studio-specific HttpService headers and restricts script-supplied Roblox headers. No identity/fingerprint header was added to arbitrary game HTTP requests. |
| Large-game speed | This branch already caches its journal-driven joint graph in `world_part.rs`, has event/queue-based script startup, and caches material lookups during scene sync. These are different architectures from Rove's headless host; their real-device effects remain unmeasured. |

## mlua source comparison

Both copies declare mlua 0.12.2. Comparing `vendor/mlua/src` with Rove's
`rust-runtime-sys/vendor/mlua/src` found changes in `luau/mod.rs`, `state.rs`,
`state/raw.rs`, `state/util.rs`, `thread.rs`, `types/app_data.rs`,
`userdata/util.rs`, `util/error.rs`, and `util/userdata.rs`. Rove also retains
upstream tests, benchmarks and examples omitted from this vendor copy; most of
those files do not represent changes to the runtime implementation.

- This branch adds current-thread handling for raw Instance callbacks, stack
  and userdata fast paths, deferred native compilation of `--!native` code,
  selectively configures compiler flags, and caches recent `AppData` lookups.
- Rove alters `Lua::globals` for its separate script environments, enables
  coroutine/finally and fast-pcall flags, changes callback errors and userdata
  member lookup/assignment behavior, names or clones C closures, and resumes
  scheduled threads with a fresh C-call budget.
- Several Rove modifications call `rove_*` functions provided by Rove's own
  patched VM / ABI adapters; they cannot be copied in isolation. Conversely,
  rustudio's direct bridge and native compilation depend on its own extensions.
  VM flags and different callback stack accounting can change correctness.

Neither tree demonstrates a speed advantage on this phone without equivalent
benchmarks. No files under `vendor/` or shared modules were modified by this
review, and no executor fingerprint or network identity was introduced.
