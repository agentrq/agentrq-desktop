// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A downloaded AppImage has no installer to register its links, so it does so
//! at start. In-app updates replace only the binary, so reuse the handler
//! filename that existing desktop preferences point to.

#[cfg(any(test, target_os = "linux"))]
const FILE: &str = "agentrq-tauri-handler.desktop";

/// Whether the entry in `data` changed, and the system needs telling.
#[cfg(any(test, target_os = "linux"))]
fn write(image: &std::path::Path, data: &std::path::Path) -> std::io::Result<bool> {
    // A desktop entry's quoting cannot carry these as they are.
    let image = image
        .to_str()
        .filter(|path| !path.contains(['"', '`', '$', '\\', '\n', '\r']))
        .ok_or_else(|| std::io::Error::other("unsupported AppImage path"))?;
    // Generic xdg-open treats quotes around the executable as part of its
    // name. Use them only when a desktop entry requires quoting.
    let exec = if image
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
    {
        image.to_owned()
    } else {
        format!(r#""{}""#, image.replace('%', "%%"))
    };
    let [primary, legacy] = super::deep_link::DEEP_LINK_SCHEMES;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=AgentRQ\nTryExec={image}\nExec={exec} %u\nTerminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/{primary};x-scheme-handler/{legacy};\n",
    );
    let dir = data.join("applications");
    let file = dir.join(FILE);
    if std::fs::read_to_string(&file).is_ok_and(|old| old == entry) {
        return Ok(false);
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(file, entry)?;
    Ok(true)
}

// Updating the MIME cache advertises both schemes without changing a user's
// preferred app. If desktop-file-utils is missing, set only unclaimed defaults.
#[cfg(target_os = "linux")]
fn refresh(data: &std::path::Path, command: impl Fn(&str) -> std::process::Command) {
    if command("update-desktop-database")
        .arg(data.join("applications"))
        .status()
        .is_ok_and(|s| s.success())
    {
        return;
    }
    for scheme in super::deep_link::DEEP_LINK_SCHEMES {
        let mime = format!("x-scheme-handler/{scheme}");
        let unclaimed = command("xdg-mime")
            .args(["query", "default", &mime])
            .output()
            .is_ok_and(|out| out.status.success() && out.stdout.trim_ascii().is_empty());
        if unclaimed
            && !command("xdg-mime")
                .args(["default", FILE, &mime])
                .status()
                .is_ok_and(|s| s.success())
        {
            eprintln!("[links] could not register {mime}");
        }
    }
}

/// Only AppImages need runtime registration. The other packages register
/// both schemes during installation.
pub fn register_links() {
    #[cfg(target_os = "linux")]
    if let (Some(image), Some(data)) = (super::updates::appimage(), dirs::data_dir()) {
        std::thread::spawn(move || match write(&image, &data) {
            Ok(true) => refresh(&data, |tool| std::process::Command::new(tool)),
            Ok(false) => {}
            Err(e) => eprintln!("[links] could not register the link handler: {e}"),
        });
    }
}

#[test]
fn the_entry_is_written_once_and_again_after_a_move() {
    let data = tempfile::tempdir().unwrap();
    let data = data.path();
    let image = std::path::Path::new("/opt/my apps/100%/AgentRQ.AppImage");
    assert!(write(image, data).unwrap());
    assert!(!write(image, data).unwrap());
    let entry = std::fs::read_to_string(data.join("applications").join(FILE)).unwrap();
    assert!(entry.contains("Exec=\"/opt/my apps/100%%/AgentRQ.AppImage\" %u\n"));
    assert!(entry.contains("MimeType=x-scheme-handler/agentrq;x-scheme-handler/agentrq-tauri;\n"));
    assert!(write(std::path::Path::new("/opt/AgentRQ.AppImage"), data).unwrap());
    assert!(write(std::path::Path::new("/opt/$HOME/AgentRQ.AppImage"), data).is_err());
}

#[test]
fn an_in_place_update_refreshes_the_existing_handler_once() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("applications");
    std::fs::create_dir(&dir).unwrap();
    let image = std::path::Path::new("/home/user/.local/bin/agentrq-tauri");
    let file = dir.join(FILE);
    std::fs::write(&file, "[Desktop Entry]\nType=Application\nName=AgentRQ\nExec=\"/home/user/.local/bin/agentrq-tauri\" %u\nTerminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/agentrq-tauri;\n").unwrap();
    assert!(write(image, data.path()).unwrap());
    assert!(!write(image, data.path()).unwrap());
    let entry = std::fs::read_to_string(file).unwrap();
    assert!(entry.contains(
        "TryExec=/home/user/.local/bin/agentrq-tauri\nExec=/home/user/.local/bin/agentrq-tauri %u\n"
    ));
    assert!(entry.contains("MimeType=x-scheme-handler/agentrq;x-scheme-handler/agentrq-tauri;\n"));
}

#[cfg(target_os = "linux")]
#[test]
fn the_fallback_preserves_an_existing_default() {
    let data = tempfile::tempdir().unwrap();
    let log = data.path().join("commands");
    for (cache, expected) in [
        ("yes", ""),
        (
            "no",
            "default agentrq-tauri-handler.desktop x-scheme-handler/agentrq-tauri\n",
        ),
    ] {
        std::fs::write(&log, "").unwrap();
        refresh(data.path(), |tool| {
            let mut command = std::process::Command::new("sh");
            command.env("LOG", &log).env("CACHE", cache).args([
                "-c",
                r#"
                case "$0 $*" in
                  "update-desktop-database "*) test "$CACHE" = yes ;;
                  "xdg-mime query default x-scheme-handler/agentrq") echo previous.desktop ;;
                  "xdg-mime query default "*) exit 0 ;;
                  *) echo "$*" >> "$LOG" ;;
                esac
            "#,
                tool,
            ]);
            command
        });
        assert_eq!(std::fs::read_to_string(&log).unwrap(), expected);
    }
}
