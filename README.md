# AgentRQ Desktop

[AgentRQ](https://agentrq.com) is a native Rust desktop app for managing
tasks, workspaces and coding agents. GPUI draws the interface. Only attachment
previews and the side panel browser use embedded web content.

## Install

Builds are on the [releases](https://github.com/agentrq/agentrq-desktop/releases)
page. Choose `AgentRQ-<version>-<arch>.<ext>` for your computer. Versions
through 1.2.0 use older filenames. New releases still
include files under those names for automatic updates. The scripts below
select the installer and verify its SHA-256 against GitHub's record.
The AppImage, macOS and Windows packages check for signed updates at launch
and every 15 minutes. Choose Install to download and apply one. For Debian
packages, install the newer .deb with your package manager.

Choose **Help → Open source licences** to open `THIRD-PARTY-LICENSES.txt`, also available on the release page.
The system libraries in the Linux AppImage have their own licences, listed with their versions and source links in that file.

Every script takes `--version <tag>` (`-Version` on Windows, or
`AGENTRQ_VERSION` anywhere) to install a given release, and `--help`.

The same installs are on agentrq.com:

```sh
curl -fsSL https://agentrq.com/install.sh | sh          # macOS, Linux
```

```powershell
irm https://agentrq.com/install.ps1 | iex               # Windows
```

### macOS (Apple Silicon and Intel)

```sh
curl -fsSL https://raw.githubusercontent.com/agentrq/agentrq-desktop/main/install.sh | sh
```

The script installs `AgentRQ.app` in `/Applications` or `~/Applications`.
Quit AgentRQ first or pass `-s -- --quit`. For a manual install, open the
matching disk image (`arm64.dmg` for Apple Silicon or `x64.dmg` for Intel)
and drag AgentRQ into Applications.

The Mac build is not notarized by Apple. If macOS blocks the copy you
downloaded in a browser, check that it came from the official release,
then clear its quarantine flag.

```sh
xattr -dr com.apple.quarantine "/Applications/AgentRQ.app"
```

The install script needs no such step.

### Linux (x64 and arm64)

```sh
curl -fsSL https://raw.githubusercontent.com/agentrq/agentrq-desktop/main/install.sh | sh
```

This installs the AppImage as `~/.local/bin/agentrq-tauri`, with a launcher
entry, and needs no root. Run the same command again to update. Pass
`--dir <path>` to install elsewhere.

Or, on Debian and Ubuntu, install the `.deb`, which also pulls in its
dependencies:

```sh
sudo apt install ./AgentRQ-<version>-x64.deb
```

On v0.38.0, the Debian package can offer an AppImage update that it cannot
install. Quit AgentRQ and use the apt command above to upgrade in place.
Running `install.sh` alongside a Debian installation adds a separate AppImage.

Or run the `.AppImage` directly after `chmod +x`. AppImages need FUSE 2:
`sudo apt install libfuse2t64` on Ubuntu 24.04 and later, `libfuse2` on 22.04.

Use the arm64 package on ARM machines. The desktop requires Vulkan or OpenGL and an X11 display. On Wayland, enable XWayland for the browser panel.

### Windows (x64)

In PowerShell:

```powershell
irm https://raw.githubusercontent.com/agentrq/agentrq-desktop/main/install.ps1 | iex
```

Run the same command again to update. If the app is running, set
`$env:AGENTRQ_QUIT = '1'` first to have the script close it.

Or download `AgentRQ-<version>-x64.exe` and run it. Either way it
installs for the current user only, so it needs no administrator rights, and
adds a Start menu entry. If SmartScreen warns about an unrecognised app, choose **More info** →
**Run anyway**. Uninstall it from **Settings → Apps**.

## Open a task from a link

Use `agentrq://workspaces/<workspaceId>/tasks/<taskId>` to open a task
or `agentrq://events` to open Events. Saved `agentrq-tauri://` links still
work. After updating an AppImage, launch it once to refresh its handlers.
If a discontinued Electron installation opens instead, select the native
app as the default for `agentrq` or remove the old copy.

Removing the Windows or Debian package or trashing the Mac app removes
its handlers. AppImages have no uninstaller. Quit the app, delete the
AppImage and remove its entries from the applications directory
(`~/.local/share/applications` by default). Remove `agentrq-tauri.desktop`
if installed by the script and `agentrq-tauri-handler.desktop` if it points
to that image. Run `update-desktop-database ~/.local/share/applications`
to refresh the cache.

## Printing

Choose **File → Print** from the application menu (F10) and confirm to send
the visible window as one image to the default printer. On Linux this needs
X11 or XWayland and the `lp` command from `cups-client`.

## Upgrading and going back

Quit all running copies before upgrading. On first launch AgentRQ reads the
previous installation’s profile names, remembered names, email addresses,
picture URLs, active profile and valid server URLs.
It restores the window size, position and maximized state where the display
allows. Existing native profiles and window settings take priority.
`AGENTRQ_SERVER_URL` still fixes the server when configured.

Sign in again in each profile. Set local preferences, workspace mutes and
site permissions again. Browser storage, local drafts, cached files and
sign-in credentials stay in the old installation’s data directory. Synced
tasks and settings return from the server. Native data lives under
`agentrq-native` in the OS local data directory, including `logs/panic.log`.

To go back, quit AgentRQ and install the last known good version from
[Releases](https://github.com/agentrq/agentrq-desktop/releases) using the
version option above. If the installer refuses a downgrade, remove the
application first and retain its data. The previous version reads its own
profiles and sessions. Expired sessions require sign-in. New local changes
do not sync back. The previous app downloads the newer release by itself
and installs it when you quit, so going back to it lasts only until then.

## Build from source

See the [native build instructions](docs/agents/desktop-native.md) and
[test commands](src/native/README.md). The two pinned source repositories
provide reference screens, assets and API contracts for development.

## Versions

This repository takes its version numbers from
[agentrq/agentrq](https://github.com/agentrq/agentrq), not from its own
changes: desktop vX.Y.Z is built from agentrq vX.Y.Z. So its versions do not
follow semantic versioning on their own, and releases before v0.24.0 skip
some agentrq versions.

Every agentrq release is followed by itself: agentrq tells this repository
once it is published, and the Follow agentrq workflow opens a pull request
that moves the `src/agentrq` pin to it and stamps the app with its version.
It moves the add-ons' `src/agentrq-pro` pin too, to the agentrq-pro release
built on it, so it waits for that release. It merges once its checks pass,
and Tag the release then tags it, which releases the app. When agentrq changed its desktop code since the old pin,
the pull request waits for a review instead, since that may need porting
here. Both workflows need the `AGENTRQ_PRO_BOT_TOKEN` secret, and so does
Auto-merge, to start Test on main in a way that lets Tag the release follow it.

## License

AgentRQ Desktop is dual-licensed:

- **Open source:** [AGPL-3.0-only](LICENSE).
- **Commercial:** a [commercial licence](LICENSE-COMMERCIAL) from Contextual, Inc., for proprietary use without the AGPL's obligations. It lets you modify the source for internal use while your subscription lasts, without changing its branding or licensing, though Contextual makes no warranty that updates will apply to modified code. Contact [hi@agentrq.com](mailto:hi@agentrq.com).

The pinned [add-on reference](https://github.com/agentrq/agentrq-pro)
has its own [license](https://github.com/agentrq/agentrq-pro/blob/main/LICENSE.md).
