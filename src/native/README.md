# Native desktop gallery

The gallery starts with a reference inventory. The Tauri app remains the
visual reference and the shipped application. No native screen is approved
by these checks.

## Verify the reference

From a clean checkout of the desktop repository, run

```sh
git submodule update --init
(cd src/agentrq/frontend && npm ci)
cargo test --locked --manifest-path src/native/Cargo.toml
node --test src/native/template-index.test.mjs
node src/native/template-index.mjs > template-elements.jsonl
```

The last command is optional. It writes one record per template element,
including attributes and one-based source coordinates. Filter by `owner`
to find controls and branches for a gallery fixture. Source paths start
under `src/`. The compiler comes from the pinned Vue installation.

## Updating the reference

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
