# Notice sources

The notice generator reads the licences in the locked Cargo packages first.
For packages without a text it uses a standard MIT, Apache-2.0 or MPL-2.0
text with the Cargo authors, or a repository copy below. Revisions come from
the published crate’s `.cargo_vcs_info.json`.

- [alloc-stdlib 0.3.0](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE)
- [harfrust 0.5.2](https://github.com/harfbuzz/harfrust/blob/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE)
- [taffy 0.16.1](https://github.com/DioxusLabs/taffy/blob/d0ab9cf7344d702d2d24774d31e5237bde989c14/LICENSE)
- [webview2-com and sys 0.39.1](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE)
  and [macros 0.8.1](https://github.com/wravery/webview2-rs/blob/dffa41a8a46d3f5565eefbff2de57d38d399f158/LICENSE)
- The x64 static loader in webview2-com-sys has the same SHA-256 as
  `build/native/x64/WebView2LoaderStatic.lib` in [Microsoft.Web.WebView2
  1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47).
  `webview2-loader` combines the SDK’s LICENSE.txt and NOTICE.txt.
- For the generated objc2 crates without authors, see the
  [0.2.2 licence](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt)
  and [0.3.2 workspace authors](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/Cargo.toml).
- [Symphonia 0.5.5](https://github.com/pdeljanov/Symphonia/blob/6d533f26150953a882a6a111ebd13f0abf7129d5/symphonia/src/lib.rs)
  carries the project copyright in the source headers.
- The Unlicense is from whisper-rs 0.16.0. The bindings also contain
  whisper.cpp’s MIT licence under `whisper.cpp/LICENSE`.

Other copies come from [Whisper](https://github.com/openai/whisper/blob/main/LICENSE),
[Feather](https://github.com/feathericons/feather/blob/v4.29.2/LICENSE),
[Heroicons](https://github.com/tailwindlabs/heroicons/blob/v2.2.0/LICENSE)
and Microsoft’s ONNX Runtime LICENSE and ThirdPartyNotices.txt for
[Intel Mac](https://github.com/microsoft/onnxruntime/tree/v1.22.0) and
[other targets](https://github.com/microsoft/onnxruntime/tree/v1.31.0).
Update these files and the runtime versions in `scripts/licenses.mjs` together
when changing the Intel archive or the ort-sys distribution table.
