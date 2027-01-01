// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// ort-sys no longer distributes Intel Mac archives. Link the last static
// Intel build with its backwards-compatible C API. No runtime search path or dylib.
use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let run = |program: &str, args: &[&str]| {
        let out = Command::new(program)
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{program}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };
    // Both static archives contain CoreML availability checks. Rust passes
    // -nodefaultlibs, so explicitly link Clang's macOS version helpers.
    let resources = run(
        "xcrun",
        &["--sdk", "macosx", "clang", "-print-resource-dir"],
    );
    let resources = std::str::from_utf8(&resources).unwrap().trim();
    println!("cargo:rustc-link-search=native={resources}/lib/darwin");
    println!("cargo:rustc-link-lib=static:-bundle=clang_rt.osx");
    if env::var("CARGO_CFG_TARGET_ARCH").unwrap() != "x86_64" {
        return;
    }
    let url = "https://cdn.pyke.io/0/pyke:ort-rs/ms@1.22.0/x86_64-apple-darwin.tgz";
    let sha = "e0538783248bbb77d2e97556134b8cc47cfc35ac3d762067d51eaf8355c0f48e";
    if !dir.join("onnxruntime/lib/libonnxruntime.a").is_file() {
        run("curl", &["-fsSL", "--retry", "3", url, "-o", "ort.tgz"]);
        let hash = run("shasum", &["-a", "256", "ort.tgz"]);
        assert!(
            hash.starts_with(sha.as_bytes()),
            "Invalid Intel ONNX Runtime archive"
        );
        run(
            "tar",
            &["-xzf", "ort.tgz", "onnxruntime/lib/libonnxruntime.a"],
        );
    }
    println!(
        "cargo:rustc-link-search=native={}/onnxruntime/lib",
        dir.display()
    );
    println!("cargo:rustc-link-lib=static=onnxruntime");
    println!("cargo:rustc-link-lib=c++");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=CoreML");
}
