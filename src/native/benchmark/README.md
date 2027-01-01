# Step 03 · Renderer performance

Use a clean checkout with the pinned submodules initialized, Node 26 and
a fresh output directory. The three source pairs are captured in
`sources.json`. The build uses the Step 02 desktop renderer entry template,
production Vite settings and desktop add-on linking. Timing hooks exist only
in disposable archives. No customer data, credentials or remote server are
needed during replay.

```sh
set -e
git fetch origin main
git -C src/agentrq fetch origin main
git -C src/agentrq-pro fetch origin main
out=$(mktemp -d)
bench=src/native/benchmark
node "$bench/prepare.mjs" "$out"
(cd "$out" && npm install --no-save playwright@1.66.1 && npx playwright install chromium webkit)
for track in pins main preview; do
  (cd "$out/$track/src/agentrq/frontend" && npm ci && npx vite build --config vite.capture.mjs)
  node "$bench/run.mjs" "$out" "$track" routes
  for mode in smoke starts; do
    node "$bench/run.mjs" "$out" "$track" "$mode"
    node "$bench/report.mjs" "$out/results/$track-chromium-$mode"
  done
done
for mode in control passes; do
  node "$bench/run.mjs" "$out" pins "$mode"
  node "$bench/report.mjs" "$out/results/pins-chromium-$mode"
done
for mode in control smoke; do
  node "$bench/run.mjs" "$out" pins "$mode" webkit
  node "$bench/report.mjs" "$out/results/pins-webkit-$mode"
done
node --test src/native/benchmark.test.mjs
```

Use `--pins-only` on prepare for the current desktop alone. Set
`BENCH_CPU` when Node cannot identify the CPU. Archive each result directory
before repeating. Every compressed JSON contains source revisions, machine
metadata, marks, HTTP timings, storage spans and available browser events.
Keep the PNGs and reports beside those files. The ranker checks each matrix,
then writes nearest-rank distributions in `report.json` and `ranking.md`.
Routes produce assertions and captures only. A warning in the report
requires investigation.

| Mode | Workload |
|---|---|
| routes | Verify the actual root and remembered Tasks target, workspace and team views. The Step 03 desktop pins open the overview at root. Upstream uses homeLanding. |
| starts | 20 fresh contexts and 20 repeat navigations per view and panel state. Both use the same paginated 10,000-task dataset. Pins start directly at the list or board with the matching preference. The preview enters through root and retains the query. |
| passes | One discarded warmup and five 60 s replays per panel state. Open the grouped sidebar, expand 250 forks, select two tasks, revisit the first and return to Ongoing each time. Open a 5,000-message conversation including Markdown, code and inline PNGs. Send ten queued SSE snapshots followed by one second at 20 Hz every 15 s. Inject four keys/s for two seconds per burst, verify ordering and final text, and record drain time. |
| smoke | One cold and warm pair per view plus a 1.5 s burst for each panel state. |
| control | Same burst, task and routing with only two messages. Compare against smoke on the same hardware. |

## Reading the traces

- **Queue** is the local SSE send to the EventSource callback, including
  loopback delivery and main-thread backlog. Key queue uses the browser event
  timestamp to keydown. Other clicks start at capture. Timers in the driver
  keep producing work while the renderer stalls.
- **Dispatch** ends at the state assignment, route change or textarea input
  listener. **Vue flush** ends at the next Vue tick. A cached revisit records
  the refreshed task. An earlier cached copy can already be readable.
  Startup uses the last recorded list or board data update. The driver
  separately checks the target row and route. These are renderer timings.
- **Layout, style and paint** use the union of each category's trace intervals
  from receipt through the qualifying painted frame. These can overlap JS,
  other events and API requests. Never add percentiles. Frame times use
  Chromium's animation frame ID and compositor presentation event. Multiple
  updates can share one frame. An intermediate snapshot might never be
  visible. WebKit exports application marks only. Missing timings stay blank.
- **I/O** includes resource timing, server preparation, static file reads and
  IndexedDB transaction lifetimes. Transactions include callback delay.
  API is wall time overlapping the interval. No physical disk service time
  or production backend latency can be inferred.
- **Resources** sample the browser process list each second. Summed Linux
  RSS can double count shared pages and miss short peaks. GPU-process CPU
  is distinct from device utilization. Dropped-frame records include partial
  updates. The 1024 × 800, 1× light replay uses a fixed local page in an
  iframe in the panel slot. The native browser guest has a separate process model.

## Remaining acceptance evidence

Follow [the plan](https://app.agentrq.com/pano/0oTnYsCmw0I) on physical
Linux, macOS and Windows release builds. Match data, OS, power mode, GPU,
refresh, viewport, scale and theme. Capture native process launches, the real
guest, device GPU and disk counters, settled idle CPU, continuous scroll and
resize under load, and presented glyphs at 60 and 120 Hz. Pair screenshots
and raw traces with the hardware and build IDs. Keep the proposed thresholds
pending reviewer agreement. No headless result clears that gate.
