// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A downloaded AppImage has no installer to register its links, so it does so
//! at start, in the file the previous app wrote.

#[cfg(any(test, target_os = "linux"))]
const FILE: &str = "agentrq-tauri-handler.desktop";

/// Whether the entry in `data` changed, and the system needs telling.
#[cfg(any(test, target_os = "linux"))]
fn write(image: &std::path::Path, data: &std::path::Path) -> std::io::Result<bool> {
    // A desktop entry's quoting cannot carry these as they are.
    let image = image
        .to_str()
        .filter(|path| !path.contains(['"', '`', '$', '\\', '\n', '\r']))
        .ok_or_else(|| std::io::Error::other("unsupported AppImage path"))?
        .replace('%', "%%");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=AgentRQ\nExec=\"{image}\" %u\nTerminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/{};\n",
        super::deep_link::DEEP_LINK_SCHEME_TAURI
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

/// Does nothing but for an installed AppImage: every other package registers
/// the links when it is installed.
pub fn register_links() {
    #[cfg(target_os = "linux")]
    if let (Some(image), Some(data)) = (super::updates::appimage(), dirs::data_dir()) {
        std::thread::spawn(move || match write(&image, &data) {
            Ok(true) => {
                use std::process::Command;
                let scheme = super::deep_link::DEEP_LINK_SCHEME_TAURI;
                for command in [
                    Command::new("update-desktop-database").arg(data.join("applications")),
                    Command::new("xdg-mime").args([
                        "default",
                        FILE,
                        &format!("x-scheme-handler/{scheme}"),
                    ]),
                ] {
                    if !command.status().is_ok_and(|status| status.success()) {
                        eprintln!("[links] {:?} failed", command.get_program());
                    }
                }
            }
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
    assert!(entry.contains("MimeType=x-scheme-handler/agentrq-tauri;\n"));
    assert!(write(std::path::Path::new("/opt/AgentRQ.AppImage"), data).unwrap());
    assert!(write(std::path::Path::new("/opt/$HOME/AgentRQ.AppImage"), data).is_err());
}
