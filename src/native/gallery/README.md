# GPUI comparison gallery

[Step 04](https://app.agentrq.com/task/0oTsNwNt4Od) · [Registers](https://app.agentrq.com/pano/0oTpIFAwab4)

This development tool pairs a pinned Vue mount with a GPUI scene. The
offline index can also inspect checks with no native renderer yet. It
builds outside the application and never changes the submodules.

## Reproduce

Use Node 26, Python 3, current stable Rust and initialized desktop
submodules. Run from the repository root using Bash or Git Bash.
Linux packages are listed in the [gallery job](../../../.github/workflows/rust-desktop.yml).
Use a **fresh** output directory. These commands need Git access to the
two pinned commits and workspace access to download the Pano register.

```sh
out=$(mktemp -d)
npx -y @agentrq/agentrq-ws@latest pano read 0oTpIFAwab4 --out "$out/pano"
python3 -m zipfile -e "$out"/pano/*/desktop-ui-review-cb7b3de.zip "$out/registers"
cargo build --locked --manifest-path src/native/gallery/Cargo.toml
cargo test --locked --manifest-path src/native/gallery/Cargo.toml
node src/native/gallery/prepare.mjs "$out"
(cd "$out/pins/src/agentrq/frontend" && npm ci && npx vite build --config vite.capture.mjs)
(cd "$out" && npm install --no-save playwright@1.66.1 && npx playwright install chromium webkit)
python3 -m venv "$out/font-env"
source "$out/font-env/bin/activate"
python -m pip install fonttools==4.69.1 brotli==1.2.1
export PYTHON="$(python -c 'import sys; print(sys.executable)')"
node src/native/gallery/run.mjs "$out" src/native/gallery/target/debug/agentrq-gallery
python3 src/native/gallery/catalog.py "$out/registers" "$out/evidence"
node src/native/gallery/check.mjs "$out"
(cd src/native/gallery && REGISTERS="$out/registers" EVIDENCE="$out/evidence" python3 -B -m unittest test_catalog)
```

On Windows create the environment with `python`, activate it from
`Scripts/activate` and use the .exe suffix for the Rust binary. With an existing CI artifact, extract its
files under `$out/evidence` and run the catalog command with the same
register. Open `evidence/index.html` locally. Keep the generated catalog
private to reviewers because it includes Pro template attributes. The
viewer test also saves the three comparison views and a provider example.

## Review

Search by ID, fixture, part or path. Follow owners, generated checks,
candidate providers and screens in either direction. Check the exact
template site for nested slots. Selecting a provider previews its cases.
DY019, DY028, DY029 and DY030 also show the components returned by the
pinned registry. Five isolated browser contexts supply fixed add-on and role
responses via the capture server. The test checks the actual component
identities and tab IDs, including billing visibility after the Stripe guard.
These observations give no visual credit or server authorization proof.
V002 mounts outside the route table. The original desktop routes and
the checklist routes are separate. A prior observation records only what
the Step 01 fixture exercised. The six retired IDs are history only.

The index supplies a deterministic starting descriptor for each ID.
The 48 paired cases on each OS cover 16 IDs, with shared captures
credited only to the checks each mount exercises.

- C125 exercises F020 and F021 in both switch states.
- A014 dispatches A009 via DY018 with a horizontal or vertical divider.
- C046 exercises SL010 and SL011 with a supplied input and description.
  Form, chat, compact and read-only examples cover F001–F007. The GPUI
  field is a visual specimen. Editing, selection, error and focus states
  are still open. FontTools derives three private test faces from the
  pinned Inter Latin WOFF2 so GPUI can use its actual weights.

No screen is assembled. Add a real
mount, GPUI implementation and paired run before claiming another ID.
The runner archives both gitlinks at HEAD, loads the pinned stylesheet
and ToggleSwitch, and records the browser, scale, dimensions, state,
pointer, focus, clock and image digests. The static GPUI specimen has no
wall-clock reads or hover state. The images precede keyboard checks.
Tab traversal is recorded independently of Space and Enter activation.

The viewer uses one physical pixel per source pixel. Compare decoded
RGBA without tolerance. Pink means any channel differs. Never approve
on the strength of counts or an apparently clean overlay alone.

## Platform checks

The gallery tests inspect the GPUI accessibility tree on Space and Enter,
then check pointer activation in the same window at 1×, 1.5×, 2× and back
to 1×. A separate input adapter exercises preedit replacement, commit and
cancellation across a UTF-16 surrogate pair. These are simulated platform
events. Keep OS input method, assistive technology and hardware checks
separate from the toolkit results.

The Linux gallery job runs `guest.py` under Xvfb. It launches a GPUI
window and embeds a separate ephemeral WebKitGTK child with sandboxing
required and scripts disabled. It captures the document, opens a GTK
popup over it, clicks the first item and checks the restored pixels.
This verifies the X11 experiment only. The OS must allow WebKit to
create its sandbox. Never disable isolation for this check.

Run the same binary with `--window` for interactive checks, or `--smoke`
for one frame with adapter details. Test separately with X11 and Wayland.
Use Tab, Space, Enter and Shift+Tab under a screen reader. Check preedit,
commit and cancellation with an IME in a text input. Move a live window
between displays and compare physical geometry at each scale. Check a
sandboxed browser child under an overlapping menu for clipping, focus,
input and isolation. A software-adapter or simulated-scale run cannot
establish physical display behavior.

GPUI and gpui_platform 0.3.0 declare Apache-2.0 in their published
[package metadata](https://docs.rs/crate/gpui/0.3.0). Keep license and
notice review for all transitive dependencies before distribution.
This unpublished crate packages for development only. Hosted Windows
uses Chromium's SwiftShader Vulkan driver for offscreen WGPU because
the GPUI 0.3 platform headless factory returns no Windows renderer.
Windows initializes DirectWrite for text. macOS uses Metal with font-kit
and Linux uses WGPU. Check actual Windows presentation
separately. No installer or updater changes are involved.

## Foundation sheet v1

[Step 05](https://app.agentrq.com/task/0oTsNzLp8gR) compares isolated
specimens before they enter controls. The rows below are visual probes.
The GPUI sheet does not open a menu, export data or navigate. The Vue
reference uses ExportData, MarkdownBody and, where available, SidebarTaskRow
with a local link adapter and the menu slot from SidebarWorkspaces.

| Track | Core / Pro | Available evidence |
| --- | --- | --- |
| Rust desktop gitlinks at 119b7bd | 8b60e90 / 8260611 | Swatches, type, ForkIcon and chat soft breaks. Both paragraphs use the only available break mode. |
| Desktop main a9cd568 | 9a6fe04 / 3fa53f2 | Also F030 and F031 via ExportData, C065 file mode collapses single newlines. |
| Upstream preview | a446749 / 7ffbad7 | Also F032, C154 and C158. Pro TeamSidebar consumes the core rows. This mount tests core geometry only. Pro main itself points at core 015c1b3. |

Run from the repository root with the gallery prerequisites, full Git
history for all three repositories, and a fresh directory. The second
argument to prepare-theme is the parent of the two source repositories.
Git archive reads the exact revisions without checking them out.

```sh
out=$(mktemp -d)
node src/native/gallery/prepare-theme.mjs "$out" src
for track in pins desktop preview; do
  (cd "$out/$track/src/agentrq/frontend" && npm ci && npx vite build --config vite.capture.mjs)
done
(cd "$out" && npm install --no-save playwright@1.66.1 && npx playwright install webkit)
modules="$out/pins/src/agentrq/frontend/node_modules"
python src/native/gallery/fonts.py "$modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2" "$out/faces" "$modules/@fontsource/jetbrains-mono/files"
node src/native/gallery/run-theme.mjs "$out" src/native/gallery/target/debug/agentrq-gallery
```

Windows uses Chromium and the .exe suffix. Include both `[gallery]` and
`[theme]` in the rust-desktop merge subject to collect the three CI artifacts.
Each report in `theme-evidence` identifies the sources, engine, device
scale, state, sample time, hashes and exact pixel differences. The matching
JSON records computed styles, rectangles, line fragments and baseline
probes. Inspect the PNGs at device resolution. No threshold grants parity.

The comparison covers 320 and 800 CSS pixels at 1×, 1.5× and 2× in both
themes. Extra 1× probes bracket the 640 and 768 breakpoints. Touch
emulates a coarse pointer. Focus follows a keyboard event and explicit
focus. Hover the menu and link separately. Measure spin and pulse at
250 ms with and without reduced motion. The latter disables only spin.
The Linux outline sample is WebKitGTK-specific. Fallback fonts and system
outlines require inspection on each OS. These frames do not prove keyboard
traversal, continuous animation, physical touch or assistive technology.

## Shared controls

[Step 06](https://app.agentrq.com/task/0oTsNzxrO75) adds interactive GPUI
specimens. Run `cargo test --locked` here. For a live window use
`cargo run --locked -- --controls form` or replace `form` with `picker`,
`tool` or `wait`. The live window uses installed fonts. Headless captures
load the fixed faces above. These isolated actions have no server effects.

For matched frames, start with the three foundation archives, dependencies
and faces above. From the repository root, rebuild only the archived copies.

```sh
for track in pins desktop preview; do
  root="$out/$track/src/agentrq/frontend"
  cp src/native/gallery/controls-entry.mjs "$root/entry.mjs"
  (cd "$root" && npx vite build --config vite.capture.mjs)
done
node src/native/gallery/run-controls.mjs "$out" src/native/gallery/target/debug/agentrq-gallery
```

Use `[gallery] [controls]` in the rust-desktop merge subject for hosted
runs. The runner saves WebKit (Chromium on Windows), GPUI and zero-tolerance
diff PNGs in `controls-evidence`, plus the browser accessibility snapshots,
interaction records, gitlinks and hashes. Test-only action labels, widths,
loading content and local tasks are fixtures. The state sheets sample the
first button for pointer and keyboard styling. Browser input runs record
hover, press and focus on each interactive control.
Native tests check pointer release, Enter and Space across 462 button cases.
Set `CONTROLS_A11Y` to a directory for native trees and tab traversal.
The input runs exercise each of F009–F019. On hosted macOS, WebKit can
cycle through just the four text fields and page boundary with Tab.
The report records Option+Tab separately in that mode. Check both routes
before comparing with the GPUI tab sequence. For the short picker,
`clickFocus` and `afterClickKey` describe typing after a click. The separate
keyboard check opens with ArrowDown after the typeahead timeout.
The two tabs use the chat radio group in F022–F023.
The upstream tool has open, selected and disabled captures at both widths
and in both themes. The wait capture isolates the trigger and menu at 20
blockers. Compare the first five chosen titles and the lower clipping edge.
The wait and picker shadows differ. GPUI takes the standard deviation, half
the blur value in CSS. The keyboard test wraps from the first result to
the last and back inside the reduced viewport. The browser
interaction run mounts the row with the other tools and changes the count,
viewport, file selection and slot. The keyboard is simulated.

Keep F032, C154, C158, the C054 tool and detail slot, and the C116
after-assignee slot and visual viewport behavior on the upstream track.
Both desktop pairs lack them. JS041 still positions the standard picker
at both pins. The older wait menu is bottom-fixed on narrow layouts.
GPUI uses fully visible bounds for upstream menus, allowing less than the
web minimum of 180 px in an extremely short viewport to keep rows reachable.
The wait fixture uses local choices. The attachment dialog and slot are
browser probes only. Physical input, full assistive technology checks,
in-context integration and pixel approval remain open. A passing run
establishes that the comparisons ran, never that a diff is acceptable.
