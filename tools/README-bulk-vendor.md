# Local Rust and crate sources

## Verified crates from uploaded ZIPs

The six original user-supplied ZIPs belong in `local-crate-archives/` (they
are local input files, not part of the repository). The importer identifies ZIPs
by content, including files ending in `.txt`, and verifies each of the 656
registry `.crate` files against its exact SHA-256 in `Cargo.lock`. It rejects
missing, duplicate, unexpected, modified or unsafe archives before replacing
the output, then extracts them into `.cache/rove-verified/vendor`.

```sh
python3 tools/import-crate-zips.py
# Or install the host toolchain and import the crates in one step:
python3 tools/bootstrap-local-rust.py
```

## One-command local checks and tests

From the repository root, use the helper to select the local toolchain and
verified source and enforce `--offline --locked`:

```sh
python3 tools/local-cargo.py check -p rustudio-core
python3 tools/local-cargo.py test -p rustudio-core -p rustudio-net -p rustudio-live --lib
# Try the Android feature set on a Linux host (also needs system build libraries):
python3 tools/local-cargo.py check -p rustudio --features live
```

The helper automatically runs bootstrap if the toolchain or vendor directory is
missing. If the crates need to be restored, it requires the ZIPs rather than
silently falling back to an incomplete source. Cargo arguments after the script
name are forwarded unchanged. `python3 tools/bootstrap-local-rust.py` explicitly
rechecks all archive hashes and regenerates the vendor directory; use it after
changing the lockfile or if the vendor tree is damaged. Cargo also resolves the
optional luaur Git dependency on default builds. Bootstrap first checks whether
locked Git sources are cached; if not, it fetches the pinned luaur revision
from GitHub. After a reset that loses Cargo's Git cache, run bootstrap again
before using the offline wrapper (or run `cargo fetch --locked` with the same
source replacement while online). `--vendor-only` and `--toolchain-only` do not
fetch Git sources.

For an offline resolution or build, after applying the PATH/LD_LIBRARY_PATH
exports printed by the bootstrap command, pass the source replacement on the
command line (this does not change the project configuration):

```sh
cargo metadata --offline --locked --format-version 1 \
  --config 'source.crates-io.replace-with="verified"' \
  --config 'source.verified.directory=".cache/rove-verified/vendor"'
cargo check --offline --locked -p rustudio-core \
  --config 'source.crates-io.replace-with="verified"' \
  --config 'source.verified.directory=".cache/rove-verified/vendor"'
```

The npm toolchain is Rust/Cargo 1.99.0 for Linux x86-64. The previous 1.92
nightly was too old for `LazyLock::get`; 1.99 supports that API without
unstable flags. Successful dependency resolution does not imply a successful
full build. On this checkout, `cargo check --offline --locked -p rustudio-core`
completed with Rust 1.99.0 and the verified directory source (one existing
unused-mut warning). Android additionally needs its target standard library and
Android SDK/NDK, which this host-only bootstrap does not install.

Keep the six ZIPs for session resets: `.cache` is ephemeral. These archives
are 104 MiB in total and must not be accidentally committed or pushed. If the
original ZIPs are not present, bootstrap falls back to the incomplete and
less trustworthy GitHub snapshots described below.

## Experimental GitHub vendor snapshots (fallback)

## Recreate the local setup

From the repository root, run:

```sh
python3 tools/bootstrap-local-rust.py
```

It installs pinned **Linux x86-64 host-only** Rust/Cargo 1.99.0 from the
third-party `@toolchain-bin` npm packages (verifying pinned npm SHA-512 hashes), then verifies and imports the original
crate ZIPs if available. Without ZIPs, it restores a local experimental bundle
or fetches pinned GitHub vendor snapshots concurrently. It prints the
`PATH` and `LD_LIBRARY_PATH` exports to use with that toolchain. The npm
compiler and downloaded third-party sources are not independently audited.
The npm package hashes pin the repackaged binaries but do not independently
authenticate them as official Rust distributions. No npm install scripts run.
This does **not** install Android's SDK, NDK, or Rust Android target libraries.

Missing lockfile packages make the command exit 2; pass `--allow-incomplete`
to accept the partial setup. Use `--vendor-only` to skip toolchain installation,
`--toolchain-only` to install only the Rust toolchain,
or `--rebuild-vendor` to bypass the cached bundle and fetch the snapshots
when no original ZIPs are present. Original ZIPs always take precedence.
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
original crates.io packages. In the historic experimental snapshot, 337 registry packages were missing and
offline `cargo check` stopped at missing `pollster`; the verified ZIP source
above supersedes that fallback.

Additional exact versions were imported from the historic revisions listed in
`SOURCES` in `bootstrap-local-rust.py`. The generated `provenance.json` records
the exact origin of each crate. A clean rebuild reproduced the same 319 crate
names and `.cargo-checksum.json` files as the initial 319-crate tree.
