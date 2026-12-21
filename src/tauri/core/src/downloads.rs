// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Where the app's downloads went: the main webview's and a side panel guest's.
//!
//! The webview saves a download under the system's Downloads folder and shows
//! nothing, so the shell tells the page when one ends and where it is. The page
//! gets an id, never a handle on the filesystem: revealing the file takes that
//! id back, so the page cannot name a path for the file manager to open.
//!
//! WKWebView never says where a finished download went, so the path chosen when
//! it started is kept, keyed by its URL, until it ends.

use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The event the page hears a finished download on.
pub const FINISHED_EVENT: &str = "agentrq:downloads:finished";

/// How many saved downloads can still be revealed; the oldest is forgotten first.
pub const KEPT: usize = 100;

/// What the page is told when a download ends. `path` is `""` when no webview
/// said where it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finished {
    pub id: String,
    pub path: String,
    pub ok: bool,
}

/// The file manager, as `reveal` needs it.
pub trait Reveal {
    fn exists(&self, path: &Path) -> bool;
    fn reveal(&self, path: &Path) -> bool;
}

#[derive(Default)]
struct State {
    issued: u64,
    /// Downloads under way: a URL may be downloaded twice at once (a `data:` one).
    started: HashMap<String, VecDeque<PathBuf>>,
    /// Saved downloads by id, oldest first.
    saved: VecDeque<(String, PathBuf)>,
}

#[derive(Default)]
pub struct Downloads(Mutex<State>);

impl Downloads {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A download of `url` is starting, to be saved at `destination`.
    pub fn started(&self, url: &str, destination: &Path) {
        self.state()
            .started
            .entry(url.to_string())
            .or_default()
            .push_back(destination.to_path_buf());
    }

    /// A download of `url` has ended. `path` is where the webview says it went,
    /// if it says; otherwise where it was to go when it started.
    pub fn finished(&self, url: &str, path: Option<PathBuf>, ok: bool) -> Finished {
        let mut state = self.state();
        let planned = state.started.get_mut(url).and_then(VecDeque::pop_front);
        if state.started.get(url).is_some_and(VecDeque::is_empty) {
            state.started.remove(url);
        }
        state.issued += 1;
        let id = format!("d{}", state.issued);
        let path = path.or(planned).filter(|p| !p.as_os_str().is_empty());
        let shown = path
            .as_deref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let (true, Some(path)) = (ok, path) {
            state.saved.push_back((id.clone(), path));
            if state.saved.len() > KEPT {
                state.saved.pop_front();
            }
        }
        Finished {
            id,
            path: shown,
            ok,
        }
    }

    /// Show a saved download in the file manager: false for an id this did not
    /// issue, one forgotten, or a file no longer there.
    pub fn reveal(&self, id: &str, shell: &dyn Reveal) -> bool {
        let path = self
            .state()
            .saved
            .iter()
            .find(|(saved, _)| saved == id)
            .map(|(_, path)| path.clone());
        path.is_some_and(|path| shell.exists(&path) && shell.reveal(&path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Shell {
        missing: bool,
        refuses: bool,
        revealed: RefCell<Vec<PathBuf>>,
    }

    impl Reveal for Shell {
        fn exists(&self, _: &Path) -> bool {
            !self.missing
        }
        fn reveal(&self, path: &Path) -> bool {
            self.revealed.borrow_mut().push(path.to_path_buf());
            !self.refuses
        }
    }

    const URL: &str = "blob:app://localhost/8b248a37";

    #[test]
    fn says_where_the_webview_saved_it_and_reveals_it_by_id() {
        let downloads = Downloads::default();
        downloads.started(URL, Path::new("/home/me/Downloads/a.pdf"));
        let done = downloads.finished(
            URL,
            Some(PathBuf::from("/home/me/Downloads/a (1).pdf")),
            true,
        );
        assert_eq!(
            done,
            Finished {
                id: "d1".into(),
                path: "/home/me/Downloads/a (1).pdf".into(),
                ok: true
            }
        );
        let shell = Shell::default();
        assert!(downloads.reveal("d1", &shell));
        assert_eq!(
            *shell.revealed.borrow(),
            [PathBuf::from("/home/me/Downloads/a (1).pdf")]
        );
    }

    #[test]
    fn falls_back_to_where_it_was_to_go_when_the_webview_says_nothing() {
        let downloads = Downloads::default();
        downloads.started(URL, Path::new("/Users/me/Downloads/a.pdf"));
        let done = downloads.finished(URL, None, true);
        assert_eq!(done.path, "/Users/me/Downloads/a.pdf");
        assert!(downloads.reveal(&done.id, &Shell::default()));
    }

    #[test]
    fn pairs_two_downloads_of_one_url_in_order() {
        let downloads = Downloads::default();
        downloads.started("data:,x", Path::new("/d/x"));
        downloads.started("data:,x", Path::new("/d/x (1)"));
        assert_eq!(downloads.finished("data:,x", None, true).path, "/d/x");
        assert_eq!(downloads.finished("data:,x", None, true).path, "/d/x (1)");
        assert_eq!(downloads.finished("data:,x", None, true).path, "");
    }

    #[test]
    fn a_failed_or_unplaced_download_has_nothing_to_reveal() {
        let downloads = Downloads::default();
        downloads.started(URL, Path::new("/d/a.zip"));
        let failed = downloads.finished(URL, None, false);
        assert_eq!((failed.path.as_str(), failed.ok), ("/d/a.zip", false));
        let unplaced = downloads.finished("blob:other", Some(PathBuf::new()), true);
        assert_eq!((unplaced.path.as_str(), unplaced.ok), ("", true));
        let shell = Shell::default();
        assert!(!downloads.reveal(&failed.id, &shell));
        assert!(!downloads.reveal(&unplaced.id, &shell));
        assert!(shell.revealed.borrow().is_empty());
    }

    #[test]
    fn reveals_nothing_for_an_unknown_id_a_moved_file_or_a_refusal() {
        let downloads = Downloads::default();
        let id = downloads
            .finished(URL, Some(PathBuf::from("/d/a")), true)
            .id;
        assert!(!downloads.reveal("/etc/passwd", &Shell::default()));
        let moved = Shell {
            missing: true,
            ..Shell::default()
        };
        assert!(!downloads.reveal(&id, &moved));
        assert!(moved.revealed.borrow().is_empty());
        let refuses = Shell {
            refuses: true,
            ..Shell::default()
        };
        assert!(!downloads.reveal(&id, &refuses));
    }

    #[test]
    fn forgets_the_oldest_past_what_it_keeps() {
        let downloads = Downloads::default();
        let ids: Vec<String> = (0..=KEPT)
            .map(|i| {
                downloads
                    .finished(URL, Some(PathBuf::from(format!("/d/{i}"))), true)
                    .id
            })
            .collect();
        let shell = Shell::default();
        assert!(!downloads.reveal(&ids[0], &shell));
        assert!(downloads.reveal(&ids[1], &shell));
        assert!(downloads.reveal(&ids[KEPT], &shell));
    }

    #[test]
    fn serializes_as_the_contract_names_it() {
        let done = Finished {
            id: "d1".into(),
            path: "/d/a".into(),
            ok: true,
        };
        assert_eq!(
            serde_json::to_value(&done).unwrap(),
            serde_json::json!({"id": "d1", "path": "/d/a", "ok": true})
        );
        assert_eq!(FINISHED_EVENT, "agentrq:downloads:finished");
    }

    #[test]
    fn survives_a_poisoned_lock() {
        let downloads = Downloads::default();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = downloads.0.lock().unwrap();
            panic!("poison");
        }));
        downloads.started(URL, Path::new("/d/a"));
        assert_eq!(downloads.finished(URL, None, true).path, "/d/a");
    }
}
