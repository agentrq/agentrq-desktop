// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use std::collections::VecDeque;

pub(super) fn inactive(space: &Space, parent: &str) -> bool {
    !space.parent.is_empty() && space.parent == parent && !space.connected && space.unfinished <= 0
}

#[derive(Clone)]
pub(super) struct Fork {
    id: String,
    pub(super) name: String,
    pub(super) label: String,
    pub(super) folder: bool,
}

pub(super) fn candidates(board: &Board, parent: &Space) -> Vec<Fork> {
    sidebar::family(&board.spaces, &parent.id)
        .into_iter()
        .filter(|s| inactive(s, &parent.id))
        .map(|s| Fork {
            id: s.id.clone(),
            name: s.name.clone(),
            label: sidebar::short_name(s, parent),
            folder: !s.directory.is_empty(),
        })
        .collect()
}

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

impl State {
    pub(super) fn batch_message(&self) -> String {
        let n = self.forks.len();
        let (verb, pronoun) = if n == 1 {
            ("is", "its")
        } else {
            ("are", "their")
        };
        let mut text = format!(
            "{} {verb} removed, and {pronoun} tasks move back to {}.",
            count(n, "inactive fork"),
            self.name
        );
        if self.forks.iter().any(|f| f.folder) {
            text.push_str(if self.delete {
                " Folders on the machines are deleted with any uncommitted changes, and their git branches are kept. A folder that cannot be deleted now is left as it is."
            } else {
                " Folders on the machines are left as they are."
            });
        }
        text
    }
}

// Only the rows shown at confirmation can be sent. Keep the queue separate
// from the menu so dismissal or opening a different menu cannot redirect it.
#[derive(Default)]
pub(in crate::shell) struct Batch {
    parent: String,
    name: String,
    pending: VecDeque<Fork>,
    delete: bool,
    retry: bool,
    serial: u64,
    merged: usize,
    moved: i64,
    kept: usize,
    failed: Vec<String>,
}

fn merge_error(error: Error) -> String {
    match error {
        Error::Http(400..=499, body) | Error::Maintenance(body) => body["error"]["message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("Failed to merge fork")
            .into(),
        Error::Http(..) => "Failed to merge fork".into(),
        other => other.to_string(),
    }
}

impl Batch {
    fn next(&mut self, board: &Board) -> Option<(String, bool)> {
        while let Some(fork) = self.pending.front() {
            if board
                .space(&fork.id)
                .is_some_and(|s| inactive(s, &self.parent))
            {
                return Some((fork.id.clone(), self.delete && fork.folder && !self.retry));
            }
            self.failed
                .push(format!("{}: it is no longer inactive", fork.name));
            self.pending.pop_front();
            self.retry = false;
        }
        None
    }

    fn record(&mut self, result: Result<Reply>) {
        let fork = self.pending.front().expect("a merge is in flight");
        match result {
            Ok(Reply::Merged(_, moved)) => {
                self.merged += 1;
                self.moved += moved;
                self.kept += usize::from(self.retry);
            }
            Err(Error::Http(409, _)) if self.delete && fork.folder && !self.retry => {
                self.retry = true;
                return;
            }
            Err(e) => self
                .failed
                .push(format!("{}: {}", fork.name, merge_error(e))),
            _ => unreachable!("only a merge request can own this serial"),
        }
        self.pending.pop_front();
        self.retry = false;
    }

    fn notices(&self) -> Vec<Toast> {
        let mut notices = vec![];
        let mut push = |tone, message| {
            notices.push(Toast {
                tone,
                message,
                ..Default::default()
            })
        };
        if self.merged > 0 {
            let tasks = if self.moved == 1 { "task" } else { "tasks" };
            push(
                "success",
                format!(
                    "Merged {} into {}: {} {tasks} moved back",
                    count(self.merged, "fork"),
                    self.name,
                    self.moved
                ),
            );
        }
        if self.kept > 0 {
            let verb = if self.kept == 1 { "was" } else { "were" };
            push(
                "info",
                format!(
                    "{} could not be deleted and {verb} kept",
                    count(self.kept, "folder")
                ),
            );
        }
        if !self.failed.is_empty() {
            push(
                "error",
                format!(
                    "{} not merged. {}",
                    count(self.failed.len(), "fork"),
                    self.failed.join("; ")
                ),
            );
        }
        notices
    }
}

impl Desktop {
    pub(super) fn start_batch(&mut self, cx: &mut Context<Self>) {
        let m = &self.workspace_menu;
        self.advance_batch(
            Batch {
                parent: m.id.clone(),
                name: m.name.clone(),
                pending: m.forks.clone().into(),
                delete: m.delete,
                ..Default::default()
            },
            cx,
        );
    }

    pub(in crate::shell) fn receive_workspace(
        &mut self,
        serial: u64,
        result: Result<Reply>,
        cx: &mut Context<Self>,
    ) {
        if self
            .merge_batch
            .as_ref()
            .is_some_and(|b| b.serial == serial)
        {
            let mut batch = self.merge_batch.take().unwrap();
            batch.record(result);
            self.advance_batch(batch, cx);
        } else {
            self.workspace_reply(serial, result);
        }
    }

    /// What was asked for while the account was being left went nowhere. Each
    /// merge names what it takes, and one already made is refused.
    pub(in crate::shell) fn resume_workspace_changes(&mut self, cx: &mut Context<Self>) {
        self.workspace_menu.busy = false;
        if let Some(batch) = self.merge_batch.take() {
            self.advance_batch(batch, cx)
        }
    }

    fn advance_batch(&mut self, mut batch: Batch, cx: &mut Context<Self>) {
        if let Some((id, delete)) = batch.next(&self.board) {
            self.request += 1;
            batch.serial = self.request;
            self.merge_batch = Some(batch);
            self.dispatch(Command::Workspace(self.request, id, Request::Merge(delete)));
            return;
        }
        if self.popup == Some(Popup::Merge) && !self.workspace_menu.forks.is_empty() {
            self.popup = None;
        }
        for toast in batch.notices() {
            self.add_toast(toast, cx);
        }
        self.dispatch(Command::ReloadWorkspaces);
        if batch.merged > 0 {
            self.visit(format!("/workspaces/{}", batch.parent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn confirmation_only_offers_deletion_for_folders() {
        let mut board = Board::demo();
        let mut state = State {
            name: "Observatory".into(),
            forks: candidates(&board, &board.spaces[0]),
            ..Default::default()
        };
        assert_eq!(state.forks[0].label, "east");
        assert_eq!(
            state.batch_message(),
            "1 inactive fork is removed, and its tasks move back to Observatory."
        );
        board.spaces[1].connected = false;
        board.spaces[1].directory = "/north".into();
        state.forks = candidates(&board, &board.spaces[0]);
        assert_eq!(
            state.batch_message(),
            "2 inactive forks are removed, and their tasks move back to Observatory. Folders on the machines are left as they are."
        );
        state.delete = true;
        assert!(state.batch_message().ends_with("Folders on the machines are deleted with any uncommitted changes, and their git branches are kept. A folder that cannot be deleted now is left as it is."));
    }

    #[test]
    fn conflict_retries_once_and_rechecks_the_next_fork() {
        let mut board = Board::demo();
        for s in &mut board.spaces[1..] {
            s.connected = false;
            s.directory = format!("/{}", s.id);
        }
        let mut batch = Batch {
            pending: candidates(&board, &board.spaces[0]).into(),
            parent: "w0".into(),
            delete: true,
            ..Default::default()
        };
        let conflict = || Err(Error::Http(409, json!({"error":{"message":"Not ready"}})));
        assert_eq!(batch.next(&board), Some(("w2".into(), true)));
        batch.record(conflict());
        assert_eq!(batch.next(&board), Some(("w2".into(), false)));
        batch.record(conflict());
        board.spaces[1].parent = "other".into();
        for id in ["w4", "w3"] {
            assert_eq!(batch.next(&board), Some((id.into(), true)));
            batch.record(conflict());
            assert_eq!(batch.next(&board), Some((id.into(), false)));
            batch.record(Ok(Reply::Merged(None, 0)));
        }
        assert!(batch.next(&board).is_none());
        let notices = batch.notices();
        assert_eq!(
            notices[1].message,
            "2 folders could not be deleted and were kept"
        );
        assert_eq!(
            notices[2].message,
            "2 forks not merged. Observatory-east: Not ready; Observatory-north: it is no longer inactive"
        );
    }

    #[test]
    fn refusal_shows_actionable_errors() {
        let body = json!({"error":{"message":"Try later"}});
        assert_eq!(merge_error(Error::Maintenance(body.clone())), "Try later");
        assert_eq!(merge_error(Error::Http(500, body)), "Failed to merge fork");
        assert_eq!(
            merge_error(Error::Http(403, json!({}))),
            "Failed to merge fork"
        );
        assert_eq!(merge_error(Error::Timeout), "request timed out");
    }
}
