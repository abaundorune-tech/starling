# Android terrain renderer diagnostics

Enable **Advanced → Renderer Diagnostics** to collect local measurements. While the game is focused and
playing, it writes one local JSON line per roughly ten seconds to the player's
`logs/render-diagnostics.jsonl`, beside `logs/latest.log` (on Android in the active profile under Starling, StarlingPreview or
StarlingDev, if storage access was granted). No automatic upload occurs. Disable
it to stop collecting; the file remains until the player removes it. The file is capped at 512 KiB:
when full, the next record replaces the older records.

For a comparison, use the same world, location, settings, camera and weather.
Let chunks load, then play for at least 30 seconds per mode. Compare full
**OpenGL ES** and **OpenGL ES Lite** separately, restarting after each switch.
On supported Mali Vulkan devices you can also compare **Standard** and **Galaxy A16 (Mali Vulkan)**. Save the file
before switching devices or clearing app storage. Frame-rate limits, VSync, dynamic resolution and
warm-up can change results. Repeat longer comparisons after the device warms up; this log does not
measure device temperature, power or battery drain. Share only `render-diagnostics.jsonl`, not the
full game log, if you want to avoid sharing unrelated player, world, server or chat information.
The diagnostic file contains GPU/driver identifiers, graphics settings, timestamps and measurements.

Each row is independent. Check `context.backend` and `context.gles_lite` for the
actual device and shader. A Lite run reports `Gl` and `true`. With automatic
fallback, `context.requested_api` can still be `auto`. An explicit choice of
Lite is stored as `graphicsApi:gles-lite` and reported as `sample.selected`
equal to `gles_lite`. The counters in `sample` include `gles_lite_active_frames`,
`galaxy_active_frames`, `standard_settled_frames` and `no_solid_draw_frames`.
The Lite counter excludes empty frames and draws handled by other terrain
pipelines. The counters can overlap.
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
