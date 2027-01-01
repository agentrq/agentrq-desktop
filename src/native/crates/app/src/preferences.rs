// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Refresh desktop preferences on activation, away from the render thread.
use super::*;
use gpui::WindowAppearance;

#[derive(Default, Clone, Copy, PartialEq)]
struct Preferences {
    reduce_motion: bool,
    contrast: bool,
    text_percent: u16,
}

fn setting(tool: &str, args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new(tool);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd.args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(target_os = "linux")]
fn read() -> Preferences {
    let get = |key| setting("gsettings", &["get", "org.gnome.desktop.interface", key]);
    let text = get("text-scaling-factor")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1.);
    Preferences {
        reduce_motion: get("enable-animations").as_deref() == Some("false"),
        contrast: setting(
            "gsettings",
            &["get", "org.gnome.desktop.a11y.interface", "high-contrast"],
        )
        .as_deref()
            == Some("true"),
        text_percent: (100. * text).round() as u16,
    }
}

#[cfg(target_os = "macos")]
fn read() -> Preferences {
    let enabled = |key| {
        setting(
            "/usr/bin/defaults",
            &["read", "com.apple.universalaccess", key],
        )
        .as_deref()
            == Some("1")
    };
    Preferences {
        reduce_motion: enabled("reduceMotion"),
        contrast: enabled("increaseContrast"),
        ..Default::default()
    }
}

#[cfg(windows)]
fn read() -> Preferences {
    let get = |path, key| {
        let value = setting("reg.exe", &["query", path, "/v", key])?;
        let n = value.split_whitespace().last()?;
        n.strip_prefix("0x").map_or_else(
            || n.parse::<u16>().ok(),
            |v| u16::from_str_radix(v, 16).ok(),
        )
    };
    Preferences {
        reduce_motion: get(r"HKCU\Control Panel\Desktop\WindowMetrics", "MinAnimate") == Some(0),
        contrast: get(r"HKCU\Control Panel\Accessibility\HighContrast", "Flags")
            .is_some_and(|v| v & 1 != 0),
        text_percent: get(r"HKCU\Software\Microsoft\Accessibility", "TextScaleFactor")
            .unwrap_or(100),
    }
}

fn dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl Desktop {
    pub(crate) fn follow_system(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !std::env::args().any(|arg| arg == "--theme") {
            self.dark = dark(w.appearance());
            cx.observe_window_appearance(w, |this, w, cx| {
                this.dark = dark(w.appearance());
                cx.notify();
            })
            .detach();
        }
        cx.on_text_scale_factor_change(|cx| cx.refresh_windows())
            .detach();
        cx.observe_window_activation(w, |_, w, cx| {
            if w.is_window_active() {
                Self::refresh_preferences(cx);
            }
        })
        .detach();
        Self::refresh_preferences(cx);
    }

    fn refresh_preferences(cx: &mut Context<Self>) {
        let request = cx.background_spawn(async { read() });
        cx.spawn(async move |view, cx| {
            let prefs = request.await;
            let _ = view.update(cx, |this, cx| {
                cx.set_reduce_motion(prefs.reduce_motion);
                this.contrast = prefs.contrast;
                this.text_scale = f32::from(prefs.text_percent).max(100.) / 100.;
                cx.notify();
            });
        })
        .detach();
    }
}

#[test]
fn follows_native_appearance() {
    use WindowAppearance::*;
    assert!(!dark(Light) && !dark(VibrantLight));
    assert!(dark(Dark) && dark(VibrantDark));
}

/// The browser option uses the desktop locale's hour cycle. An explicit
/// account choice always wins, even when month names are in English.
#[derive(Clone, Copy)]
pub(crate) struct AccountClock(pub bool);
impl gpui::Global for AccountClock {}
impl AccountClock {
    pub fn new(format: &str) -> Self {
        static DEFAULT: std::sync::LazyLock<bool> =
            std::sync::LazyLock::new(|| locale_24(&sys_locale::get_locale().unwrap_or_default()));
        Self(match format {
            "24h" => true,
            "12h" => false,
            _ => *DEFAULT,
        })
    }
}

fn locale_24(locale: &str) -> bool {
    const HOUR_12: &str =
        "AE AG AL AR AS AU BB BD BH BM BN BO BQ BS BT CA CC CL CO CR CU CW CY DJ DM
        DO DZ EC EG EH ER ET FJ FM GD GH GM GR GT GU GY HK HN HT IN IQ JM JO KH KI
        KN KP KR KW KY LB LC LR LS LY MH MO MP MR MV MW MX MY NA NI NZ OM PA PE PG
        PH PK PR PS PW PY QA SA SB SD SG SL SO SS SV SY SZ TC TD TK TN TO TT TV TW
        UM US UY VC VE VG VI VU WS YE ZM";
    let mut parts = locale.split(['-', '_']);
    let language = parts.next().unwrap_or("");
    let region = parts.find(|s| s.len() == 2);
    // CLDR regional defaults, with French Canada following its language.
    match (language, region) {
        ("fr", Some("CA")) => true,
        (_, Some(region)) => !HOUR_12.split_ascii_whitespace().any(|r| r == region),
        _ => !matches!(
            language,
            "" | "C" | "en" | "ar" | "ko" | "hi" | "bn" | "el" | "ur" | "fil"
        ),
    }
}

#[test]
fn clock_precedence() {
    assert!(AccountClock::new("24h").0);
    assert!(!AccountClock::new("12h").0);
    assert_eq!(AccountClock::new("browser").0, AccountClock::new("").0);
    for locale in ["fr-CA", "en-GB", "de", "zh-Hans-CN"] {
        assert!(locale_24(locale))
    }
    for locale in ["en_CA", "en-US", "zh-Hant-TW", "en", ""] {
        assert!(!locale_24(locale))
    }
}
