// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Only a verified package may reach a platform installer. The preview has
//! no release channel of its own, so it never enables the shared feed.
use agentrq_desktop_core::updater::UpdaterEvent;
use base64::prelude::*;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde_json::Value;
use std::{
    io::{Read, Write},
    time::Duration,
};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, String>;
const CONFIG: &str = include_str!("../../../../tauri/src-tauri/tauri.conf.json");
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Default)]
pub struct Settings {
    pub enabled: bool,
}
impl gpui::Global for Settings {}
pub struct Available {
    pub version: Version,
    url: String,
    signature: String,
}
pub struct Verified(NamedTempFile);

fn text(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Missing update metadata".into())
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn decode(raw: &str) -> Result<String> {
    String::from_utf8(BASE64_STANDARD.decode(raw.trim()).map_err(err)?).map_err(err)
}
fn config() -> Value {
    serde_json::from_str(CONFIG).expect("embedded desktop configuration")
}
fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(180))
        .user_agent("AgentRQ")
        .build()
        .map_err(err)
}
fn select(feed: &Value, current: &Version, os: &str, arch: &str) -> Result<Option<Available>> {
    let version = Version::parse(text(&feed["version"])?).map_err(err)?;
    if version.cmp_precedence(current).is_le() {
        return Ok(None);
    }
    let (platform, suffix) = match os {
        "linux" => ("linux", "AppImage"),
        "macos" => ("darwin", "app.tar.gz"),
        "windows" if arch == "x86_64" => ("windows", "exe"),
        _ => return Err("Unsupported platform".into()),
    };
    let cpu = match arch {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        _ => return Err("Unsupported architecture".into()),
    };
    let record = &feed["platforms"][format!("{platform}-{arch}")];
    let url = format!(
        "https://github.com/agentrq/agentrq-desktop/releases/download/v{version}/AgentRQ-Tauri-{version}-{cpu}.{suffix}"
    );
    if text(&record["url"])? != url {
        return Err("Unexpected release asset".into());
    }
    Ok(Some(Available {
        version,
        url,
        signature: text(&record["signature"])?.to_owned(),
    }))
}
impl Settings {
    pub fn installed(demo: bool) -> Self {
        Self {
            enabled: cfg!(feature = "distribution")
                && !cfg!(feature = "preview")
                && !demo
                && (!cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_some()),
        }
    }

    pub fn check(self, current: &Version) -> Result<Option<Available>> {
        if !self.enabled {
            return Err("Updates disabled".into());
        }
        let http = client()?;
        let config = config();
        let mut last = "No update feed".to_owned();
        for endpoint in config["plugins"]["updater"]["endpoints"]
            .as_array()
            .ok_or("Missing feed")?
        {
            let fetch = || {
                let mut data = vec![];
                http.get(text(endpoint)?)
                    .send()
                    .and_then(|r| r.error_for_status())
                    .map_err(err)?
                    .take(1024 * 1024)
                    .read_to_end(&mut data)
                    .map_err(err)?;
                let feed = serde_json::from_slice(&data).map_err(err)?;
                select(&feed, current, std::env::consts::OS, std::env::consts::ARCH)
            };
            match fetch() {
                Ok(v) => return Ok(v),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}
impl Available {
    pub fn download(self, mut report: impl FnMut(UpdaterEvent)) -> Result<Verified> {
        let key = PublicKey::decode(&decode(text(&config()["plugins"]["updater"]["pubkey"])?)?)
            .map_err(err)?;
        let sig = Signature::decode(&decode(&self.signature)?).map_err(err)?;
        let mut response = client()?
            .get(&self.url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(err)?;
        let len = response.content_length();
        let mut file = tempfile::Builder::new()
            .suffix(if cfg!(windows) { ".exe" } else { ".update" })
            .tempfile()
            .map_err(err)?;
        let mut verifier = key.verify_stream(&sig).map_err(err)?;
        let mut buf = [0; 65536];
        let mut total = 0;
        loop {
            let n = response.read(&mut buf).map_err(err)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > MAX_PACKAGE {
                return Err("Update is too large".into());
            }
            file.write_all(&buf[..n]).map_err(err)?;
            verifier.update(&buf[..n]);
            report(UpdaterEvent::DownloadProgress {
                percent: len
                    .filter(|v| *v > 0)
                    .map(|v| 100. * total as f64 / v as f64),
            });
        }
        verifier.finalize().map_err(err)?;
        file.as_file().sync_all().map_err(err)?;
        report(UpdaterEvent::Downloaded {
            version: Some(self.version.to_string()),
        });
        Ok(Verified(file))
    }
}
impl Verified {
    pub fn install(self) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            let image = std::env::var_os("APPIMAGE")
                .map(std::path::PathBuf::from)
                .ok_or("Requires a packaged AppImage")?;
            replace(self.0, &image)?;
            relaunching()?;
            std::process::Command::new(image).spawn().map_err(err)?;
        }
        #[cfg(windows)]
        {
            let path = self.0.into_temp_path().keep().map_err(err)?;
            relaunching()?;
            std::process::Command::new(path)
                .arg("/UPDATE")
                .spawn()
                .map_err(err)?;
        }
        #[cfg(target_os = "macos")]
        {
            use std::{fs, process::Command};
            let exe = std::env::current_exe().map_err(err)?;
            let app = exe
                .ancestors()
                .find(|p| p.extension().is_some_and(|e| e == "app"))
                .ok_or("Requires an application bundle")?;
            let temp =
                tempfile::tempdir_in(app.parent().ok_or("No install directory")?).map_err(err)?;
            if !Command::new("/usr/bin/tar")
                .arg("-xzf")
                .arg(self.0.path())
                .arg("-C")
                .arg(temp.path())
                .status()
                .map_err(err)?
                .success()
            {
                return Err("Could not extract update".into());
            }
            let bundle = fs::read_dir(temp.path())
                .map_err(err)?
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.extension().is_some_and(|e| e == "app") && p.join("Contents/MacOS").is_dir()
                })
                .ok_or("Missing application bundle")?;
            let backup = temp.path().join("old");
            fs::rename(app, &backup).map_err(err)?;
            if let Err(e) = fs::rename(bundle, app) {
                fs::rename(&backup, app).map_err(err)?;
                return Err(err(e));
            }
            relaunching()?;
            Command::new("/usr/bin/open")
                .arg("-n")
                .arg(app)
                .spawn()
                .map_err(err)?;
        }
        Ok(())
    }
}
fn relaunching() -> Result<()> {
    crate::instance::relaunching(&crate::directory().map_err(err)?).map_err(err)
}
#[cfg(target_os = "linux")]
fn replace(file: NamedTempFile, target: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if !target.is_absolute() || target.is_symlink() || !target.is_file() {
        return Err("Invalid AppImage path".into());
    }
    let mut staged = NamedTempFile::new_in(target.parent().unwrap()).map_err(err)?;
    std::io::copy(
        &mut std::fs::File::open(file.path()).map_err(err)?,
        &mut staged,
    )
    .map_err(err)?;
    staged
        .as_file()
        .set_permissions(std::fs::Permissions::from_mode(0o755))
        .map_err(err)?;
    staged.as_file().sync_all().map_err(err)?;
    staged.persist(target).map_err(err)?;
    Ok(())
}

pub(crate) fn prompt(window: &mut gpui::Window, cx: &mut gpui::App) {
    check(window, cx, false);
}

pub(crate) fn schedule(window: &mut gpui::Window, cx: &mut gpui::App) {
    if !cx.try_global::<Settings>().is_some_and(|s| s.enabled) {
        return;
    }
    window
        .spawn(cx, async move |cx| {
            while cx.update(|w, cx| check(w, cx, true)).is_ok() {
                cx.background_executor()
                    .timer(Duration::from_secs(15 * 60))
                    .await;
            }
        })
        .detach();
}

static IN_PROGRESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct Check;
impl Drop for Check {
    fn drop(&mut self) {
        IN_PROGRESS.store(false, std::sync::atomic::Ordering::Release);
    }
}

fn check(window: &mut gpui::Window, cx: &mut gpui::App, automatic: bool) {
    let settings = cx.try_global::<Settings>().copied().unwrap_or_default();
    if !settings.enabled || IN_PROGRESS.swap(true, std::sync::atomic::Ordering::Acquire) {
        return;
    }
    let guard = Check;
    window
        .spawn(cx, async move |cx| {
            let _guard = guard;
            let mut quiet = automatic;
            let result = async {
                let package = cx
                    .background_executor()
                    .spawn(async move {
                        settings.check(&Version::parse(env!("CARGO_PKG_VERSION")).map_err(err)?)
                    })
                    .await?;
                let Some(package) = package else {
                    return Ok::<_, String>("AgentRQ is up to date");
                };
                quiet = false;
                let question = format!("Download and install AgentRQ {}?", package.version);
                let answer = cx
                    .update(|w, cx| {
                        w.prompt(
                            gpui::PromptLevel::Info,
                            &question,
                            None,
                            &["Install", "Cancel"],
                            cx,
                        )
                    })
                    .map_err(err)?;
                if answer.await.map_err(err)? != 0 {
                    return Ok("");
                }
                cx.background_executor()
                    .spawn(async move { package.download(|_| {})?.install() })
                    .await?;
                let _ = cx.update(|_, cx| cx.quit());
                Ok("")
            }
            .await;
            let message = result
                .map(str::to_owned)
                .unwrap_or_else(|e| format!("Update failed. {e}"));
            if !quiet && !message.is_empty() {
                let _ = cx
                    .update(|w, cx| w.prompt(gpui::PromptLevel::Info, &message, None, &["OK"], cx));
            }
        })
        .detach();
}

#[test]
fn disabled_and_targets() {
    let v = Version::new(1, 0, 0);
    assert!(!Settings::installed(true).enabled);
    if cfg!(feature = "preview") || !cfg!(feature = "distribution") {
        assert!(!Settings::installed(false).enabled);
    }
    assert!(Settings::default().check(&v).is_err());
    assert!(
        PublicKey::decode(
            &decode(text(&config()["plugins"]["updater"]["pubkey"]).unwrap()).unwrap()
        )
        .is_ok()
    );
    for (os, key, arch, asset) in [
        ("linux", "linux", "aarch64", "arm64.AppImage"),
        ("windows", "windows", "x86_64", "x64.exe"),
        ("macos", "darwin", "x86_64", "x64.app.tar.gz"),
    ] {
        let mut feed = serde_json::json!({"version":"1.0.1","platforms":{format!("{key}-{arch}"):{"signature":"invalid","url":format!("https://github.com/agentrq/agentrq-desktop/releases/download/v1.0.1/AgentRQ-Tauri-1.0.1-{asset}")}}});
        assert!(
            select(&feed, &v, os, arch)
                .unwrap()
                .unwrap()
                .download(|_| {})
                .is_err()
        );
        assert!(
            select(&feed, &Version::new(1, 0, 1), os, arch)
                .unwrap()
                .is_none()
        );
        feed["version"] = "1.0.2".into();
        assert!(select(&feed, &v, os, arch).is_err());
    }
}
#[cfg(target_os = "linux")]
#[test]
fn atomic_install() {
    let target = NamedTempFile::new().unwrap();
    let mut src = NamedTempFile::new().unwrap();
    src.write_all(b"new").unwrap();
    replace(src, target.path()).unwrap();
    assert_eq!(std::fs::read(target.path()).unwrap(), b"new");
}
