# Copies of other people's packages

## gpui_platform_apple 0.3.0

- From: https://crates.io/crates/gpui_platform_apple/0.3.0, Apache-2.0
  (`LICENSE-APACHE` in the folder), revision
  531fd5df2f7fb9c6f8406f885c5254dfa5755ba9 of its repository.
- SHA-256 of the package:
  40c66e5c761edd470af0006b280667165bc660767e4baf1f426eed6315ee7c52
- Every file is as published, except for the changes listed here. Keep it
  unformatted, so that a comparison with the package shows only those.

Changes:

- `src/text_system.rs`, `rasterize_glyph`: `cx.set_should_smooth_fonts(false)`
  when a glyph is not dilated. Core Graphics smooths by default, which draws
  text about 17 % heavier than `-webkit-font-smoothing: antialiased` does in
  the web app. `plain_letters` in `crates/system/src/macos.rs` turns the
  dilation off; nothing outside the package can turn off the smoothing.

Remove the copy, and `[patch.crates-io]` in `Cargo.toml`, when a published
version does this itself or offers a setting for it.

`test/vendor.test.js` fails when `Cargo.lock` no longer builds this copy, which
Cargo itself only warns about.
