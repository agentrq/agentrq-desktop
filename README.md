# AgentRQ Desktop (Tauri)

The [AgentRQ](https://agentrq.com) desktop app on [Tauri](https://tauri.app).
It renders the same UI as the web app, built from the frontend of
[agentrq/agentrq](https://github.com/agentrq/agentrq), which this repository
pins as the `src/agentrq` submodule.

## Install

Builds are on the [releases](https://github.com/agentrq/agentrq-desktop/releases)
page, named `AgentRQ-Tauri-<version>-<arch>.<ext>`. The install scripts
below pick the right one, check it against the SHA-256 GitHub records for it,
and install it. Once installed, the app updates itself from those releases.

Every script takes `--version <tag>` (`-Version` on Windows, or
`AGENTRQ_VERSION` anywhere) to install a given release, and `--help`.

The same installs are on agentrq.com:

```sh
curl -fsSL https://agentrq.com/install.sh | sh          # macOS, Linux
```

```powershell
irm https://agentrq.com/install.ps1 | iex               # Windows
```

### macOS (Apple silicon and Intel)

```sh
curl -fsSL https://raw.githubusercontent.com/agentrq/agentrq-desktop/main/install.sh | sh
```

This installs `AgentRQ.app` into `/Applications` (or
`~/Applications` when that is not writable), replacing an `AgentRQ Tauri.app`
from before the app was renamed, or the discontinued Electron `AgentRQ.app`;
open it with `open -a AgentRQ`. Run the same command again to update. If the app
is running, add `-s -- --quit` to have the script close it first.

Or download the `.dmg` for your Mac (`arm64` for Apple silicon, `x64` for
Intel), open it and drag **AgentRQ** into Applications. The build is not
notarized yet, so macOS refuses to open a copy downloaded with a browser until
you clear its quarantine flag:

```sh
xattr -dr com.apple.quarantine "/Applications/AgentRQ.app"
```

The install script needs no such step.

### Linux (x64)

```sh
curl -fsSL https://raw.githubusercontent.com/agentrq/agentrq-desktop/main/install.sh | sh
```

This installs the AppImage as `~/.local/bin/agentrq-tauri`, with a launcher
entry, and needs no root. Run the same command again to update. Pass
`--dir <path>` to install elsewhere.

Or, on Debian and Ubuntu, install the `.deb`, which also pulls in its
dependencies:

```sh
sudo apt install ./AgentRQ-Tauri-<version>-x64.deb
```

Or run the `.AppImage` directly after `chmod +x`. AppImages need FUSE 2:
`sudo apt install libfuse2t64` on Ubuntu 24.04 and later, `libfuse2` on 22.04.

There is no Linux arm64 build yet.

### Windows (x64)

In PowerShell:

```powershell
irm https://raw.githubusercontent.com/agentrq/agentrq-desktop/main/install.ps1 | iex
```

Run the same command again to update. If the app is running, set
`$env:AGENTRQ_QUIT = '1'` first to have the script close it.

Or download `AgentRQ-Tauri-<version>-x64.exe` and run it. Either way it
installs for the current user only, so it needs no administrator rights, and
adds a Start menu entry. If SmartScreen warns about an unrecognised app, choose **More info** →
**Run anyway**. Uninstall it from **Settings → Apps**.

## Build from source

Building, testing and the verify scripts: [`src/tauri/README.md`](src/tauri/README.md).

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

The app also carries the frontends of the paid add-ons from
[agentrq/agentrq-pro](https://github.com/agentrq/agentrq-pro), under the
[PolyForm Noncommercial License 1.0.0](https://github.com/agentrq/agentrq-pro/blob/main/LICENSE.md).
They show only when the AgentRQ server you connect to runs them and its admin
has turned them on; their commercial license is the server's.
