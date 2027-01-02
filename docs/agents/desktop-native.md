# Native desktop

Work in `src/native` with its single Cargo.lock. In `crates/`, `app` owns the
window and routes. Both the gallery and app use `ui` for controls, input,
icons, fonts and theme. `client` owns profiles, auth, typed records and events
via `crates/core`, without GPUI. `content` owns document parsers and views,
`terminal` the emulator and view, `system` OS integration. Only `guest` may
use webviews for attachment previews and the side panel.
Native desktop excludes extensions, including routes, drawers, settings, shortcuts, hosting and Node downloads.

## Linux ARM64 dev box

Use a clean clone for the container's Git inventory tests. Docker runs outside
this box, so copy the checkout including .git. Cargo writes to `/target` in
the container. Run in one shell from an empty directory.

```sh
git clone --depth 1 https://github.com/agentrq/agentrq-desktop.git native
cd native
git submodule update --init --depth 1
box=native-$(date +%s)
docker run -d --name "$box" -e CARGO_TARGET_DIR=/target -w /repo/src/native rust:1.100.1-trixie sleep infinity
docker exec "$box" sh -c 'apt-get update && apt-get install -y libxkbcommon-x11-dev libwayland-dev libfontconfig-dev libxcb1-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-xcb-dev libasound2-dev mesa-vulkan-drivers libclang-dev libwebkit2gtk-4.1-dev fonts-inter xvfb xdotool cmake squashfs-tools'
tar --owner=0 --group=0 -cf - . | docker cp - "$box":/repo
docker exec "$box" cargo build --workspace --locked
docker exec "$box" cargo test --workspace --locked
docker exec -d "$box" Xvfb :99 -screen 0 1280x1024x24 -nolisten tcp
app=/target/debug/agentrq-desktop-native
docker exec -d -e DISPLAY=:99 "$box" "$app" --demo
docker exec -e DISPLAY=:99 "$box" xdotool search --sync --name AgentRQ getwindowgeometry
for spec in light:1050x720 dark:420x680; do
  theme=${spec%:*}
  docker exec "$box" "$app" --screenshot /tasks/active "/tmp/$theme.png" --size "${spec#*:}" --theme "$theme"
  docker cp "$box:/tmp/$theme.png" "/tmp/$theme.png"
done
```

Screenshots automatically use offline demo records and render at 1× without
DISPLAY. For edits, copy from your worktree root with
`docker cp src/native/. "$box":/repo/src/native` and rebuild. Remove the
disposable container with `docker rm -f "$box"` when done.

## Frontend drift

The inventory job compares both pins with the native route table, the bridge
members in platform.tsv and the Rust request constructors. Keep the frontend
caller names after the dash on each shared constructor. Leave native-only
requests unmarked. When adding a URL builder, test its expansion in drift.test.mjs.

## Add a screen

Find the outlet ID in `routes.tsv`, then its module in
`crates/app/src/screens/mod.rs`. Replace just that screen's `render` stub.
For a new pinned screen register its module and renderer there. The router
reads the TSV directly. Run the workspace tests and capture a concrete path.

## Guest windows

On Wayland use XWayland for the whole window. When DISPLAY is present,
guest::application selects GPUI X11 and the guest selects GDK X11. XCB and
Xlib address the same child by XID. A native Wayland-only session can run
the shell but needs XWayland for guests. Keep the OS child in sync with
the painted GPUI slot and hide it while a native menu covers the page.
On headless Weston with XWayland, resizing 1440×900 to 800×500 resized
WebKitGTK with the GPUI parent. Typing worked in the page and back in
the native toolbar with the menu open.

On macOS return focus before detaching the view. WebKit can cache helpers, so check view release, page silence, bounded counts and full exit on quit.

Provider sign-in reuses the side panel. Only the native login screen can
supply a client request and a one-shot reply. Use a fresh private store
for each attempt, return only the server session cookies (including the
path-scoped refresh cookie), then let the profile worker verify the session.

## Preview packages

Use `[preview]` in the tip commit for all five targets or
run `npm ci --ignore-scripts --prefix src/native` and
`node src/native/package.mjs --preview` locally (Windows needs rc.exe on PATH).
Installers and symbols land separately in `src/native/target/{packages,symbols}`.
Only `AgentRQ-Preview-*` with the amber dot installs alongside AgentRQ.
Preview copies profile names and servers once. Sign in again. It owns no
links or file types and never checks for updates. Uninstall keeps local data.

- Linux — Install the downloaded unsigned deb with `sudo apt install ./AgentRQ-Preview-*.deb`, confirm the prompt and remove with `sudo apt remove agent-rq-preview`. For AppImage, allow execution in Properties, run and delete the file.
- macOS — Open the matching DMG, drag AgentRQ Preview to Applications, try opening it once, then use System Settings → Privacy & Security → Open Anyway for the ad hoc build. To remove, quit and drag AgentRQ Preview to Trash.
- Windows — Run the Preview installer, use More info → Run anyway if prompted and you trust the download, then remove AgentRQ Preview in Settings → Apps → Installed apps.

`[package]` or omitting `--preview` builds the replacement with the installed
identity. Neither workflow publishes releases. Production signing and
notarization require release-owner authorization.

## Voice input

Build in `src/native` with CMake and libclang available. Windows ARM64
needs clang-cl and Ninja in the ARM64 developer shell. Use
`cargo build -p app --no-default-features` or set `AGENTRQ_VOICE=0` for
package.mjs to omit the voice worker. A workspace build still tests its crate.

The first microphone click asks before downloading multilingual Whisper Base
(148 MB). Only the model is cached. Workspace settings → Input selects the
language and can remove the shared model. Leaving the screen or closing the
window drops the session, including when macOS hides the window.

## Deep links

Use `agentrq://` for new links. Keep `agentrq-tauri://` registered for
saved links. Both go through `core::deep_link` on first launch, single-instance
forwarding and macOS URL events. Sign-in uses the side panel cookies.

Check both names on upgrade from 1.2.0. Windows runs NSIS again, macOS
reopens the replacement bundle and Debian replaces its launcher on upgrade.
An AppImage replaces only itself, so `system::links` refreshes its per-user
handler on launch. Test with a temporary home and an existing default too.
Preview must continue to register neither scheme.

## Third-party notices

`npm test` reads locked Cargo metadata for the five release targets. For
a missing licence text, check the published crate’s repository revision
and record the source in `src/native/licenses/README.md`.

Build Linux packages on Ubuntu or Debian with `squashfs-tools` installed.
The AppImage step looks up each copied library with dpkg, including GTK
modules, and adds its source version and copyright file before signing.
Review the library’s own files in the distribution copyright before
adding a binary package to `scripts/appimage.mjs`. GTK’s TIFF loader uses
the host’s libtiff.so.6. The .deb uses the host’s GTK and WebKitGTK.

## Release compatibility

The Release workflow runs `src/native/package.mjs` on five targets. The
installer CLI runs only at build time in a temporary project. Keep
`bundle/tauri.conf.json` for the installed identifier, executable, URL schemes,
feed endpoints and public key. Keep the signed archive byte-for-byte.
The draft must contain all five signed updater targets before publication.

- Name the seven downloads `AgentRQ-<version>-<arch>.<ext>` (dmg, deb,
  AppImage and Windows exe). Installers select exact names. In 0.x the
  short name could be Electron, so only select the Tauri package there.
- Keep `latest-tauri.json` pointing at `AgentRQ-Tauri-` archives. Version
  1.2.0 compares the full URL and rejects the short name before download.
  Version 0.38.0 reads this feed too. Copy the AppImages and exe unchanged
  under both names. The two app.tar.gz archives and all five signatures
  need only the old names. New clients accept either exact URL.
- Keep the installed identity, command, URL scheme and data paths unchanged.
  Coordinate changes to the website installers before publishing.

Before the first release, verify the paired pins, review the reference tests
and confirm that the version exceeds the last published one. Record its tag
for rollback. Check the required updater signing key and its password.
The Mac build uses an ad-hoc signature unless a certificate is configured.
Notarization also needs an Apple account, app-specific password and team ID.
Check that branch protection requires the native Test jobs. Exercise upgrade
and rollback on a copy of each installed platform with the signed updater
feed before enabling automatic tagging. See
[upgrade behavior](../../README.md#upgrading-and-going-back).

In Native desktop packages, turn Preview off and upgrade on to exercise
updates from 1.2.0. After all five builds pass, the three upgrade jobs use
the same run’s archives and installer. Each signs a byte-identical copy
with a disposable key. A helper built from the 1.2.0 updater reads the
local feed and package instead of contacting the release service. It checks
the URL, signature and version before installing over the published app.
The jobs check the installed executable and notices and save screenshots
before and after. The production feed and update prompt are outside this test.

## Local task titles

The title crate links ONNX Runtime statically. The Intel Mac build uses the
last Intel archive. It also omits the graph’s empty twelfth attention input
which that runtime rejects. Both graphs have pinned checksums. Keep the model revision, three
file hashes, Granite chat template and tensor shapes in sync. Run the real
download and CPU test with `cargo test -p title real_title -- --ignored`.

V027 owns only manual requests. The signed-in worker owns background naming,
including the device preference from Settings → Input. Close its inbox on
account changes. The pinned API offers separate GET and PATCH requests.
Checking for Untitled immediately before PATCH protects edits made during
generation. Closing the remaining race requires a conditional server update.
