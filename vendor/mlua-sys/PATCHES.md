# Provenance of `vendor/mlua-sys` (version 0.13.0)

mlua-sys 0.13.0 (from `mlua-rs/mlua@v0.12.2`), published form (cargo's publish
normalization; `Cargo.toml.orig` is the git manifest verbatim), with two
layers of patches applied, in order:

1. **r-engine's patches** — `patches/r-engine/mlua-sys.patch` (repo root),
   from `Anime-Vanguards/r-engine@daa1228`: this crate is the one r-engine's
   `[patch.crates-io]` names, and its build script probes the luau0-src tree
   next to it and writes the stack limits (`luau_stack_limits.rs`) the Rust
   bindings read, so the Rust pseudo-indices always match the C ones.
2. **rustudio's patches** — `patches/rustudio/mlua-sys.patch` (repo root),
   over the r-engine-only tree; every rustudio change is marked `rustudio` in
   the source:

   - `build/main_inner.rs`: `cargo:rerun-if-changed=../luau0-src/luau/VM` —
     the vendored Luau carries engine patches; rebuild it when they change.
   - `build/find_vendored.rs`: `.source_dir(…)` override to the sibling
     `../luau0-src` tree, found at build-script run time (the luau0-src
     crate's compile-time path goes stale when a target dir is copied between
     checkouts: a build slot can compile another tree's older Luau); and
     `.set_max_cstack_size(1000000)` — our host pushes far past Luau's
     default 8,000 C slots (cmeta fast paths nest C calls per metamethod
     level). The stack limits written to `$OUT_DIR` take the built values, so
     the Rust binds stay true either way.
   - `src/luau/lua.rs`: `lua_rs_callname` / `lua_rs_setcallhook` bindings
     (script-profiler hooks in the vendored ldebug.cpp).
   - `src/luau/luacodegen.rs`: `luau_codegen_compile_native` binding
     (--!native / @native modules only).
   - `src/luau/compat.rs` (`luaL_loadbufferenv`): mode-mismatch errors carry
     the chunk name (`<chunk>: attempt to load a … chunk …`), and explicit
     binary mode hands non-printable bytes straight to `luau_load` so a bad
     version byte gets Luau's own `<chunk>: bytecode version mismatch …`
     error instead of the nameless text-chunk heuristic.

Bytecode range: `LBC_VERSION_MAX` / `LBC_TYPE_VERSION_MIN` /
`LBC_TYPE_VERSION_MAX` in `src/luau/compat.rs` are kept in sync with the
vendored tree's `luau/Common/include/Luau/Bytecode.h` (14 / 1 / 3 at Luau
0.751).

## Bumping

Re-run the reconstruction at the new r-engine rev (pristine mlua-sys 0.13.0 +
mlua's `LICENSE` beside it, no `Cargo.lock`, then r-engine's patch file, then
the compat.rs sync), then re-apply the rustudio delta above and regenerate
`patches/rustudio/mlua-sys.patch` as the diff over the r-engine-only tree.
