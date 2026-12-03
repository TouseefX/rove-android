# Experimental bulk crate source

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
existing local bundle `.rove-vendor-cache/bulk-vendor-303.tar.gz` is present,
restore it with:

```sh
mkdir -p .cache/rove-bulk
tar -xzf .rove-vendor-cache/bulk-vendor-303.tar.gz -C .cache/rove-bulk
```

The generated bundle is local to the workspace, not committed or distributed
with this repository. The bundle is incomplete and is not a verified build.

The local 303-crate bundle was assembled from the following source revisions:

- 85: `mozilla-firefox/firefox@650b3680e36f60000916857e80be330c2b6b4e81`
- 52: `chromium-full-mirror/chromiumos_third_party_rust_crates@86f723c329c0c27e55d75ee56567ef751620a687`
- 164: `chenhunghan/fuchsia-mirror@48da5f014ea07bb72aefd7476b2a2ff0ad040f26`
- 2: `CodeLinaro-mirror/la_platform_external_rust_android-crates-io@5a35dba892863c34b659e63bef90f6fabf342edb`

SHA-256 of the local compressed bundle is
`e60423d12644285f10da28eae028f1c6fec382f15f9a9c38f8ef6f7aca139681`.
This checksum checks the integrity of that bundle, **not** equivalence with
original crates.io packages. As of this snapshot, 353 registry packages remain
missing; offline `cargo check` stops at missing `pollster`.
