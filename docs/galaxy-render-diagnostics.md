# Galaxy terrain renderer diagnostics

Enable **Advanced → Renderer Diagnostics**; it is off by default. While the game is focused and
playing, it writes one local JSON line per roughly ten seconds to the player's
`logs/render-diagnostics.jsonl`, beside `logs/latest.log` (on Android in the shared Starling or
StarlingPreview game folder, if storage access was granted). No automatic upload occurs. Disable
it to stop collecting; the file remains until the player removes it. The file is capped at 512 KiB:
when full, the next record replaces the older records.

For a comparison: use the same world, location, settings, camera and weather; let chunks load, then
play at least 30 seconds on **Standard**, and at least 30 seconds on **Galaxy A16**. Save the file
before switching devices or clearing app storage. Frame-rate limits, VSync, dynamic resolution and
warm-up can change results. Repeat longer comparisons after the device warms up; this log does not
measure device temperature, power or battery drain. Share only `render-diagnostics.jsonl`, not the
full game log, if you want to avoid sharing unrelated player, world, server or chat information.
The diagnostic file contains GPU/driver identifiers, graphics settings, timestamps and measurements.

Each row is independent; `selected` is the requested type, not proof that it ran.
`galaxy_active_frames`, `standard_settled_frames` and `no_solid_draw_frames` indicate what happened.
Fallback reasons count frames with each condition; reasons may overlap and need not sum to the
number of frames. `device_unsupported` and `pipeline_unavailable` distinguish incompatible devices
from failed optional pipeline creation. A window resets if the selected type changes, focus is lost,
the game is paused, or a very long frame interval occurs; partial windows are discarded.

`fps` is based on intervals between game frames, including FPS pacing; `frame_ms_p95/p99` describe
slow-frame intervals. CPU frame, encode and display/GPU wait averages are separate and must not be
interpreted as GPU execution time. GPU timestamps are sampled asynchronously and may correspond to
older frames; `gpu_frame_ms_avg` is null if no valid samples arrived. They measure the whole GPU
frame, not the Galaxy terrain shader alone. Android thermal readings are not collected. Collection
itself adds small overhead; file I/O occurs only when a summary is written.
