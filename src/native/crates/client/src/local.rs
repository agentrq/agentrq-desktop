// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Profile-local data. Call from a worker with a **native-only** root.
//! Migration reads a closed profile's database on a disposable copy. It
//! keeps an untouched backup and never opens the source in a database engine.
use crate::server_config::{self, CONFIG_FILENAME};
use crate::{
    api::{Error, Result},
    routes::AuthenticatedUser,
    session::digest,
    vault::write_private,
};
pub use agentrq_desktop_core::{
    attachment_store::{
        AttachmentStore, DiskFs, MAX_ATTACHMENT_BYTES, StoredAttachment, WriteOptions,
    },
    window_view::{ZoomDirection, next_zoom},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

const VERSION: u32 = 1;
/// The folder, under the native root, of the task pages' store.
pub const PAGES: &str = "workspace-pages";
/// Everything [Local] keeps for one profile under `root`: drafts, queued
/// messages, cached tasks and attachments. Removing the profile deletes it.
pub(crate) fn profile_dirs(root: &Path, profile: &str) -> [PathBuf; 2] {
    [root.to_owned(), root.join(PAGES)].map(|root| root.join("local").join(profile))
}
/// The names a person's stores are kept under: their own, and the account's
/// they are on, empty for their own.
pub fn person(user: &AuthenticatedUser) -> (&str, &str) {
    let owner = user.cache_key.as_deref().filter(|id| !id.is_empty());
    (
        owner.or(user.id.as_deref()).unwrap_or_default(),
        user.additional
            .get("accountId")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )
}
/// Whose a store is, kept in it: the name of its folder is only a digest.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Scope {
    server: String,
    owner: String,
    account: String,
}
const SCOPE: &str = "scope.json";
const STATE: &str = "state.json";
/// Where the device's own settings wait for whoever signs in next.
fn device_file(mine: &Path, server: &str) -> PathBuf {
    mine.join(format!("device-{}.json", digest(server)))
}
fn read_settings(path: &Path) -> Result<Option<Settings>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
/// The stores in a profile's folder, each with its scope where it has one.
fn stores(mine: &Path) -> Result<Vec<(PathBuf, Option<Scope>)>> {
    let entries = match fs::read_dir(mine) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut found = vec![];
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            let scope = fs::read(entry.path().join(SCOPE))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            found.push((entry.path(), scope));
        }
    }
    Ok(found)
}
/// Delete these stores, and keep what of their settings is the device's. One
/// that cannot be deleted does not keep the others: the first error is given
/// once all were tried.
fn forget(mine: &Path, server: &str, gone: Vec<PathBuf>) -> Result<()> {
    let latest = gone
        .iter()
        .filter_map(|dir| {
            let path = dir.join(STATE);
            let at = path.metadata().and_then(|m| m.modified()).ok()?;
            let state = read_settings(&path).ok()??;
            (state.version == VERSION).then_some((at, state))
        })
        .max_by_key(|(at, _)| *at);
    let mut result = match latest {
        Some((_, state)) => serde_json::to_vec(&state.device())
            .map_err(Error::from)
            .and_then(|json| Ok(write_private(&device_file(mine, server), &json)?)),
        None => Ok(()),
    };
    for dir in gone {
        if let Err(e) = fs::remove_dir_all(dir)
            && e.kind() != io::ErrorKind::NotFound
        {
            result = result.and(Err(e.into()));
        }
    }
    result
}
/// On expiry discard cached task pages across accounts, keeping preferences
/// and leaving the separate drafts and outbox stores untouched.
pub fn forget_pages(root: &Path, profile: &str, server: &str) -> Result<()> {
    if !crate::profiles::is_valid_profile_id(profile) {
        return Err(Error::Invalid("missing owner or profile"));
    }
    let mine = root.join(PAGES).join("local").join(profile);
    let mut result = Ok(());
    for (dir, scope) in stores(&mine)? {
        if scope.is_some_and(|s| s.server != server) {
            continue;
        }
        let path = dir.join(STATE);
        result = result.and(read_settings(&path).and_then(|settings| {
            if let Some(mut state) = settings {
                let before = state.preferences.len();
                state.preferences.retain(|key, _| !key.starts_with("task:"));
                if state.preferences.len() != before {
                    write_private(&path, &serde_json::to_vec(&state)?)?;
                }
            }
            Ok(())
        }));
    }
    result
}
/// Somebody signed out of this profile: delete what is theirs, on each of
/// their accounts, also what was not sent. What was kept on another server
/// stays. Call once nothing writes to their stores any more.
pub fn forget_person(root: &Path, profile: &str, server: &str) -> Result<()> {
    forget_where(root, profile, server, |scope| {
        // One from before stores had a scope is theirs as far as anyone knows.
        scope.is_none_or(|s| s.server == server)
    })
}
/// `owner` signed in to this profile: delete what somebody else left here,
/// who may never have signed out. Call before opening their own stores.
pub fn forget_others(root: &Path, profile: &str, server: &str, owner: &str) -> Result<()> {
    forget_where(root, profile, server, |scope| {
        scope.is_some_and(|s| s.server == server && s.owner != owner)
    })
}
fn forget_where(
    root: &Path,
    profile: &str,
    server: &str,
    gone: impl Fn(Option<&Scope>) -> bool,
) -> Result<()> {
    if !crate::profiles::is_valid_profile_id(profile) {
        return Err(Error::Invalid("missing owner or profile"));
    }
    let mut result = Ok(());
    for mine in profile_dirs(root, profile) {
        let done = stores(&mine).and_then(|all| {
            let all = all.into_iter().filter(|(_, scope)| gone(scope.as_ref()));
            forget(&mine, server, all.map(|(dir, _)| dir).collect())
        });
        result = result.and(done);
    }
    result
}
/// Saved task layout for this account.
#[derive(Default, Serialize, Deserialize, Debug, PartialEq)]
pub enum View {
    #[default]
    List,
    Board,
}
/// Versioned local state, including drafts and messages awaiting delivery.
#[derive(Serialize, Deserialize, Debug)]
pub struct Settings {
    pub version: u32,
    pub zoom: u32,
    pub view: View,
    pub folded: BTreeSet<String>,
    pub drafts: BTreeMap<String, String>,
    /// Keys are workspace:task. Preserve client keys, attachments and delivery flags.
    pub queues: BTreeMap<String, Vec<Value>>,
    pub preferences: BTreeMap<String, String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            zoom: 100,
            view: View::List,
            folded: Default::default(),
            drafts: Default::default(),
            queues: Default::default(),
            preferences: Default::default(),
        }
    }
}

/// Whether a preference is the device's, and so stays when its person goes, as
/// the browser's own keys do on the web. Any other is the person's.
fn is_device_preference(key: &str) -> bool {
    matches!(key, "side-panel" | "toolsShown" | "cache" | "retention")
        || ["cache:", "retention:", "alerts:"]
            .iter()
            .any(|p| key.starts_with(p))
        || is_legacy_preference(key, false)
}

fn is_legacy_preference(key: &str, mine: bool) -> bool {
    match key {
        "theme"
        | "agentrq:pano-chat-width"
        | "agentrq:pano-enlarged"
        | "agentrq.toolActivity.shown"
        | "request_fullscreen" => true,
        "agentrq.toastSilence"
        | "agentrq:lastLaunch"
        | "agentrq:lastAcpGateway"
        | "agentrq:tasksFoldedSections" => mine,
        _ if key.starts_with("local_cache_") || key.starts_with("stt_lang_") => true,
        _ => mine && (key.starts_with("auto_title_") || key.starts_with("agentrq.cardPins.")),
    }
}

impl Settings {
    fn from_legacy(values: Values, mine: bool) -> Result<Self> {
        let mut state = Self::default();
        for (k, v) in values {
            match k.as_str() {
                "agentrq:tasks:view" if v == "kanban" => state.view = View::Board,
                "agentrq:sidebarCollapsedForks" if mine => state.folded = serde_json::from_str(&v)?,
                "agentrq:zoom" => state.zoom = v.parse().unwrap_or(100),
                _ if is_legacy_preference(&k, mine) => {
                    state.preferences.insert(k, v);
                }
                _ if mine => {
                    if let Some(task) = k.strip_prefix("agentrq:queued:") {
                        state.queues.insert(task.into(), serde_json::from_str(&v)?);
                    } else if let Some(task) = k.strip_prefix("agentrq:draft:") {
                        state.drafts.insert(task.into(), v);
                    }
                }
                _ => {}
            }
        }
        Ok(state)
    }

    /// What of these settings is the device's and not the person's.
    fn device(mut self) -> Self {
        self.preferences.retain(|key, _| is_device_preference(key));
        // The side panel's width is the device's; the page open in it is not.
        if let Some(panel) = self.preferences.get_mut("side-panel") {
            let mut value = serde_json::from_str::<Value>(panel).unwrap_or_default();
            if let Some(value) = value.as_object_mut() {
                value.remove("page");
            }
            *panel = value.to_string();
        }
        Self {
            zoom: self.zoom,
            view: self.view,
            preferences: self.preferences,
            ..Default::default()
        }
    }

    /// Count unsent messages scoped to this workspace and task.
    pub fn queued(&self, workspace: &str, task: &str) -> usize {
        self.queues
            .get(&format!("{workspace}:{task}"))
            .map_or(0, Vec::len)
    }
    /// Apply one zoom step within the desktop limits.
    pub fn zoom_by(&mut self, direction: ZoomDirection) {
        self.zoom = next_zoom(self.zoom, direction);
    }
}
/// Storage for one profile, server, owner and account.
pub struct Local {
    dir: PathBuf,
    scope: Scope,
    pub settings: Settings,
    cache: AttachmentStore<DiskFs>,
}
impl Local {
    /// owner is auth/user's cacheKey (or id). account is accountId, empty for default.
    pub fn open(
        root: &Path,
        profile: &str,
        server: &str,
        owner: &str,
        account: &str,
    ) -> Result<Self> {
        if owner.is_empty() || !crate::profiles::is_valid_profile_id(profile) {
            return Err(Error::Invalid("missing owner or profile"));
        }
        let scope = serde_json::to_string(&(profile, server, owner, account))?;
        let name = digest(&scope);
        let mine = root.join("local").join(profile);
        let dir = mine.join(&name);
        // A store from before they were kept by profile.
        let flat = root.join("local").join(&name);
        if !dir.try_exists()? && flat.try_exists()? {
            fs::create_dir_all(&mine)?;
            fs::rename(flat, &dir)?;
        }
        let scope = Scope {
            server: server.into(),
            owner: owner.into(),
            account: account.into(),
        };
        // One made before stores had a scope gets it now.
        if dir.try_exists()? && !dir.join(SCOPE).try_exists()? {
            write_private(&dir.join(SCOPE), &serde_json::to_vec(&scope)?)?;
        }
        let settings = match read_settings(&dir.join(STATE))? {
            Some(settings) => settings,
            // The device's own, if they cannot be read, are no reason to keep
            // somebody from their drafts.
            None => read_settings(&device_file(&mine, server))
                .ok()
                .flatten()
                .filter(|s| s.version == VERSION)
                .unwrap_or_default(),
        };
        if settings.version != VERSION {
            return Err(Error::Invalid("unknown local state version"));
        }
        let cache = AttachmentStore::new(
            dir.join("attachments")
                .to_str()
                .ok_or(Error::Invalid("invalid cache directory"))?,
            DiskFs,
        );
        Ok(Self {
            dir,
            scope,
            settings,
            cache,
        })
    }
    /// Atomically replace the local state file.
    ///
    /// # Errors
    /// Reports invalid settings, encoding errors or a failed private write.
    pub fn save(&self) -> Result<()> {
        self.write(&self.settings)
    }
    fn write(&self, s: &Settings) -> Result<()> {
        if s.version != VERSION || !(25..=500).contains(&s.zoom) {
            return Err(Error::Invalid("invalid settings"));
        }
        // First, so that there is never a state nobody is known to own.
        let scope = self.dir.join(SCOPE);
        if !scope.try_exists()? {
            write_private(&scope, &serde_json::to_vec(&self.scope)?)?;
        }
        Ok(write_private(
            &self.dir.join(STATE),
            &serde_json::to_vec(s)?,
        )?)
    }
    /// How many messages wait in the same person's other accounts. Signing out
    /// deletes those too.
    pub fn queued_elsewhere(&self) -> usize {
        let Some(mine) = self.dir.parent() else {
            return 0;
        };
        let stores = stores(mine).unwrap_or_default();
        let others = stores.iter().filter(|(dir, scope)| {
            *dir != self.dir
                && scope
                    .as_ref()
                    .is_none_or(|s| s.server == self.scope.server && s.owner == self.scope.owner)
        });
        others
            .filter_map(|(dir, _)| read_settings(&dir.join(STATE)).ok()?)
            .map(|state| state.queues.values().map(Vec::len).sum::<usize>())
            .sum()
    }
    /// Read a cached attachment and refresh its eviction timestamp.
    pub fn attachment(&self, path: &str) -> Option<StoredAttachment> {
        self.cache.read(path)
    }
    /// Store an attachment when its path and size are eligible.
    pub fn cache(&self, path: &str, body: &[u8], mime: &str, disposition: &str) -> bool {
        self.cache.write(
            path,
            body,
            WriteOptions {
                content_type: mime,
                content_disposition: disposition,
                size: Some(body.len() as u64),
            },
        )
    }
    /// Remove cached attachments without changing drafts or queues.
    pub fn clear_cache(&self) -> bool {
        self.cache.forget_all()
    }

    /// Copy the attachment tree of the same legacy profile after checking
    /// its owner during preference import. Reading the old store through
    /// AttachmentStore directly would change its LRU timestamps.
    pub fn import_attachments(&self, source: &Path) -> Result<bool> {
        let dest = self.dir.join("attachments");
        if dest.try_exists()? || !self.dir.join("owner-verified-v1").try_exists()? {
            return Ok(false);
        }
        if self.dir.canonicalize()?.starts_with(source.canonicalize()?) {
            return Err(Error::Invalid("native directory inside source"));
        }
        let staging = tempfile::Builder::new()
            .prefix("attachments-v1-")
            .tempdir_in(&self.dir)?;
        let backup = staging.path().join("backup");
        copy_attachments(source, &backup)?;
        let restored = staging.path().join("cache");
        copy_attachments(&backup, &restored)?;
        fs::rename(restored, dest)?;
        let _ = staging.keep();
        self.cache.evict();
        Ok(true)
    }

    /// First run only. Pass a partition's Local Storage/leveldb directory,
    /// its origin-specific WebKit .localstorage file, or a JSON string map.
    /// The origin filters unrelated sites in a shared partition.
    pub fn import(&mut self, source: &Path, origin: &str) -> Result<bool> {
        if self.dir.join(STATE).try_exists()? {
            return Ok(false);
        }
        let backup = backup(source, &self.dir)?;
        let scratch = tempfile::tempdir()?;
        let copy = scratch.path().join("data");
        copy_store(&backup, &copy)?;
        let values = if source.is_dir() {
            level(&copy, origin)?
        } else if source.extension().is_some_and(|e| e == "json") {
            serde_json::from_slice(&fs::read(copy)?)?
        } else {
            sqlite(&copy)?
        };
        let mine = values.get("agentrq:owner") == Some(&self.scope.owner)
            && values
                .get("agentrq:ownerAccount")
                .map_or("", String::as_str)
                == self.scope.account;
        let state = Settings::from_legacy(values, mine)?;
        if mine {
            write_private(&self.dir.join("owner-verified-v1"), b"1")?;
        }
        self.write(&state)?;
        self.settings = state;
        Ok(true)
    }
}
/// Import server selection and labels once, repairing missing identities on upgrade.
/// Browser cookies and passwords are never imported as preferences.
pub fn import_profiles(root: &Path, source: &Path) -> Result<bool> {
    let dest = root.join(CONFIG_FILENAME);
    let raw = serde_json::from_slice(&fs::read(source)?)?;
    let mut config = server_config::migrate_config(&raw);
    if dest.try_exists()? {
        // Earlier imports discarded accounts. Only fill gaps for the same
        // profile on the same server. Never restore removed profiles.
        let mut current: server_config::ServerConfig = serde_json::from_slice(&fs::read(&dest)?)?;
        let mut changed = false;
        for row in &mut current.profiles {
            if row.account.is_none()
                && !row.server_url.is_empty()
                && let Some(old) = config.profiles.iter().find(|p| {
                    p.id == row.id && p.partition == row.partition && p.server_url == row.server_url
                })
                && old.account.is_some()
            {
                row.account = old.account.clone();
                changed = true;
            }
        }
        if !changed {
            return Ok(false);
        }
        config = current;
    } else {
        for profile in &mut config.profiles {
            profile.muted_workspaces.clear();
        }
    }
    write_private(&dest, &serde_json::to_vec(&config)?)?;
    Ok(true)
}
fn backup(src: &Path, dir: &Path) -> Result<PathBuf> {
    let original = src.canonicalize()?;
    let mut ancestor = dir;
    while !ancestor.try_exists()? {
        ancestor = ancestor
            .parent()
            .ok_or(Error::Invalid("use absolute native root"))?;
    }
    if ancestor.canonicalize()?.starts_with(&original) {
        return Err(Error::Invalid("native directory inside source"));
    }
    fs::create_dir_all(dir)?;
    let tmp = tempfile::Builder::new()
        .prefix("backup-v1-")
        .tempdir_in(dir)?;
    let file = tmp.path().join("data");
    copy_store(src, &file)?;
    let _ = tmp.keep();
    Ok(file)
}
fn copy_attachments(source: &Path, dest: &Path) -> Result<()> {
    fn entries(dir: &Path) -> io::Result<Vec<fs::DirEntry>> {
        let mut entries = vec![];
        for entry in fs::read_dir(dir)? {
            let f = entry?;
            if f.file_name()
                .to_str()
                .is_some_and(|s| s.bytes().all(|b| b.is_ascii_alphanumeric()))
            {
                entries.push(f);
            }
        }
        Ok(entries)
    }
    fs::create_dir(dest)?;
    for workspace in entries(source)? {
        if !workspace.file_type()?.is_dir() {
            continue;
        }
        for task in entries(&workspace.path())? {
            if !task.file_type()?.is_dir() {
                continue;
            }
            for file in entries(&task.path())? {
                if !file.file_type()?.is_file() || file.metadata()?.len() > MAX_ATTACHMENT_BYTES {
                    continue;
                }
                let meta = file.path().with_extension("meta");
                if !meta.is_file() || meta.is_symlink() || meta.metadata()?.len() > 65536 {
                    continue;
                }
                let dir = dest.join(workspace.file_name()).join(task.file_name());
                fs::create_dir_all(&dir)?;
                let target = dir.join(file.file_name());
                fs::copy(file.path(), &target)?;
                fs::copy(meta, target.with_extension("meta"))?;
            }
        }
    }
    Ok(())
}
fn copy_store(src: &Path, dst: &Path) -> Result<()> {
    let ty = src.symlink_metadata()?.file_type();
    if ty.is_dir() {
        fs::create_dir(dst)?;
        for f in fs::read_dir(src)? {
            let f = f?;
            if f.file_type()?.is_file() {
                fs::copy(f.path(), dst.join(f.file_name()))?;
            }
        }
    } else if ty.is_file() {
        fs::copy(src, dst)?;
        let mut wal = src.as_os_str().to_owned();
        wal.push("-wal");
        if Path::new(&wal).is_file() && !Path::new(&wal).is_symlink() {
            let mut target = dst.as_os_str().to_owned();
            target.push("-wal");
            fs::copy(wal, target)?;
        }
    } else {
        return Err(Error::Invalid("not a local storage file"));
    }
    Ok(())
}
type Values = BTreeMap<String, String>;
fn utf16(bytes: &[u8]) -> Option<String> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    String::from_utf16(
        &bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect::<Vec<_>>(),
    )
    .ok()
}
fn sqlite(path: &Path) -> Result<Values> {
    use rusqlite::{Connection, types::ValueRef};
    let invalid = |_: rusqlite::Error| Error::Invalid("invalid local storage database");
    let db = Connection::open(path).map_err(invalid)?;
    let mut stmt = db
        .prepare("SELECT key,value FROM ItemTable")
        .map_err(invalid)?;
    let mut rows = stmt.query([]).map_err(invalid)?;
    let mut out = Values::new();
    while let Some(row) = rows.next().map_err(invalid)? {
        let value = match row.get_ref(1).map_err(invalid)? {
            ValueRef::Blob(bytes) => utf16(bytes),
            ValueRef::Text(bytes) => String::from_utf8(bytes.into()).ok(),
            _ => None,
        };
        if let Some(value) = value {
            out.insert(row.get(0).map_err(invalid)?, value);
        }
    }
    Ok(out)
}
fn encoded(bytes: &[u8]) -> Option<String> {
    match bytes.split_first()? {
        (0, b) => utf16(b),
        (1, b) => Some(b.iter().copied().map(char::from).collect()),
        _ => None,
    }
}
fn level(path: &Path, origin: &str) -> Result<Values> {
    use rusty_leveldb::{DB, LdbIterator, Options};
    let prefix = format!("_{origin}\0");
    let mut db = DB::open(
        path,
        Options {
            create_if_missing: false,
            ..Default::default()
        },
    )
    .map_err(|_| Error::Invalid("invalid local storage directory"))?;
    let mut iter = db
        .new_iter()
        .map_err(|_| Error::Invalid("cannot read local storage"))?;
    let mut values = Values::new();
    while let Some((key, v)) = iter.next() {
        if let Some(k) = key.strip_prefix(prefix.as_bytes()).and_then(encoded)
            && let Some(value) = encoded(&v)
        {
            values.insert(k, value);
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn open(root: &Path, owner: &str) -> Local {
        Local::open(root, "default", "http://localhost", owner, "").unwrap()
    }
    #[test]
    fn legacy_queue_keeps_unknown_delivery_fields_only_for_its_owner() {
        let queue = serde_json::json!([{"key":"c","delivered":false,"attachments":[{"id":"a"}]}]);
        let values = Values::from([
            ("agentrq:queued:w:t".into(), queue.to_string()),
            ("agentrq:draft:w:t".into(), "next".into()),
            ("agentrq:lastLaunch".into(), "old".into()),
            ("agentrq:tasksFoldedSections".into(), r#"["needs"]"#.into()),
            ("theme".into(), "dark".into()),
            ("stt_lang_x".into(), "en".into()),
        ]);
        let other = Settings::from_legacy(values.clone(), false).unwrap();
        assert!(other.queues.is_empty() && other.drafts.is_empty());
        assert!(!other.preferences.contains_key("agentrq:lastLaunch"));
        assert!(
            !other
                .preferences
                .contains_key("agentrq:tasksFoldedSections")
        );
        assert_eq!(other.preferences["theme"], "dark");
        assert_eq!(other.preferences["stt_lang_x"], "en");
        let mine = Settings::from_legacy(values, true).unwrap();
        assert_eq!(mine.preferences["agentrq:lastLaunch"], "old");
        assert_eq!(
            mine.preferences["agentrq:tasksFoldedSections"],
            r#"["needs"]"#
        );
        assert_eq!(mine.drafts["w:t"], "next");
        assert_eq!(mine.queues["w:t"], *queue.as_array().unwrap());
    }

    #[test]
    fn a_store_is_kept_under_its_profile() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut local = open(root, "me");
        local.settings.drafts.insert("w:t".into(), "kept".into());
        local.save().unwrap();
        let [dir, _] = profile_dirs(root, "default");
        assert!(local.dir.starts_with(&dir));
        // One made before the profile folders moves into its profile's.
        let flat = root.join("local").join(local.dir.file_name().unwrap());
        fs::rename(&local.dir, &flat).unwrap();
        assert_eq!(open(root, "me").settings.drafts["w:t"], "kept");
        assert!(local.dir.exists() && !flat.exists());
    }
    /// Fill a store with everything a person and a device leave in one.
    fn fill(root: &Path, profile: &str, server: &str, owner: &str, account: &str) -> PathBuf {
        let mut local = Local::open(root, profile, server, owner, account).unwrap();
        let s = &mut local.settings;
        s.zoom = 120;
        s.view = View::Board;
        s.folded.insert("w".into());
        s.drafts.insert("w:t".into(), "secret draft".into());
        s.queues
            .insert("w:t".into(), vec![serde_json::json!({"text":"secret"}); 2]);
        for (key, value) in [
            (
                "side-panel",
                r#"{"width":472.0,"page":"https://secret.test"}"#,
            ),
            ("toolsShown", "off"),
            ("cache:w", "false"),
            ("retention", "30"),
            ("stt_lang_w", "de"),
            ("theme", "dark"),
            ("accountSilence", "secret"),
            ("silence:w", "secret"),
            ("alerts:w", "false"),
            ("unknown", "secret"),
            ("task:t", r#"{"title":"secret"}"#),
        ] {
            s.preferences.insert(key.into(), value.into());
        }
        local.save().unwrap();
        assert!(local.cache(
            "/api/v1/workspaces/w/tasks/t/attachments/a",
            b"secret",
            "text/plain",
            ""
        ));
        local.dir
    }
    /// All a profile's folder holds, as one text.
    fn all(dir: &Path) -> String {
        let mut text = String::new();
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.file_type().unwrap().is_dir() {
                text += &all(&entry.path());
            } else {
                text += &String::from_utf8_lossy(&fs::read(entry.path()).unwrap());
            }
        }
        text
    }
    #[test]
    fn expiry_clears_only_pages_on_this_server_and_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let pages = root.join(PAGES);
        let mine = fill(&pages, "one", A, "me", "team");
        let other = fill(&pages, "one", B, "me", "");
        let drafts = fill(root, "one", A, "me", "");
        forget_pages(root, "one", A).unwrap();
        assert!(!all(&mine).contains("task:t"));
        assert!(all(&mine).contains("toolsShown"));
        assert!(all(&other).contains("task:t"));
        assert!(all(&drafts).contains("secret draft"));
        assert!(forget_pages(root, "../one", A).is_err());
    }
    const A: &str = "https://a.test";
    const B: &str = "https://b.test";

    #[test]
    fn signing_out_deletes_the_person_and_keeps_the_device() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let roots = [root.to_owned(), root.join(PAGES)];
        let (mut gone, mut kept) = (vec![], vec![]);
        for root in &roots {
            gone.push(fill(root, "one", A, "me", ""));
            gone.push(fill(root, "one", A, "me", "studio"));
            kept.push(fill(root, "one", B, "me", ""));
            kept.push(fill(root, "two", A, "me", ""));
            // From before stores had a scope.
            let old = fill(root, "one", A, "me", "old");
            fs::remove_file(old.join(SCOPE)).unwrap();
            gone.push(old);
        }
        let before: Vec<_> = kept.iter().map(|dir| all(dir)).collect();
        let local = Local::open(root, "one", A, "me", "").unwrap();
        assert_eq!(local.queued_elsewhere(), 4);
        forget_person(root, "one", A).unwrap();
        assert!(gone.iter().all(|dir| !dir.exists()));
        assert_eq!(kept.iter().map(|dir| all(dir)).collect::<Vec<_>>(), before);
        for root in &roots {
            forget_person(root, "one", B).unwrap();
            let [mine, _] = profile_dirs(root, "one");
            assert!(!all(&mine).contains("secret"), "{}", all(&mine));
            // The next person finds the device as it was, and nothing else.
            let next = Local::open(root, "one", A, "you", "").unwrap().settings;
            assert_eq!((next.zoom, &next.view), (120, &View::Board));
            assert!(next.folded.is_empty() && next.drafts.is_empty() && next.queues.is_empty());
            let keys: Vec<_> = next.preferences.keys().map(String::as_str).collect();
            let device = [
                "alerts:w",
                "cache:w",
                "retention",
                "side-panel",
                "stt_lang_w",
                "theme",
                "toolsShown",
            ];
            assert_eq!(keys, device);
            assert_eq!(next.preferences["side-panel"], r#"{"width":472.0}"#);
        }
        // Nothing there, and a name that is no profile's.
        forget_person(root, "three", A).unwrap();
        assert!(forget_person(root, "../one", A).is_err());
    }

    #[test]
    fn another_person_deletes_what_the_last_one_left() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let me = fill(root, "one", A, "me", "");
        let studio = fill(root, "one", A, "me", "studio");
        let elsewhere = fill(root, "one", B, "me", "");
        let pages = fill(&root.join(PAGES), "one", A, "me", "");
        // The same person again, whose session the server had ended.
        forget_others(root, "one", A, "me").unwrap();
        assert!(
            [&me, &studio, &elsewhere, &pages]
                .iter()
                .all(|d| d.exists())
        );
        assert_eq!(
            Local::open(root, "one", A, "me", "")
                .unwrap()
                .settings
                .queued("w", "t"),
            2
        );
        forget_others(root, "one", A, "you").unwrap();
        assert!([&me, &studio, &pages].iter().all(|d| !d.exists()));
        assert!(elsewhere.exists());
        let you = Local::open(root, "one", A, "you", "").unwrap();
        assert_eq!(you.settings.zoom, 120);
        assert_eq!(you.queued_elsewhere(), 0);
    }

    #[test]
    fn a_damaged_store_is_forgotten_too() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let dir = fill(root, "one", A, "me", "");
        fs::write(dir.join(STATE), "secret, and no settings").unwrap();
        assert!(Local::open(root, "one", A, "me", "").is_err());
        forget_person(root, "one", A).unwrap();
        assert!(!dir.exists());
        // Nor do unreadable device settings keep anybody out.
        let [mine, _] = profile_dirs(root, "one");
        fs::write(device_file(&mine, A), "{").unwrap();
        assert_eq!(
            Local::open(root, "one", A, "me", "").unwrap().settings.zoom,
            100
        );
    }

    #[test]
    fn import_database_on_copy_and_scope_cache() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let path = root.join("app.localstorage");
        {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch("create table ItemTable(key text,value blob);")
                .unwrap();
            for (k, v) in [
                ("agentrq:owner", "me"),
                ("agentrq:tasks:view", "kanban"),
                ("agentrq:sidebarCollapsedForks", r#"["w"]"#),
                ("agentrq:queued:w:t", r#"[{"key":"k","text":"é"}]"#),
            ] {
                let bytes: Vec<u8> = v.encode_utf16().flat_map(u16::to_le_bytes).collect();
                db.execute(
                    "insert into ItemTable values(?,?)",
                    rusqlite::params![k, bytes],
                )
                .unwrap();
            }
        }
        let before = fs::read(&path).unwrap();
        let mut a = open(root, "me");
        assert!(a.import(&path, "app://localhost").unwrap());
        assert_eq!(a.settings.view, View::Board);
        assert!(a.settings.folded.contains("w"));
        assert_eq!(a.settings.queued("w", "t"), 1);
        assert_eq!(a.settings.queues["w:t"][0]["text"], "é");
        a.settings.drafts.insert("task".into(), "draft".into());
        a.settings.zoom_by(ZoomDirection::In);
        a.save().unwrap();
        assert!(!a.import(&path, "app://localhost").unwrap());
        let a = open(root, "me");
        assert_eq!(a.settings.drafts["task"], "draft");
        assert_eq!(
            a.settings.queues["w:t"],
            [serde_json::json!({"key":"k","text":"é"})]
        );
        assert!(a.settings.zoom > 100);
        let url = "/api/v1/workspaces/w/tasks/t/attachments/a";
        assert!(!a.cache(
            url,
            &vec![0; MAX_ATTACHMENT_BYTES as usize + 1],
            "text/plain",
            ""
        ));
        let legacy = root.join("old-cache");
        let old = AttachmentStore::new(legacy.to_str().unwrap(), DiskFs);
        assert!(old.write(
            url,
            b"body",
            WriteOptions {
                content_type: "text/plain",
                content_disposition: "",
                size: Some(4)
            }
        ));
        let original = legacy.join("w/t/a");
        let modified = original.metadata().unwrap().modified().unwrap();
        assert!(a.import_attachments(&legacy).unwrap());
        assert_eq!(original.metadata().unwrap().modified().unwrap(), modified);
        assert!(!a.import_attachments(&legacy).unwrap());
        assert_eq!(a.attachment(url).unwrap().body, b"body");
        let mut b = open(root, "other");
        assert!(b.import(&path, "app://localhost").unwrap());
        assert_eq!(b.settings.queued("w", "t"), 0);
        assert!(!b.import_attachments(&legacy).unwrap());
        assert!(b.attachment(url).is_none());
        assert!(a.clear_cache());
        assert_eq!(fs::read(&path).unwrap(), before);
        let backup = fs::read_dir(&a.dir)
            .unwrap()
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("backup-v1-"))
            .unwrap();
        assert_eq!(fs::read(backup.path().join("data")).unwrap(), before);
    }
    #[test]
    fn partition_origin_and_profile_config() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let path = root.join("leveldb");
        {
            let mut db = rusty_leveldb::DB::open(&path, Default::default()).unwrap();
            db.put(b"_app://agentrq\0\x01theme", b"\x01dark").unwrap();
            db.put(b"_https://guest\0\x01theme", b"\x01light").unwrap();
            db.flush().unwrap();
        }
        let mut state = open(root, "me");
        assert!(state.import(&path, "app://agentrq").unwrap());
        assert_eq!(state.settings.preferences["theme"], "dark");
        assert!(backup(&path, &path.join("new")).is_err());
        let config = root.join("legacy.json");
        let original = r#"{"profiles":[{"id":"work","label":"Work","serverUrl":"https://example.org","mutedWorkspaces":["private"],"account":{"name":"Mira Vale","email":"mira@example.org","picture":"/avatar","token":"secret"}}],"token":"secret"}"#;
        fs::write(&config, original).unwrap();
        let dest = root.join("native");
        assert!(import_profiles(&dest, &config).unwrap());
        assert!(!import_profiles(&dest, &config).unwrap());
        let data: server_config::ServerConfig =
            serde_json::from_slice(&fs::read(dest.join(CONFIG_FILENAME)).unwrap()).unwrap();
        assert_eq!(data.active().server_url, "https://example.org");
        assert_eq!(data.active().label, "Work");
        let account = data.active().account.as_ref().unwrap();
        assert_eq!(account.name, "Mira Vale");
        assert_eq!(account.email, "mira@example.org");
        assert_eq!(account.picture, "/avatar");
        let mut missing = data.clone();
        missing.profiles[0].account = None;
        let file = dest.join(CONFIG_FILENAME);
        fs::write(&file, serde_json::to_vec(&missing).unwrap()).unwrap();
        assert!(import_profiles(&dest, &config).unwrap());
        assert_eq!(fs::read(&file).unwrap(), serde_json::to_vec(&data).unwrap());
        missing.profiles[0].server_url = "https://other.example.org".into();
        fs::write(&file, serde_json::to_vec(&missing).unwrap()).unwrap();
        assert!(!import_profiles(&dest, &config).unwrap());
        assert!(data.active().muted_workspaces.is_empty());
        assert_eq!(fs::read_to_string(config).unwrap(), original);
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
        assert!(
            !fs::read_to_string(dest.join(CONFIG_FILENAME))
                .unwrap()
                .contains("secret")
        );
    }
}
