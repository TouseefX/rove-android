# Upstream integration review

This is a selective review, not a claim of full parity. Baselines: rustudio
`841de624547f9473691f396bdd438234f7da7de8` and GoyDevv/Rustudio-Android
`f148ab5` (inspected 2026-11). The live-network implementation in this
branch differs substantially, so replacing entire upstream files is unsafe.
See `UPSTREAM-NOTICES.md` for attribution and licensing.

## Integrated or already present

- Animator combined events: upstream `8791ffc96721` adapted to the ordered
  Rove live bridge, with bounded deferred event queues and track cleanup.
  Inbound playback and the interaction with slot replication need live-device
  validation. Owner-side update extraction exists but is **not connected to
  an outbound Rove event writer**; it does not replicate locally played tracks.
- GUI constraint panic fixes (`6c17a819`, `bede743c`), renamed Workspace
  service access (`9bd8b85b`). The native LocalPlayer lookup from GUI-step
  optimization `4f83b1f4` was reverted after a test found that it skipped lazy
  service creation; the pruning change was not copied because this branch
  maintains additional prompt bookkeeping.
- Published client flag support exists in `rustudio-core/src/client_flags.rs`;
  it is not an entirely missing API. The branch also has animation slots,
  ColorSequence and joint/ownership support, with different implementations.

## Candidates requiring further work

- `028b13aa`: refresh character attachments when joints arrive after parts.
  The branch already claims late parts but its `refresh_attached` path differs;
  adapt and test against its live ownership/streaming and respawn logic.
- `e9645d97`: network physics ownership; substantial existing ownership and
  contact code diverges. Compare scenarios and tests, not wholesale replacement.
- `3eaf363f`: parse animation clips on asset workers; useful performance
  candidate but needs lifecycle, cancellation and asset-cache integration.
  `4d3f2486` avoids animator journal allocations but depends on newer journal
  APIs, which require a separate core change and benchmarking.
- `3340df3a` and `b54faeaa` modify upstream's own network stack. This branch
  uses Rove for live joins; evaluate capabilities and wire format individually,
  rather than porting the unrelated parser/writer over the active stack.
- Luau vendor comparison found identical `vendor/mlua` trees and two differing
  files under `vendor/luau0-src` (CodeAllocator.cpp and its Rust build wrapper).
  This is a file-level check, not an API/VM feature audit; preserve Android's
  existing allocator/build behavior until those changes are understood.
- The GoyDevv fork's GUI, dialog, anchor, StarterGui, joint and Android-specific
  changes need a deeper behavior-by-behavior comparison. Similar names or
  existing API stubs do not establish parity.

## Verification and distribution caveats

CI tests are necessary but are not evidence of server acceptance or actual
performance on a phone. The rootless respawn immediately following an incoming
packet rejection, touch forwarding, character/joint streaming, animation
interoperability and presentation jitter still need device and server checks.
The editor remains linked even though Android disables plugins; the requested
client-only size reduction is not complete.

CI archives the repository revision alongside APK artifacts. Release
engineering must also review corresponding-source and notice obligations for
all externally downloaded components bundled in an APK (including the Mesa
and adrenotools binaries), as well as artifact retention and permanent release
hosting; the repository archive alone does not establish full compliance for
those binaries.

## Follow-up: desktop and mobile heads

Compared rustudio `91e58709d9696283066abcc9b70c8c14bbd56246` and
rustudio-mobile `c4fbb4e1642f8053b1c41e1e904e7532f4e81bae`. The desktop
head is six commits after the reviewed desktop baseline; the terrain water
rebuild fix `83b35c27` and its test are adapted here. The other recent desktop
changes include broad visual/editor changes and were not imported wholesale.
The mobile head includes separate IME, editor and GPU changes; this branch has
its own implementations and GPU crash mitigations, so their behavioral parity
and any safe incremental ports still need individual review.

The Animator's downloaded model **decode** now uses the existing bounded asset
texture decode worker pool for nondeterministic Play; document transfer, clip
extraction and VM state remain on the gameplay thread. This is a narrower adaptation of the
worker approach in upstream `3eaf363f`, not that commit's full native track
parser. Registered clips and the yielding `AnimationClipProvider` path are
unchanged, deterministic runs decode synchronously, and pending jobs are scoped
to the VM. It targets a source of loading hitches; no device improvement has
been measured yet. The existing Android frame performance hint/display priority
and two-worker physics default remain in place; Android chooses core placement.
Hard-coded 4+4 affinity and increasing worker counts without phone measurements
could worsen contention and thermal behavior.

Both reviewed upstreams still ship Luau 745. A separate comparison against
mlua-rs/luau `3d91c9d` (Luau 748) found thirteen locally modified source files,
including the Android AArch64 instruction-cache workaround and VM security,
import resolution and profiler hooks. A trial patch onto 748 did not apply
cleanly to `ldebug.cpp` or `lvmload.cpp`. The VM is therefore **not upgraded**:
a safe port must reconcile and test these changes, bytecode compatibility,
Android linkage, script environments, yields and native code on device before
replacing the working VM. `vendor/luau0-src/update.sh` alone replaces the
component trees and does not preserve these patches; do not use it as a blind
upgrade.
