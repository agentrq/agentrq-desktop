// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Report both launch errors and unsuccessful exits to the owning window.
use super::{Event, Events};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    File(PathBuf),
    Reveal(PathBuf),
    Url(String),
}

pub fn url(cx: &gpui::App, url: &str) {
    if cx.is_test() {
        // Keep GPUI's recording platform for simulated clicks.
        cx.open_url(url);
    } else {
        Target::Url(url.to_owned()).launch(cx);
    }
}

pub fn reveal(cx: &gpui::App, path: &Path) {
    Target::Reveal(path.to_owned()).launch(cx);
}

impl Target {
    pub(crate) fn launch(self, cx: &gpui::App) {
        self.start(cx.global::<Events>(), |target| {
            target.valid() && open(target)
        });
    }

    // A remote address must never turn into an option or a local program.
    fn valid(&self) -> bool {
        match self {
            Self::Url(value) => reqwest::Url::parse(value)
                .is_ok_and(|url| matches!(url.scheme(), "https" | "http" | "mailto")),
            Self::File(path) => path.is_file(),
            Self::Reveal(path) => path.exists(),
        }
    }

    fn start(self, events: &Events, run: impl FnOnce(&Self) -> bool + Send + 'static) {
        // xdg-open may live as long as the viewer. Don't occupy the UI
        // thread or a slot in the shared executor while waiting for it.
        let sender = events.clone();
        let target = self.clone();
        if std::thread::Builder::new()
            .name("system-open".into())
            .spawn(move || {
                if !run(&target) {
                    sender.send(Event::OpenFailed(target));
                }
            })
            .is_err()
        {
            events.send(Event::OpenFailed(self));
        }
    }

    fn value(&self) -> &std::ffi::OsStr {
        match self {
            Self::File(path) | Self::Reveal(path) => path.as_os_str(),
            Self::Url(url) => url.as_ref(),
        }
    }
}

#[cfg(not(windows))]
fn run(command: &mut std::process::Command) -> bool {
    use std::process::Stdio;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(target_os = "linux")]
fn open(target: &Target) -> bool {
    linux_open(target, run)
}

#[cfg(target_os = "linux")]
fn linux_open(target: &Target, mut run: impl FnMut(&mut std::process::Command) -> bool) -> bool {
    use std::process::Command;
    let mut cmd = Command::new("xdg-open");
    if let Target::Reveal(path) = target {
        if let Ok(uri) = reqwest::Url::from_file_path(path)
            && run(Command::new("dbus-send").args([
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.FileManager1",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &format!("array:string:{}", uri.as_str().replace(',', "%2C")),
                "string:",
            ]))
        {
            return true;
        }
        // A desktop without FileManager1 can still open the directory.
        return run(cmd.arg(if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        }));
    }
    run(cmd.arg(target.value()))
}

#[cfg(target_os = "macos")]
fn open(target: &Target) -> bool {
    let mut cmd = std::process::Command::new("/usr/bin/open");
    if matches!(target, Target::Reveal(_)) {
        cmd.arg("-R");
    }
    run(cmd.arg("--").arg(target.value()))
}

#[cfg(windows)]
fn open(target: &Target) -> bool {
    use std::{
        ffi::c_void,
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: *mut c_void,
            operation: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
        fn SHParseDisplayName(
            name: *const u16,
            context: *mut c_void,
            item: *mut *mut c_void,
            attrs: u32,
            out: *mut u32,
        ) -> i32;
        fn SHOpenFolderAndSelectItems(
            item: *const c_void,
            count: u32,
            children: *const *const c_void,
            flags: u32,
        ) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoTaskMemFree(ptr: *mut c_void);
    }
    let mut value: Vec<_> = target.value().encode_wide().collect();
    if value.contains(&0) {
        return false;
    }
    value.push(0);
    // SAFETY: a fresh STA on the opener thread. The terminated string
    // outlives both calls and the shell-allocated PIDL is freed once.
    unsafe {
        if CoInitializeEx(null_mut(), 2) < 0 {
            return false;
        }
        let ok = if matches!(target, Target::Reveal(_)) {
            let mut item = null_mut();
            if SHParseDisplayName(value.as_ptr(), null_mut(), &mut item, 0, null_mut()) < 0 {
                false
            } else {
                let shown = SHOpenFolderAndSelectItems(item, 0, null(), 0) >= 0;
                CoTaskMemFree(item);
                shown
            }
        } else {
            ShellExecuteW(null_mut(), null(), value.as_ptr(), null(), null(), 1) > 32
        };
        CoUninitialize();
        ok
    }
}

#[test]
fn waits_off_thread_and_preserves_the_original_target_only_on_failure() {
    for target in [
        Target::File("a file.txt".into()),
        Target::Reveal("a folder/file".into()),
        Target::Url("https://example.org/?one=1&two=2".into()),
    ] {
        for ok in [true, false] {
            let (events, inbox) = super::channel();
            let (tx, rx) = std::sync::mpsc::channel();
            target.clone().start(&events, move |_| {
                rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
                ok
            });
            assert!(inbox.receiver.is_empty());
            tx.send(()).unwrap();
            drop(events);
            assert_eq!(
                inbox.receiver.recv_blocking().ok(),
                (!ok).then(|| Event::OpenFailed(target.clone()))
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn checks_exit_status_and_missing_opener() {
    use std::process::Command;
    assert!(run(&mut Command::new("/usr/bin/true")));
    assert!(!run(&mut Command::new("/usr/bin/false")));
    assert!(!run(&mut Command::new("/no/such/opener")));
}

#[test]
fn files_and_addresses_are_distinct() {
    for link in [
        "https://example.org/",
        "http://localhost:8080",
        "mailto:help@example.org",
    ] {
        assert!(Target::Url(link.into()).valid());
    }
    for link in ["--help", "file:///app", "run.exe", ""] {
        assert!(!Target::Url(link.into()).valid());
    }
    let dir = tempfile::tempdir().unwrap();
    assert!(Target::Reveal(dir.path().into()).valid());
    assert!(!Target::File(dir.path().into()).valid());
    let file = dir.path().join("licences.txt");
    assert!(!Target::File(file.clone()).valid());
    std::fs::write(&file, "").unwrap();
    assert!(Target::File(file).valid());
}

#[test]
#[cfg(target_os = "linux")]
fn linux_passes_one_argument_and_reveals_without_opening_the_file() {
    let path = PathBuf::from("/some folder/a,b & c");
    for target in [
        Target::File(path.clone()),
        Target::Url("https://example.org/?q=1&x=2".into()),
    ] {
        assert!(!linux_open(&target, |cmd| {
            assert_eq!(cmd.get_program(), "xdg-open");
            assert!(cmd.get_args().eq([target.value()]));
            false
        }));
    }
    for supported in [true, false] {
        let mut calls = 0;
        assert!(linux_open(&Target::Reveal(path.clone()), |cmd| {
            calls += 1;
            if calls == 1 {
                assert_eq!(cmd.get_program(), "dbus-send");
                assert!(
                    cmd.get_args()
                        .any(|a| a == "array:string:file:///some%20folder/a%2Cb%20&%20c")
                );
                supported
            } else {
                assert!(cmd.get_args().eq(["/some folder"]));
                true
            }
        }));
        assert_eq!(calls, if supported { 1 } else { 2 });
    }
}

#[gpui::test]
fn missing_targets_reach_the_window_inbox(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.txt");
    let (events, inbox) = super::channel();
    cx.update(|cx| {
        cx.set_global(events);
        reveal(cx, &missing);
        cx.remove_global::<Events>();
    });
    assert_eq!(
        inbox.receiver.recv_blocking().unwrap(),
        Event::OpenFailed(Target::Reveal(missing))
    );
}
