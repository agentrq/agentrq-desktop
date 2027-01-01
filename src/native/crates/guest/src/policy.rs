// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use agentrq_desktop_core::{profiles::is_valid_profile_id, side_panel::child};
use std::path::{Path, PathBuf};
use url::Url;

pub fn storage(root: &Path, id: &str) -> Option<PathBuf> {
    is_valid_profile_id(id).then(|| root.join("guests").join(child::panel_data_dir(id)))
}

pub fn web(url: &str) -> bool {
    web_url(url).is_some()
}

pub(super) fn web_url(url: &str) -> Option<Url> {
    Url::parse(url).ok().filter(allowed)
}

fn allowed(u: &Url) -> bool {
    matches!(u.scheme(), "http" | "https")
        && u.host().is_some()
        && u.username().is_empty()
        && u.password().is_none()
        && !child::is_app_internal(u.as_str())
}

pub fn address(input: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty()
        || text
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let explicit = text.split_once("://").is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    });
    if let Some((_, tail)) = text.split_once(':')
        && !text.starts_with('[')
        && !tail.starts_with(|c: char| c.is_ascii_digit())
        && !explicit
    {
        return None;
    }
    let url = if explicit {
        Url::parse(text).ok()?
    } else {
        let mut url = Url::parse(&format!("https://{text}")).ok()?;
        if matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) {
            url.set_scheme("http").ok()?;
        }
        url
    };
    allowed(&url).then(|| url.into())
}

pub fn width(wanted: Option<f32>, room: f32) -> f32 {
    let max = (room - 480.).max(320.);
    wanted.unwrap_or(max).clamp(320., max).round().min(room)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn origins() {
        assert_eq!(address(" Example.org ").unwrap(), "https://example.org/");
        assert_eq!(address("localhost:3000").unwrap(), "http://localhost:3000/");
        assert_eq!(address("[::1]/hi").unwrap(), "http://[::1]/hi");
        assert_eq!(
            address("HtTpS://EXAMPLE.org").unwrap(),
            "https://example.org/"
        );
        assert_eq!(address("https://localhost").unwrap(), "https://localhost/");
        for bad in [
            "",
            "two words",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "ipc://localhost/invoke",
            "tauri://localhost",
            "http://ipc.localhost/send",
            "https://tauri.localhost",
            "data:text/html,hi",
            "https://a:token@site.test",
            "https:\\evil",
        ] {
            assert!(address(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn guest_storage_is_separate() {
        let root = Path::new("app");
        let a = storage(root, "alice").unwrap();
        assert_ne!(a, storage(root, "bob").unwrap());
        assert!(a.starts_with(root.join("guests")));
        for bad in ["../alice", "", "a/b", "C:\\users"] {
            assert!(storage(root, bad).is_none())
        }
    }
    #[test]
    fn panel_limits() {
        assert_eq!(width(None, 1080.), 600.);
        assert_eq!(width(Some(401.1), 1080.), 401.);
        assert_eq!(width(Some(600.), 420.), 320.);
        assert_eq!(width(None, 300.), 300.);
    }
}

// Only accept the browser's numbered destination directly under Downloads.
// A missing downloads directory must never fall back to the working directory.
pub fn download(url: &str, path: &Path, downloads: Option<&Path>) -> bool {
    web(url)
        && downloads.is_some_and(|dir| path.parent() == Some(dir))
        && path.is_absolute()
        && path
            .file_name()
            .is_some_and(|name| !name.to_string_lossy().starts_with('.'))
        && path
            .symlink_metadata()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

#[test]
fn downloads_stay_in_the_chosen_directory() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let url = "https://example.org/report";
    let file = dir.join("report.pdf");
    assert!(download(url, &file, Some(dir)));
    assert!(!download(url, &file, None));
    assert!(!download("file:///secret", &file, Some(dir)));
    assert!(!download(url, &dir.join("../escape"), Some(dir)));
    assert!(!download(url, &dir.join(".hidden"), Some(dir)));
    std::fs::write(&file, "existing").unwrap();
    assert!(!download(url, &file, Some(dir)));
}
