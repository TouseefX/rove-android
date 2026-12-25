# Provenance of `vendor/luau0-src` (version 0.22.0+luau751)

This is the repo's single Luau stack, shared by the production host
(`rustudio-vm` via the root workspace's `[patch.crates-io]`) and the r-engine
spike (`crates/rustudio-rstack-host`, whose `[patch.crates-io]` points here by
relative path). It is Luau **0.751** with two layers of patches applied, in
order:

1. **r-engine's patches** — from `Anime-Vanguards/r-engine@daa1228`
   (the rev `r-interface@b3142c09` pins). The patch files are vendored at
   `patches/r-engine/luau/NN-*.patch` (repo root) with pins in
   `patches/r-engine/luau/upstream.json`.
2. **rustudio's patches** — the delta over the r-engine-only tree, recorded as
   `patches/rustudio/luau0-src.patch` (repo root). Every rustudio change is
   additionally marked `rustudio` in the source. What it carries (ported from
   the old Luau 745 vendoring, see git history):

   - `lua_hostcall` (lapi.cpp/laux.cpp declared via lua.h): the host-callback
     entry the engine's direct `Instance` bridge calls Rust through.
   - `luau_load` error reporting (lvmload.cpp): resolveImportSafe resolves a
     script's global chains through the environment the chunk is loaded with,
     as Roblox's do (r-engine patch 07 already does this for the loader; the
     rustudio hunk is the error-reporting side).
   - `lua_setcfunctionname` (lapi.cpp) and the getfenv engine-function guard
     (lbaselib.cpp): engine/host functions are rejected by `setfenv` and
     `getfenv` does not leak the real script environment for engine protos
     (`luaG_isengineproto`/`luaG_isengine` in ldebug.cpp; `=rustudio.` script
     names are treated as engine code). On the main
     thread `setfenv(0, t)` also replaces `gt` (r-engine patch 30 otherwise
     splits script globals into `sgt` only): our host reads the thread
     globals as the VM globals (mlua's `globals()`, a chunk's default
     environment), its pre-751 behaviour; script threads keep the split.
   - Script-profiler hooks: `lua_rs_setcallhook` / `lua_rs_callname`
     (ldebug.cpp, lua.h) and `rustudio_callhook` single-step sites in
     lvmexecute.cpp around the interpreter's C-call entries.
   - CodeGen: `luau_codegen_compile_native` (luacodegen.h, lcodegen.cpp) —
     compiles only --!native / @native functions, as Roblox does; Android
     `__clear_cache` note in CodeAllocator.cpp.
   - Build (`src/lib.rs`): `LUAI_MAXCCALLS=300` define; debug-assertions
     detection via `CARGO_CFG_DEBUG_ASSERTIONS`; Android
     `LUAU_ENABLE_REGISTER_FRAME` on the codegen build.

## Reconstruction recipe (r-engine layer)

Verified byte-identical to r-engine's committed `vendor/` trees at the pinned
rev (except `.cargo_vcs_info.json`, crates.io publish metadata, omitted):

1. Base: the `luau0-src` crate at `mlua-rs/luau-src-rs@70d93d0…` (its
   `Cargo.toml` reads `0.22.0+luau740` there) — build logic, manifest,
   `luau/Custom/`. Its published form is cargo's publish normalization of
   that manifest (generated header, explicit `auto* = false`, `[workspace]`
   and `testcrate/` dropped); `Cargo.toml.orig` is the git manifest verbatim.
2. Replace every `luau/<dir>/` except `Custom/` with the same-named directory
   from `luau-lang/luau@0.751`; copy that release's `LICENSE.txt` and
   `lua_LICENSE.txt` into `luau/`.
3. Rewrite `version = "…"` to `0.22.0+luau751` in both manifests
   (`patches/r-engine/luau/upstream.json` is upstream's pin record).
4. Apply `patches/r-engine/luau/NN-*.patch` in filename order (`patch -p1`).
5. Apply `patches/rustudio/luau0-src.patch`.

## Bumping

Re-run the same reconstruction at the new r-engine rev: new patch files from
that rev, new pins from its `patches/luau/upstream.json` + `tools/vendor.mjs`,
pristine bases at the matching upstream tags/commits. Then move the
`r-engine`/`r-interface` git revs in `crates/rustudio-rstack-host/Cargo.toml`
to match, re-verify byte-identity of the r-engine layer against the new rev's
`vendor/` trees, and re-port `patches/rustudio/luau0-src.patch` (regenerate it
as the diff over the r-engine-only tree).
