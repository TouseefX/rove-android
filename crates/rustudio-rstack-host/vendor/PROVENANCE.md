# Provenance of `vendor/luau0-src` and `vendor/mlua-sys`

Both trees are **reconstructed from pristine sources by applying r-engine's
patch files** (vendored beside this crate in `../patches/`, from
`Anime-Vanguards/r-engine@daa122833e8e78bb1208d7f14f59bd99fbbd61b5` — the rev
`r-interface@b3142c09` pins, and the rev this crate's git deps name). They are
not copies of r-engine's `vendor/` trees; they are what upstream's
`tools/vendor.mjs` produces from the pins below, and were verified
byte-identical to r-engine's committed `vendor/` trees at that rev (the only
difference: `.cargo_vcs_info.json`, crates.io publish metadata, omitted).

## `vendor/luau0-src` (version 0.22.0+luau751)

1. Base: the `luau0-src` crate at `mlua-rs/luau-src-rs@70d93d08358fbd666d2cc6e77c0d831da769089e`
   (its `Cargo.toml` reads `0.22.0+luau740` there) — build logic, manifest,
   `luau/Custom/`. Its published form is cargo's publish normalization of
   that manifest (generated header, explicit `auto* = false`, `[workspace]`
   and `testcrate/` dropped); `Cargo.toml.orig` is the git manifest verbatim.
2. Replace every `luau/<dir>/` except `Custom/` with the same-named directory
   from `luau-lang/luau@0.751`; copy that release's `LICENSE.txt` and
   `lua_LICENSE.txt` into `luau/`.
3. Rewrite `version = "…"` to `0.22.0+luau751` in both manifests
   (`patches/luau/upstream.json` is upstream's pin record).
4. Apply `patches/luau/NN-*.patch` in filename order (`patch -p1`).

## `vendor/mlua-sys` (version 0.13.0)

1. Base: `mlua-sys/` from `mlua-rs/mlua@v0.12.2` (reads `0.13.0` there),
   manifest published-form as above (`Cargo.toml.orig` verbatim).
2. Add mlua's `LICENSE` beside it (the crate ships none); remove any
   `Cargo.lock`.
3. Apply `patches/mlua-sys.patch`.
4. Bytecode range: set `LBC_VERSION_MAX`, `LBC_TYPE_VERSION_MIN`,
   `LBC_TYPE_VERSION_MAX` in `src/luau/compat.rs` to the values in the
   vendored tree's `luau/Common/include/Luau/Bytecode.h`
   (14 / 1 / 3 at Luau 0.751).

## Bumping

Re-run the same reconstruction at the new r-engine rev: new `patches/` files
from that rev, new pins from its `patches/luau/upstream.json` +
`tools/vendor.mjs`, pristine bases at the matching upstream tags/commits.
Then move the `r-engine`/`r-interface` git revs in `../Cargo.toml` to match,
and re-verify byte-identity against the new rev's `vendor/` trees.
