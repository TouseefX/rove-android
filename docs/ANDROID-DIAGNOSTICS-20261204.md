# Android capture, 2026-12-04

The latest supplied capture mixes earlier runs and duplicate logcat. In the
13:22–13:23 run the steady pacing windows were about 16–21 frames/s. World
population differs from the previous capture, so this is not a controlled
comparison. Sampled client-update CPU is around 22–32 ms/frame; nested scope
figures must not be added. One representative window reports client Lua
25.8 ms (guest code included), physics step 10.1 ms, studio constraints 8.2 ms,
and GPU scene timestamps 13.4 ms. Other windows vary. Pose invalidation skipped
about 1,349 dependencies/frame in that window, but this does not establish a
same-scene device speedup.

AAudio opened, started, and later logged 4,401,856 frames delivered. The first
local footstep had zero spatial gain; a later local jump had 0.384 spatial gain,
0.65 sound volume, and unmuted master and studio multipliers of 1. Playback
starts and frames delivered do **not** prove the samples were audible or even
nonzero. This capture does not establish the cause of silence.

The diagnostic build meters the final software mix (after the player gain and
sound/bus processing, before the OS device). The audio callback only publishes
atomic counters periodically; logging happens on the game thread every ten
seconds. A zero peak while a sound should be playing points upstream of the
device, while nonzero peak and correct frame counts point toward device output,
routing, volume or a difference between the triggered sounds and what is heard.
It cannot establish audibility. Please exercise a known sound and include
`audio: device mix` lines and Android audio logs in the next capture. The
meter introduces a persistent intermediary mixer; regression coverage checks
that it stays connected through silence and passes nonzero sound.

Upstream Rove at `41e519a770f49da3291599831e83d2dfc4599ec1` has many changes
beyond this selective mirror's base; much of it targets its separate runtime,
executor or desktop application. The upstream class-default-name fix is already
implemented differently in this tree (the normalizer preserves absent names and
the document/network constructor supplies defaults). Its large-game journal
and shared-string changes alter resource/security bounds and are not included
without further review. No complete upstream sync or game VM port is claimed.

## 13:55–13:57 capture

The output device was unmuted and thirteen ten-second final-mix reports had
nonzero peaks (about 0.069–0.487). That proves samples passed the software
meter, not that any particular server Sound played or was audible. The sampled
Sound change messages showed `Playing=false`, including repeated changes for
asset 131323304. The old logging did not record all sound protocol events, so
these messages cannot establish which playback commands the server sent.

In later windows the reported frame time rose from about 51 ms to 69 ms
(roughly 20 to 14.5 FPS). At 69 ms, client Lua was 33 ms (including guest
code), physics 13 ms, and studio constraints 11.6 ms inside physics. These
scopes overlap; differing scene population makes before/after speed claims
invalid.

The public API reference lists hidden `PlayingUpdatedFromServer(bool)`,
`TimePositionUpdatedFromServer(double, double)` and `playbackActionSync(int)`
events for Sound, distinct from the non-replicated `Playing` property:
https://robloxapi.github.io/ref/class/Sound.html. The prior event replay path
dropped all three. The new path handles the boolean event in wire order and
adds bounded protocol diagnostics, without guessing the meaning of action
codes or time synchronization. This is a targeted compatibility fix, not proof
that this capture used that event or that every server playback mode works.
The regression uses the published event signature and synthetic actions, not a
recorded packet. A controlled device run should trigger an isolated known
server sound and a known local sound and collect the `sound protocol event`
lines; the other synchronization events and physical audibility still need
verification.
