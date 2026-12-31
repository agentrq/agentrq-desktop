// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

mod library;
use gpui::{prelude::*, px, size};
use std::env;
use ui::{
    bind_navigation, controls,
    gallery::{Gallery, Specimen, foundations},
    theme,
};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if library::run(&args) {
        return;
    }
    if args
        .first()
        .is_some_and(|arg| arg == "--controls" || arg == "--window" || arg == "--smoke")
    {
        let controls = args[0] == "--controls";
        let panel = args.get(1).cloned().unwrap_or_else(|| "form".into());
        let smoke = args[0] == "--smoke";
        gpui_platform::application().run(move |cx| {
            ui::fonts::install(cx.text_system());
            bind_navigation(cx);
            cx.open_window(Default::default(), move |window, cx| {
                if smoke {
                    window.on_next_frame(|window, cx| {
                        println!(
                            "GPUI frame at {}x on {:?}",
                            window.scale_factor(),
                            window.gpu_specs()
                        );
                        cx.quit();
                    });
                }
                cx.new(|cx| {
                    let root = cx.focus_handle();
                    window.focus(&root, cx);
                    Gallery {
                        specimen: if controls {
                            Specimen::Controls(
                                cx.new(|cx| {
                                    controls::Controls::new(true, false, "live", &panel, cx)
                                }),
                            )
                        } else {
                            Specimen::Switch
                        },
                        root,
                        dark: false,
                        checked: false,
                    }
                })
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
        return;
    }
    let [path, theme, state, scale, extra @ ..] = args.as_slice() else {
        panic!(
            "Expected output.png light|dark state 1|1.5|2 [font label value description] or --window"
        )
    };
    let scale: f32 = scale.parse().unwrap();
    assert!([1., 1.5, 2.].contains(&scale));
    assert!(matches!(theme.as_str(), "light" | "dark"));
    let mut cx = ui::headless::context();
    let mut viewport = size(px(192.), px(96.));
    let specimen = match (state.as_str(), extra) {
        ("theme" | "controls", [track, width, interaction, face_or_panel, path]) => {
            let width: f32 = width.parse().unwrap();
            viewport = size(px(width), px(if state == "controls" { 648. } else { 580. }));
            let fonts = cx.text_system();
            let names = theme::INTER.map(|w| w.to_string()).into_iter().chain(
                theme::MONO
                    .into_iter()
                    .flat_map(|w| [format!("Monolatin{w}"), format!("Monogreek{w}")]),
            );
            fonts
                .add_fonts(
                    names
                        .map(|name| {
                            std::fs::read(std::path::Path::new(path).join(format!("{name}.ttf")))
                                .unwrap()
                                .into()
                        })
                        .collect(),
                )
                .unwrap();
            println!(
                "Theme {} transition {}ms",
                theme::VERSION,
                theme::TRANSITION_MS
            );
            if state == "controls" {
                Specimen::Controls(cx.new(|cx| {
                    controls::Controls::new(
                        track == "preview",
                        theme == "dark",
                        interaction,
                        face_or_panel,
                        cx,
                    )
                }))
            } else {
                Specimen::Foundations(foundations::Sheet {
                    width,
                    track: track.clone(),
                    state: interaction.clone(),
                    monospace: face_or_panel.clone(),
                })
            }
        }
        ("on" | "off", []) => Specimen::Switch,
        ("horizontal" | "vertical", []) => Specimen::Divider {
            vertical: state == "vertical",
        },
        ("form" | "chat" | "compact" | "readonly", [path, label, value, description]) => {
            let fonts = cx.text_system();
            let weights = [400, 500, 700];
            let faces = weights.map(|weight| {
                let file = std::path::Path::new(path).join(format!("{weight}.ttf"));
                std::fs::read(file).unwrap().into()
            });
            fonts.add_fonts(Vec::from(faces)).unwrap();
            let names = fonts.all_font_names();
            for weight in weights {
                assert!(
                    names.contains(&format!("GalleryInter{weight}")),
                    "Missing Inter {weight}"
                );
            }
            Specimen::Field {
                size: state.clone(),
                label: label.clone(),
                value: value.clone(),
                description: description.clone(),
            }
        }
        _ => panic!("Unknown fixture state or missing inputs"),
    };
    let window = cx
        .open_window(viewport, |_, cx| {
            cx.new(|cx| Gallery {
                specimen,
                root: cx.focus_handle(),
                dark: theme == "dark",
                checked: state == "on",
            })
        })
        .unwrap();
    cx.simulate_window_scale_factor_change(window.into(), scale);
    ui::headless::save(&mut cx, window.into(), path).unwrap();
}
