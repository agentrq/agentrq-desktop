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
