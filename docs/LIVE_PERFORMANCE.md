# Live Android performance measurements

These diagnostics are for locating latency, not estimating network ping or GPU
performance. Do not include logs containing account/session information in a
public issue or repository.

## MM2 baseline

A user-provided Android MM2 log, collected before the sampling added here,
reported roughly 10–21 FPS over 10-second windows. A late representative window
reported 13.2 FPS, a worst frame gap of 112 ms, and nested wall times of 74.7
ms/frame for `frame`, 53.8 for `play_tick`, and 33.0 for `p6_client_lua`.
The scopes overlap and can include waits; they must not be summed or called CPU
time. Another window reported an initial worst frame gap of 1,094 ms. Packet
`decode+commit` wall durations occasionally exceeded a second. The earlier
`p6b_rt_step=0` reading was missing the normal RunService path and does not mean
that runtime step took zero time. Driver activation was not established from
that log.

## Repeatable comparison

Use the same release build configuration, device, graphics settings, game,
server population, position and camera, and comparable thermal/charging state.
After the world settles, capture at least two minutes of play, including a
repeatable movement path. Compare the 10-second `Live: frame pacing` lines,
including worst gaps and gaps over 50 ms, not just average FPS. Record any join,
asset download, server or scene differences. Compare at least one baseline and
one candidate build; repeat when variability is large. A desktop CI fixture is
useful for correctness and reproducibility but does not establish Android FPS.

New 10-second aggregate diagnostics:

* `Live: section wall ms/frame` lists nested scopes. It includes scheduling and
  waits, can include work handed back by the gameplay worker, and is not GPU
  time. `p6b_rt_step` includes the normal client RunService path.
* `Live: sampled client update` compares wall time to CPU time on the thread
  executing the client update, sampled once per 16 display-frame numbers. It
  does not account for CPU used by other threads or GPU work. Samples may not
  represent all frames; a benchmark draining counters can reset the series.
* `session: sampled decode+commit` compares wall and CPU time for one in 16
  ingests on the session thread. It is a sample, not the total worker CPU.
* `session: reliable reader-to-feed` measures from completion of a reliable
  stream read to processing, including a blocked queue send. It excludes time
  before the read and all datagrams, and is not network latency. The maximum
  queued count is observed after a dequeue, not a time-weighted queue depth.
* `worker-to-editor queue` starts when a batch is published after processing;
  it is neither wire latency nor the reliable reader queue.

GPU timing requires supported timestamp-query features and explicit enablement;
see `docs/ANDROID.md`. Mesa being bundled is not evidence the selected device
actually used it. These measures must precede targeted changes and be repeated
afterward; do not infer an FPS gain from build flags or a synthetic benchmark.
