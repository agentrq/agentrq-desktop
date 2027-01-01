// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Command line shared by the interactive and offscreen window.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub demo: bool,
    pub dark: bool,
    pub width: u16,
    pub height: u16,
    pub path: String,
    pub output: Option<String>,
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Options, &'static str> {
    let mut opts = Options {
        demo: false,
        dark: false,
        width: 1050,
        height: 720,
        path: "/tasks/active".into(),
        output: None,
    };
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--demo" => opts.demo = true,
            "--screenshot" => {
                opts.demo = true;
                opts.path = args
                    .next()
                    .filter(|p| p.starts_with('/'))
                    .ok_or("expected a route starting with /")?;
                opts.output = Some(
                    args.next()
                        .filter(|p| !p.is_empty() && !p.starts_with("--"))
                        .ok_or("expected an output path")?,
                );
            }
            "--theme" => {
                opts.dark = match args.next().as_deref() {
                    Some("dark") => true,
                    Some("light") => false,
                    _ => return Err("expected light or dark"),
                }
            }
            "--size" => {
                let size = args.next().ok_or("expected WxH")?;
                let (w, h) = size.split_once('x').ok_or("expected WxH")?;
                let dimension = |s: &str| {
                    s.parse::<u16>()
                        .ok()
                        .filter(|n| (1..=8192).contains(n))
                        .ok_or("expected 1–8192 pixels")
                };
                opts.width = dimension(w)?;
                opts.height = dimension(h)?;
            }
            _ => {
                return Err(
                    "usage: agentrq-desktop-native [--demo] [--screenshot /route file.png] [--size WxH] [--theme light|dark]",
                );
            }
        }
    }
    Ok(opts)
}

#[test]
fn modes() {
    let run = |s: &str| parse(s.split_whitespace().map(String::from));
    assert!(!run("").unwrap().demo);
    assert!(run("--demo --theme light").unwrap().demo);
    assert_eq!(
        run("--theme dark --screenshot /pano test.png --size 420x680").unwrap(),
        Options {
            demo: true,
            dark: true,
            width: 420,
            height: 680,
            path: "/pano".into(),
            output: Some("test.png".into())
        }
    );
    for bad in [
        "--other",
        "--size",
        "--size 0x1",
        "--size 42",
        "--size 32x9999",
        "--theme blue",
        "--screenshot",
        "--screenshot /",
        "--screenshot x y",
    ] {
        assert!(run(bad).is_err(), "{bad}");
    }
}
