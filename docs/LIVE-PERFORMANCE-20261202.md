# Live performance capture, 2026-12-02

Source: user-supplied Android log `rustudio-logs-20261202-044657.txt`,
latest session only (`--since '12-02 04:44:00'`). The file contains duplicated
logcat/export lines and an earlier session; the summary tool deduplicates
reported windows. Numbers are medians of 17 window means, **not** frame
percentiles. Nested sections overlap and must not be summed.

| Reported scope | Median ms/frame |
| --- | ---: |
| frame | 80.0 |
| play_tick | 54.8 |
| p6_client_lua | 36.1 |
| pc_tcs_enabled / pc_ensure_ui | 16.6 / 16.6 |
| physics_solve | 12.4 |
| viewport | 15.1 |
| scene_sync / ss_part_draw | 7.3 / 7.1 |

The median of frame-window means corresponds to approximately 12.5 FPS, not a
per-frame FPS percentile. The report's CPU scopes are wall times and can
include waits; it does not prove which expression in `pc_tcs_enabled` is slow.
GPU scene timestamp window means range from 6.5 to 42.3 ms; these are consumed
asynchronous results, not every frame, and exclude UI and presentation. Turnip
Mesa 26.3.1 was active and weak-GPU mode was on. Latest ISR diagnostics report
2718 received / decoded, zero rejected, and eight unresolved records; this
is not proof that all replication behavior is correct. At the end the log
reports 202,889 instances total and 2,259 Workspace BaseParts, including
replicated and locally instantiated content.

The chat service cache now watches relevant tree journal marks and avoids an
unconditional first-service root search on a cache hit; it still validates the
cached instance and falls back to a full search on affected structure or a
lost journal. `pc_service_validate` and its nested `pc_service_rescan` report
that specific work inside `pc_tcs_enabled`. A synthetic large-root test compares
full scans and validated hits, but neither that nor this pre-change log proves a
phone FPS improvement. Match scene, camera, build, driver, warm-up, and duration
when taking an after capture. Do not equate this result with performance of the
official client without measuring it under the same conditions.

## Other large costs to investigate together

The same capture also points to several concurrent candidates, not just chat:

* `p6b_lua` is 35.4 ms/frame and contains `p6b_rt_step` (21.3 ms/frame).
  The roughly 14 ms difference between these *median window means* is not an
  exact self-time measurement; it may include client input, layout, event
  callbacks, and dispatch. New `p6b_*` sections distinguish these on the next
  capture, including the already-existing mirror and layout sections.
* `physics_solve` is 12.4 ms/frame, including preparation and potentially a
  wait for worker work. Newly exposed `ph_*` and `sv_*` subsections distinguish
  joint preparation, world stepping, collision, gathering, islands, solving,
  and integration. `physics_frame_ticks` reports world ticks per display frame,
  excluding environment catch-up; zero-valued or absent solver-specific scopes
  do not establish that work took no time (the active solver/path matters).
* `viewport` is 15.1 ms/frame and `vp_sync_draws` is 7.1 ms/frame, while
  `scene_sync` is separately 7.3 ms/frame. These are nested or may overlap with
  other scopes, not independent costs to add. Scene timestamps are asynchronous
  GPU scene-only measurements, not frame GPU or present time.
* Input styles have a 2.8 ms median and 8.2 ms maximum window mean; they are
  worth examining after the larger client and solver costs. Frame-window maxima
  are not individual hitch maxima.

Worker timings can be delivered in a later window, and count totals are divided
by display frames, not solver batches. Use the same build and scene for all
comparisons. The present log predates the new subdivisions, so it cannot identify
which callback, solver stage, or dependency invalidation dominates yet. The
probes do not change the fixed simulation rate or game behavior.

## Scene metadata invalidation

A subsequent scoped scene change ignores velocity and network-owner metadata
when propagating BasePart dependency invalidations. Pose and visual changes,
non-part dependencies and structural changes still invalidate as before;
`ReplicationPV` is deliberately not skipped because it can carry a pose. The
new `ss_dep_physics_skipped` field counts avoided owner-edge visits per frame,
not distinct part rebuilds or time saved: multiple marks can target the same
owner, and other marks can still require its rebuild. Compare this counter with
`ss_full_parts`, `ss_part_draw`, and frame timing on a matched device capture;
no after capture or measured FPS gain is available yet.
