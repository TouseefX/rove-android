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
