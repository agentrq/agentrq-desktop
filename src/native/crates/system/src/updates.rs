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
    sync::Mutex,
    time::Duration,
};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, String>;
const CONFIG: &str = include_str!("../../../bundle/tauri.conf.json");
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

/// Update policy for this installation.
#[derive(Clone, Copy, Default)]
pub struct Settings {
    /// Whether the installed package can replace itself.
    pub enabled: bool,
}
impl gpui::Global for Settings {}
/// Feed entry for a newer version on this platform.
pub struct Available {
    /// Version expected in the signed package metadata.
    pub version: Version,
    url: String,
    signature: String,
}
/// Temporary download whose signature and version were checked.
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
/// The AppImage this process runs from. `APPIMAGE` alone is not proof: a
/// program started by another AppImage inherits that one's, and an update
/// would be written over it.
#[cfg(any(test, target_os = "linux"))]
fn own_appimage(
    image: Option<std::ffi::OsString>,
    mount: Option<std::ffi::OsString>,
    exe: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let mount = std::path::PathBuf::from(mount?);
    let inside = mount.is_absolute() && mount.parent().is_some() && exe.starts_with(&mount);
    image.filter(|_| inside).map(Into::into)
}
#[cfg(target_os = "linux")]
pub(crate) fn appimage() -> Option<std::path::PathBuf> {
    own_appimage(
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
        &std::env::current_exe().ok()?,
    )
}
/// The version signed with the package must be the one the feed announced, or
/// an older release could be offered under a newer number. The comment is
/// covered by the signature, so it is read only after that was checked.
fn signed_for(comment: &str, version: &Version) -> Result<()> {
    comment
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"))
        .and_then(|signed| Version::parse(signed).ok())
        .filter(|signed| signed == version)
        .map(|_| ())
        .ok_or_else(|| "The update was not signed for this version".into())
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
    let url = text(&record["url"])?;
    let release =
        format!("https://github.com/agentrq/agentrq-desktop/releases/download/v{version}");
    let file = format!("{version}-{cpu}.{suffix}");
    if url != format!("{release}/AgentRQ-{file}")
        && url != format!("{release}/AgentRQ-Tauri-{file}")
    {
        return Err("Unexpected release asset".into());
    }
    Ok(Some(Available {
        version,
        url: url.to_owned(),
        signature: text(&record["signature"])?.to_owned(),
    }))
}
/// Linux updates replace an AppImage. A .deb is its package manager's.
fn packaged() -> bool {
    #[cfg(target_os = "linux")]
    return appimage().is_some();
    #[cfg(not(target_os = "linux"))]
    true
}
impl Settings {
    /// Determine whether to enable updates outside demo and preview builds.
    pub fn installed(demo: bool) -> Self {
        Self {
            enabled: cfg!(feature = "distribution")
                && !cfg!(feature = "preview")
                && !demo
                && packaged(),
        }
    }

    /// Check the configured feeds for a newer compatible release.
    ///
    /// # Errors
    /// Fails when disabled or when no feed returns usable metadata.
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
    /// Stream the package to a private file and report progress.
    ///
    /// # Errors
    /// Fails on network or file errors, excessive size, or invalid signatures or versions.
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
                bytes: total,
                percent: len
                    .filter(|v| *v > 0)
                    .map(|v| 100. * total as f64 / v as f64),
            });
        }
        verifier.finalize().map_err(err)?;
        signed_for(sig.trusted_comment(), &self.version)?;
        file.as_file().sync_all().map_err(err)?;
        report(UpdaterEvent::Downloaded {
            version: Some(self.version.to_string()),
        });
        Ok(Verified(file))
    }
}
impl Verified {
    /// Install the verified package and request a relaunch.
    ///
    /// # Errors
    /// Fails if the target is unavailable or replacement, installation or restart fails.
    pub fn install(self) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            let image = appimage().ok_or("Requires a packaged AppImage")?;
            crate::graphics::check()?;
            replace(self.0, &image)?;
            relaunching()?;
            std::process::Command::new(image).spawn().map_err(err)?;
        }
        #[cfg(windows)]
        {
            let path = self.0.into_temp_path().keep().map_err(err)?;
            relaunching()?;
            // What the installed app passes: no wizard, and start again after.
            std::process::Command::new(path)
                .args(["/P", "/R", "/UPDATE"])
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
            let temp = tempfile::tempdir_in(app.parent().ok_or("No install directory")?)
                .map_err(bundle_error)?;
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
            fs::rename(app, &backup).map_err(bundle_error)?;
            if let Err(e) = fs::rename(bundle, app) {
                fs::rename(&backup, app).map_err(err)?;
                return Err(bundle_error(e));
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
#[cfg(any(target_os = "macos", test))]
fn bundle_error(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        "You need permission to replace AgentRQ in Applications. Quit AgentRQ and ask an administrator to install the latest AgentRQ DMG in /Applications, then reopen the app.".into()
    } else {
        err(error)
    }
}

/// Only this process can offer a verified download. Keep the package and
/// installer on the updater task while the user decides in the window.
#[derive(Clone)]
pub enum Notice {
    /// Send the user’s decision to the waiting update task.
    Offer(async_channel::Sender<bool>),
    /// Status text and optional download percentage for the window.
    Progress { label: String, percent: Option<u8> },
}
impl gpui::Global for Notice {}

fn progress(event: UpdaterEvent) -> Notice {
    let (label, percent) = match event {
        UpdaterEvent::DownloadProgress {
            percent: Some(p), ..
        } => {
            let percent = p.clamp(0., 100.) as u8;
            (format!("Downloading update {percent}%"), Some(percent))
        }
        UpdaterEvent::DownloadProgress { bytes, .. } => (
            format!("Downloading update {:.1} MiB", bytes as f64 / 1048576.),
            None,
        ),
        UpdaterEvent::Downloaded { .. } => ("Installing update…".into(), None),
        _ => ("Downloading update…".into(), None),
    };
    Notice::Progress { label, percent }
}

#[cfg(test)]
fn progress_title(event: UpdaterEvent) -> String {
    let Notice::Progress { label, .. } = progress(event) else {
        unreachable!()
    };
    label
}

#[test]
fn update_feedback() {
    assert!(bundle_error(std::io::ErrorKind::PermissionDenied.into()).contains("administrator"));
    assert_eq!(
        bundle_error(std::io::Error::other("disk full")),
        "disk full"
    );
    for (percent, suffix) in [(Some(57.), "57%"), (Some(110.), "100%"), (None, "1.5 MiB")] {
        assert!(
            progress_title(UpdaterEvent::DownloadProgress {
                percent,
                bytes: 1572864
            })
            .ends_with(suffix)
        );
    }
    assert!(progress_title(UpdaterEvent::Downloaded { version: None }).contains("Installing"));
    assert!(progress_title(UpdaterEvent::Checking).contains("Downloading"));
    assert!(matches!(
        progress(UpdaterEvent::DownloadProgress {
            bytes: 1,
            percent: Some(110.)
        }),
        Notice::Progress {
            percent: Some(100),
            ..
        }
    ));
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
    let parent = target.parent().ok_or("Invalid AppImage path")?;
    let mut staged = NamedTempFile::new_in(parent).map_err(err)?;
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
/// The last version a timer asked about.
static ASKED: Mutex<Option<Version>> = Mutex::new(None);

/// A timer asks once about each version, so Cancel is not undone a quarter of
/// an hour later. Check for Updates always asks.
fn ask(asked: &mut Option<Version>, version: &Version, automatic: bool) -> bool {
    if asked.as_ref() == Some(version) {
        return !automatic;
    }
    *asked = Some(version.clone());
    true
}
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
                let offer = {
                    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
                    ask(&mut asked, &package.version, automatic)
                };
                if !offer {
                    return Ok("");
                }
                quiet = false;
                let (decision, answer) = async_channel::bounded(1);
                cx.update(|w, cx| {
                    cx.set_global(Notice::Offer(decision));
                    w.refresh();
                })
                .map_err(err)?;
                // A closed window cancels the offer. After acceptance the installer
                // runs to completion even if the window stops receiving progress.
                if !answer.recv().await.unwrap_or(false) {
                    let _ = cx.update(|w, cx| {
                        cx.remove_global::<Notice>();
                        w.refresh();
                    });
                    return Ok("");
                }
                // Retain only the latest sample if painting falls behind the download.
                let (tx, rx) = async_channel::bounded(1);
                let _ = cx.update(|w, cx| {
                    cx.set_global(progress(UpdaterEvent::Checking));
                    w.refresh();
                });
                let install = cx.background_executor().spawn(async move {
                    let verified = package.download(|event| {
                        // Only the latest progress matters while a receiver exists.
                        let _ = tx.force_send(event);
                    })?;
                    drop(tx);
                    verified.install()
                });
                while let Ok(event) = rx.recv().await {
                    let _ = cx.update(|w, cx| {
                        cx.set_global(progress(event));
                        w.refresh();
                    });
                }
                let result = install.await;
                let _ = cx.update(|w, cx| {
                    cx.remove_global::<Notice>();
                    w.refresh();
                });
                result?;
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
        ("linux", "linux", "x86_64", "x64.AppImage"),
        ("macos", "darwin", "aarch64", "arm64.app.tar.gz"),
        ("windows", "windows", "x86_64", "x64.exe"),
        ("macos", "darwin", "x86_64", "x64.app.tar.gz"),
    ] {
        let record = format!("{key}-{arch}");
        let release = "https://github.com/agentrq/agentrq-desktop/releases/download/v1.0.1";
        let mut feed =
            serde_json::json!({"version":"1.0.1","platforms":{&record:{"signature":"invalid"}}});
        for prefix in ["AgentRQ", "AgentRQ-Tauri"] {
            let url = format!("{release}/{prefix}-1.0.1-{asset}");
            feed["platforms"][&record]["url"] = url.clone().into();
            assert_eq!(select(&feed, &v, os, arch).unwrap().unwrap().url, url);
            for bad in [
                url.replace("github.com", "github.com.example.org"),
                url.replace("agentrq-desktop", "another"),
                url.replace("v1.0.1", "v1.0.2"),
                url.replace("-1.0.1-", "-1.0.2-"),
                url.replace(asset, &asset.replace("64", "32")),
                url.replace("AgentRQ-", "AgentRQ-Preview-"),
                format!("{url}.sig"),
                format!("{url}?redirect"),
            ] {
                feed["platforms"][&record]["url"] = bad.into();
                assert!(select(&feed, &v, os, arch).is_err());
            }
            feed["platforms"][&record]["url"] = url.into();
        }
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
#[test]
fn an_appimage_is_trusted_only_from_inside_its_mount() {
    use std::path::{Path, PathBuf};
    let root = if cfg!(windows) { r"C:\" } else { "/" };
    let at = |p: &str| Path::new(root).join(p);
    let mount = at("tmp/.mount_a");
    let image = Some("/opt/AgentRQ.AppImage".into());
    let inside = mount.join("usr/bin/agentrq-tauri");
    let own = |image: &Option<std::ffi::OsString>, mount: &Path, exe: &Path| {
        own_appimage(image.clone(), Some(mount.into()), exe)
    };
    assert_eq!(
        own(&image, &mount, &inside),
        Some(PathBuf::from("/opt/AgentRQ.AppImage"))
    );
    // Another program's AppImage, inherited by an installed package.
    assert_eq!(own(&image, &mount, &at("usr/bin/agentrq-tauri")), None);
    assert_eq!(own(&image, Path::new(root), &inside), None);
    assert_eq!(own(&image, Path::new(""), &inside), None);
    assert_eq!(own(&None, &mount, &inside), None);
    assert_eq!(own_appimage(image, None, &inside), None);
}
#[test]
fn a_package_signed_for_another_version_is_refused() {
    let version = Version::new(1, 2, 3);
    let comment = "timestamp:1\tfile:AgentRQ.app.tar.gz\tversion:1.2.3";
    assert!(signed_for(comment, &version).is_ok());
    for bad in [
        "timestamp:1\tfile:AgentRQ.app.tar.gz",
        "timestamp:1\tversion:1.2.2",
        "timestamp:1\tfile:version:1.2.3",
        "version:nonsense",
    ] {
        assert!(signed_for(bad, &version).is_err(), "{bad}");
    }
}
#[test]
fn a_timer_asks_once_about_a_version() {
    let mut asked = None;
    let one = Version::new(1, 0, 0);
    assert!(ask(&mut asked, &one, true));
    assert!(!ask(&mut asked, &one, true));
    assert!(ask(&mut asked, &one, false));
    assert!(ask(&mut asked, &Version::new(1, 0, 1), true));
}
/// Run by hand or in CI with a published package and its feed signature.
#[test]
#[ignore = "needs a released package"]
fn a_released_package_verifies() {
    let var = |name| std::env::var(name).unwrap();
    let key = PublicKey::decode(
        &decode(text(&config()["plugins"]["updater"]["pubkey"]).unwrap()).unwrap(),
    )
    .unwrap();
    let signature = Signature::decode(&decode(&var("UPDATE_SIGNATURE")).unwrap()).unwrap();
    let data = std::fs::read(var("UPDATE_PACKAGE")).unwrap();
    let mut verifier = key.verify_stream(&signature).unwrap();
    verifier.update(&data);
    verifier.finalize().unwrap();
    signed_for(
        signature.trusted_comment(),
        &Version::parse(&var("UPDATE_VERSION")).unwrap(),
    )
    .unwrap();
    let mut verifier = key.verify_stream(&signature).unwrap();
    verifier.update(&data[..data.len() - 1]);
    assert!(verifier.finalize().is_err());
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
