# AgentRQ Desktop: codebase notes

The native Rust desktop app lives in `src/native`.

## Layout

Read [the native desktop note](docs/agents/desktop-native.md) before editing.
Use [the screen map](docs/agents/desktop-native-parity.md) to find owners.
`src/native/crates` holds the app and shared core. Keep OS integration in
`system`, network and profile state in `client`, and embedded browsing in
`guest`. Only the side panel and attachment previews may host web content.

`src/agentrq` and `src/agentrq-pro` are pinned submodules for reference tests
and assets. Never edit them here. Change upstream and move the paired pins
in a reviewed pull request. Keep the nested submodule uninitialized.

## Rules

- **Releases are the update feed.** A `v*` tag on main builds every platform
  into a draft, writes `latest-tauri.json`, then publishes. The four version
  stamps must agree with the tag (`node src/native/scripts/check-versions.mjs`).
  Apps installed before the move poll agentrq/agentrq's releases, whose release
  workflow copies `latest-tauri.json` from here. Keep that feed and its signed
  `AgentRQ-Tauri-*` assets for 1.2.0. Name manual downloads `AgentRQ-<version>-<arch>.<ext>`.
  See [release compatibility](docs/agents/desktop-native.md#release-compatibility).
- **Each agentrq release is paired by a workflow, not by hand**
  (`follow-agentrq.yml`, then `tag-release.yml` once main's Test passes). Only
  a commit whose pin is agentrq's own vX.Y.Z, with agentrq-pro's release on it,
  is tagged vX.Y.Z: never stamp a version without moving both pins with it.
- **A new dependency starts at its latest release**, with that as its floor.
- Every source file carries the `AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial`
  header: the repository is dual-licensed (`LICENSE`, `LICENSE-COMMERCIAL`).

## Running tests

```bash
git submodule update --init
(cd src/agentrq/frontend && npm ci)
cd src/native && npm ci --ignore-scripts && npm test
cargo build --workspace --locked && cargo test --workspace --locked
```

## Commit and pull request convention

Include `Task: <taskID>` in the commit body. A pull request description says
what changed, why, the test coverage of the new lines and the effect on the
total, and ends with
`Generated with [AgentRQ](https://agentrq.com) for TaskID: <taskID>`.
