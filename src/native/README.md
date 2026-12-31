# Native desktop gallery

[Open the Step 04 gallery instructions](gallery/README.md) for pinned versus GPUI comparisons.

The gallery starts with a reference inventory. The Tauri app remains the
visual reference and the shipped application. No native screen is approved
by these checks.

See the [desktop map](../../docs/agents/desktop-native-parity.md) for
routes, consuming screens, platform owners, state combinations and open
runtime checks.

## Verify the reference

From a clean checkout of the desktop repository, run

```sh
git submodule update --init
(cd src/agentrq/frontend && npm ci)
cargo test --locked --manifest-path src/native/Cargo.toml
src/agentrq/frontend/node_modules/.bin/vitest run --config src/native/routes.config.mjs
node --test src/native/*.test.mjs
node src/native/template-index.mjs > template-elements.jsonl
node src/native/template-index.mjs --variants > variants.jsonl
```

The last two commands are optional. The first emits one record per template element,
including attributes and one-based source coordinates. Filter by `owner`
to find controls and branches for a gallery fixture. Source paths start
under `src/`. The compiler comes from the pinned Vue installation. The second emits
one record per boolean prop combination, with the input declarations for
other cases. The combinations are candidates, including some a parent
may never request.

## Verify the Linux captures

Extract `desktop-step01-linux.zip` from task `0oTsMa6j211` and run
`REFERENCE_CAPTURES=/path/to/extracted/files node --test src/native/map.test.mjs`.
This also checks the PNGs against `isolated.tsv` and `billing.tsv`.
Join each owner in `boolean.tsv` to `components.tsv`. A test path names a
Vue mount or update in that suite. A `flags.json` reference names an isolated
WebKit replay by ID and zero-based index. Keep replays separate from route
observations when comparing a new build.

## Updating the reference

- Run the route test on every pin. It loads the shared desktop table and
  Pro providers, resolves view imports to source IDs and tests each
  server flag combination. Investigate every diff. For an intentional
  update, run the Vitest command above with `RECORD_ROUTES=1`, inspect
  `routes.tsv`, then run again without that variable. Refresh `linux.tsv`
  from the running reference, including the new routes.
- Keep `fixtures.tsv` in sync with the checklist. Use compiler coordinates
  for dynamic sites and verify providers against the new renderer.
  Update `platform.tsv` with the Tauri checklist.

- Keep the three tab-separated columns of `components.tsv` in order. They
  are the permanent checklist ID, fixture name and source path. Preserve
  existing IDs across renames. The gallery also includes CodeText.js.
- Check `exclusions.tsv` against the desktop routes and add-on imports.
  Document an explicit reason for each excluded file.
- The Rust tests compare the registered paths with tracked Vue files and
  JavaScript files in component directories in both pinned repositories.
  When changing pins, review the full upstream diff, including render
  functions outside component directories, dynamic providers, styles,
  assets and platform behavior. Reconcile against the running reference.
  Refresh the pins in the inventory test and counts in the template test
  only after reviewing the changed fixtures.
- Compare matching states at the same scale, theme, size and platform.
  Require paired screenshots, a diff and interaction evidence before
  approving each entry in the [component checklist](https://app.agentrq.com/pano/0oTpIFAwab4).
  Check the [migration plan](https://app.agentrq.com/pano/0oTnYsCmw0I)
  for sequencing and end-to-end acceptance criteria.

## Replay the Step 02 renderer fixtures

Use Node 26 and a full checkout containing the commits in
[capture/sources.json](capture/sources.json). The first pair comes from the
desktop gitlinks. The separate preview combines two upstream main tips.
Preparation archives those revisions into a new directory, then runs the
desktop add-on linker on the copies. From the repository root in Bash:

```sh
out=$(mktemp -d)
node src/native/capture/prepare.mjs "$out"
for pair in pins preview; do
  (cd "$out/$pair/src/agentrq/frontend" && npm ci && npx vite build --config vite.capture.mjs)
done
(cd "$out" && npm install --no-save playwright@1.66.1 && npx playwright install webkit)
node src/native/capture/motion.mjs "$out"
node src/native/capture/run.mjs "$out"
VISUAL_EVIDENCE="$out/evidence" node --test src/native/capture.test.mjs
```

On Windows install Chromium in the command above. The driver selects it
there and WebKit on Linux and macOS. Set WORKERS to tune concurrency or
SMOKE=1024 for one light 1× pass. A smoke run cannot pass the full check.
See the [reference map](../../docs/agents/desktop-native-parity.md) for scope.

## Step 03 performance diagnostics

See [the replay protocol](benchmark/README.md) for the runner, controls,
timing boundaries and remaining physical-device checks. The workflow runs
a pinned smoke test on each OS for a rust-desktop push with `[benchmark]`
in the head commit message. The measurements cannot approve a screen.
