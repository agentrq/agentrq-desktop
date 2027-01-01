// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A panic is written to the app's log dir before the process goes down.
//!
//! A release build on Windows has no console, and a macOS or Linux app started
//! from its icon has nowhere for stderr to go, so without this a crash leaves
//! no trace. The previous hook still runs after ours.

use std::fs;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The file panics are appended to.
pub fn log_file(dir: &Path) -> PathBuf {
    dir.join("panic.log")
}

static ROUTE: Mutex<&'static str> = Mutex::new("startup");
static WRITING: Mutex<()> = Mutex::new(());

/// Only the static pattern from the router, never the actual URL.
pub fn route(pattern: &'static str) {
    if let Ok(mut current) = ROUTE.lock() {
        *current = pattern;
    }
}

fn line(info: &PanicHookInfo<'_>, now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // Even literal panic payloads can come from the user. Keep only source
    // coordinates, without a build machine's directory names.
    let at = info
        .location()
        .map(|l| {
            let file = l.file().rsplit(['/', '\\']).next().unwrap_or_default();
            format!("{file}:{}", l.line())
        })
        .unwrap_or_default();
    let pattern = ROUTE.try_lock().map_or("unknown", |r| *r);
    format!(
        "{secs} panic at {at} version={} commit={} os={} arch={} route={pattern}\n",
        env!("CARGO_PKG_VERSION"),
        env!("BUILD_COMMIT"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn append(dir: &Path, text: &str) -> std::io::Result<()> {
    let _guard = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(dir)?;
    let log = log_file(dir);
    let old = fs::read_to_string(&log).unwrap_or_default();
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let mut lines = old.lines().rev().take(19).collect::<Vec<_>>();
    while let Some(line) = lines.pop() {
        if line.len() <= 512 {
            writeln!(file, "{line}")?;
        }
    }
    file.write_all(text.as_bytes())?;
    file.persist(log)?;
    let _ = fs::remove_file(dir.join("panic.seen"));
    Ok(())
}

/// Check availability without reading any of the log into the issue form.
pub fn existing_crash_log(dir: &Path) -> Option<PathBuf> {
    let log = log_file(dir);
    let metadata = log.metadata().ok()?;
    (metadata.is_file() && metadata.len() > 0).then_some(log)
}

#[test]
fn report_can_find_an_already_seen_log() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert!(existing_crash_log(dir).is_none());
    fs::write(log_file(dir), "").unwrap();
    assert!(existing_crash_log(dir).is_none());
    append(dir, "panic\n").unwrap();
    assert_eq!(take_notice(dir), Some(log_file(dir)));
    assert_eq!(existing_crash_log(dir), Some(log_file(dir)));
}

/// Only a new panic can cause a notice. A missing clean-exit marker alone
/// would also flag machine shutdowns, updates and interrupted installs.
pub fn take_notice(dir: &Path) -> Option<PathBuf> {
    let _guard = WRITING.lock().ok()?;
    let log = existing_crash_log(dir)?;
    fs::File::create_new(dir.join("panic.seen")).ok()?;
    Some(log)
}

#[test]
fn show_once_per_panic_and_skip_panics_followed_by_clean_quit() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert_eq!(take_notice(dir), None);
    append(dir, "first panic\n").unwrap();
    assert_eq!(take_notice(dir), Some(log_file(dir)));
    assert_eq!(take_notice(dir), None);
    append(dir, "caught panic\n").unwrap();
    let _ = take_notice(dir); // the app quit normally
    assert_eq!(take_notice(dir), None);
    append(dir, "another panic\n").unwrap();
    assert_eq!(take_notice(dir), Some(log_file(dir)));
}

/// Installs the hook. A failure to write is ignored: the panic is already the
/// thing being reported, and the previous hook still prints it.
pub fn install(dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = append(&dir, &line(info, SystemTime::now()));
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// The panic hook is global: tests that swap it take turns.
    static HOOK: Mutex<()> = Mutex::new(());

    /// Runs `f` under a hook that captures the line `line` makes for its panic.
    fn line_for(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
        let _turn = HOOK.lock().unwrap();
        let out = Arc::new(Mutex::new(String::new()));
        let seen = out.clone();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            *seen.lock().unwrap() = line(info, UNIX_EPOCH + Duration::from_secs(42));
        }));
        let _ = std::panic::catch_unwind(f);
        std::panic::set_hook(previous);
        std::mem::take(&mut *out.lock().unwrap())
    }

    #[test]
    fn records_build_and_route_but_no_payload() {
        route("/tasks/:filter");
        let text = line_for(|| panic!("https://host/?token=abc"));
        assert!(text.starts_with("42 panic at panic_log.rs:"), "{text}");
        for field in [
            "version=",
            "commit=",
            "os=",
            "arch=",
            "route=/tasks/:filter",
        ] {
            assert!(text.contains(field), "{text}");
        }
        assert!(!text.contains("token"));
        let title = "private title";
        assert!(!line_for(|| panic!("{title}")).contains(title));
    }

    #[test]
    fn appends_and_creates_the_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("logs");
        for i in 0..25 {
            append(&dir, &format!("{i}\n")).unwrap();
        }
        let log = fs::read_to_string(log_file(&dir)).unwrap();
        assert_eq!(log.lines().count(), 20);
        assert!(log.starts_with("5\n") && log.ends_with("24\n"));
        fs::remove_file(log_file(&dir)).unwrap();
        append(&dir, "one\n").unwrap();
        append(&dir, "two\n").unwrap();
        assert_eq!(fs::read_to_string(log_file(&dir)).unwrap(), "one\ntwo\n");
    }

    #[test]
    fn reports_a_dir_it_cannot_create() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("file");
        fs::write(&file, "").unwrap();
        assert!(append(&file.join("logs"), "x").is_err());
    }

    #[test]
    fn the_installed_hook_writes_the_log_and_keeps_the_previous_hook() {
        let _turn = HOOK.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let ran = Arc::new(Mutex::new(false));
        let flag = ran.clone();
        let original = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |_| *flag.lock().unwrap() = true));
        install(tmp.path().to_path_buf());
        let _ = std::panic::catch_unwind(|| panic!("from the app"));
        std::panic::set_hook(original);

        let log = fs::read_to_string(log_file(tmp.path())).unwrap();
        assert!(log.contains("panic at "), "{log}");
        assert!(!log.contains("from the app"), "{log}");
        assert!(*ran.lock().unwrap());
    }
}
