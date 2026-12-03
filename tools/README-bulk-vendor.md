# Experimental bulk crate source

## Recreate the local setup

From the repository root, run:

```sh
python3 tools/bootstrap-local-rust.py
```

It installs a pinned **Linux x86-64 host-only** Rust/Cargo 1.92 nightly from
npm (verifying pinned SHA-512 hashes), restores the local bundle if available,
or fetches pinned GitHub vendor snapshots concurrently if not. It prints the
`PATH` and `LD_LIBRARY_PATH` exports to use with that toolchain. The npm
compiler and downloaded third-party sources are not independently audited.
This does **not** install Android's SDK, NDK, or Rust Android target libraries.

Missing lockfile packages make the command exit 2; pass `--allow-incomplete`
to accept the partial setup. Use `--vendor-only` to skip toolchain installation,
or `--rebuild-vendor` to bypass the cached bundle and fetch the snapshots.
Rebuilding may take several minutes and download hundreds of megabytes. No
tracked project file or Cargo source configuration is changed automatically.

`import-vendored-crates.py` imports Cargo directory-source crates from an
already-vendored checkout. It does **not** download code by itself. Use it only
with a source and revision you have chosen and reviewed.

The importer requires an exact package name, version, and package-checksum
metadata match with this repository's `Cargo.lock`. It verifies each file
against the candidate's `.cargo-checksum.json`, rejects symlinks and path
traversal, copies only listed files (not extra build-system files), refuses to
replace a different existing package, and records provenance for imports.

**These checks do not authenticate the original crates.io archive.** A vendor
can alter a file and regenerate its checksum, and package checksum metadata is
not proof that the archive matches Cargo.lock. Some upstream vendors apply
patches or strip files; inspect and independently verify candidates before
trusting them or using them in a release. Cargo's source replacement assumes
identical source code. In particular, do not merge these files into the
project's existing `vendor/` patches or enable this source by default.

Example, with a local sparse checkout already present:

```sh
python3 tools/import-vendored-crates.py \
  --source /path/to/checkout/third_party/rust_crates/vendor \
  --dest .cache/rove-bulk/vendor \
  --source-label 'github:owner/repository@commit' \
  --provenance .cache/rove-bulk/provenance.json
```

To test an **incomplete** source without modifying project config:

```sh
cargo check --offline --locked -p rustudio-core \
  --config 'source.crates-io.replace-with="bulk"' \
  --config 'source.bulk.directory=".cache/rove-bulk/vendor"'
```

Experimental generated directories and archives are ignored by Git. If an
existing local bundle `.rove-vendor-cache/bulk-vendor-319.tar.gz` is present,
restore it with:

```sh
mkdir -p .cache/rove-bulk
tar -xzf .rove-vendor-cache/bulk-vendor-319.tar.gz -C .cache/rove-bulk
```

The generated bundle is local to the workspace, not committed or distributed
with this repository. The bundle is incomplete and is not a verified build.

The first 303 crates in the bundle were assembled from the following source revisions:

- 85: `mozilla-firefox/firefox@650b3680e36f60000916857e80be330c2b6b4e81`
- 52: `chromium-full-mirror/chromiumos_third_party_rust_crates@86f723c329c0c27e55d75ee56567ef751620a687`
- 164: `chenhunghan/fuchsia-mirror@48da5f014ea07bb72aefd7476b2a2ff0ad040f26`
- 2: `CodeLinaro-mirror/la_platform_external_rust_android-crates-io@5a35dba892863c34b659e63bef90f6fabf342edb`

SHA-256 of the local compressed bundle is
`a74862079e2ad92b7efa56b1940ec92482ad9c848a0235ad6ae133df5631f4c5`.
This checksum checks the integrity of that bundle, **not** equivalence with
original crates.io packages. As of this snapshot, 337 registry packages remain
missing; offline `cargo check` stops at missing `pollster`.

Additional exact versions were imported from the historic revisions listed in
`SOURCES` in `bootstrap-local-rust.py`. The generated `provenance.json` records
the exact origin of each crate. A clean rebuild reproduced the same 319 crate
names and `.cargo-checksum.json` files as the initial 319-crate tree.
