// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Resolve the desktop table with all demo add-ons enabled.
const TABLE: &str = include_str!("../../../routes.tsv");

#[derive(Debug, PartialEq)]
pub struct Route {
    pub pattern: &'static str,
    pub main: &'static str,
    pub chat: Option<&'static str>,
    pub workspace: Option<String>,
}

pub fn resolve(url: &str) -> Route {
    let path = url.split(['?', '#']).next().unwrap().trim_end_matches('/');
    if path == "/connection" {
        return Route {
            pattern: "/connection",
            main: "V002",
            chat: None,
            workspace: None,
        };
    }
    let parts: Vec<_> = path.split('/').collect();
    // Literal segments outrank parameters even when the list route comes first.
    let (pattern, outlets, workspace) = TABLE
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let pattern = fields.next()?.trim_end_matches('/');
            let mut score = 0;
            let mut segments = pattern.split('/');
            let mut workspace = None;
            for part in &parts {
                let segment = segments.next()?;
                if segment == ":workspaceId"
                    || (segment == ":id" && pattern.contains("/workspaces/:id"))
                {
                    workspace = Some(*part);
                }
                if segment.starts_with(':') {
                    if part.is_empty() || segment.contains('*') {
                        return None;
                    }
                } else if segment == *part {
                    score += 1;
                } else {
                    return None;
                }
            }
            if segments.next().is_some() {
                return None;
            }
            Some((score, pattern, fields.nth(1)?, workspace))
        })
        .max_by_key(|(score, ..)| *score)
        .map_or(
            ("unknown", "default=V019", None),
            |(_, pattern, value, id)| (pattern, value, id),
        );
    if let Some(target) = outlets.strip_prefix("→ ") {
        return resolve(&target.replace(":teamId", parts[2]));
    }
    let mut ids = outlets
        .split(',')
        .map(|pair| pair.split_once('=').unwrap().1);
    Route {
        pattern,
        main: ids.next().unwrap(),
        chat: ids.next(),
        workspace: workspace.map(str::to_owned),
    }
}

/// Only the workspace parameter moves. A team, task or document can have
/// the same spelling, as can part of the query or fragment.
pub fn replace_workspace(path: &mut String, old: &str, into: &str) -> bool {
    let route = resolve(path);
    if route.workspace.as_deref() != Some(old) {
        return false;
    }
    let index = route
        .pattern
        .split('/')
        .position(|s| matches!(s, ":workspaceId" | ":id"))
        .unwrap();
    let start = path
        .split('/')
        .take(index)
        .map(|s| s.len() + 1)
        .sum::<usize>();
    path.replace_range(start..start + old.len(), into);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_outlets_have_screens() {
        for line in TABLE.lines().skip(1) {
            let mut fields = line.split('\t');
            let path = fields.next().unwrap();
            let outlets = fields.nth(1).unwrap();
            let route = resolve(path);
            for id in [Some(route.main), route.chat].into_iter().flatten() {
                let _ = crate::screens::renderer(id);
            }
            if !outlets.starts_with('→') {
                let mut actual = format!("default={}", route.main);
                if let Some(chat) = route.chat {
                    actual += &format!(",chat={chat}");
                }
                assert_eq!(actual, outlets, "{path}");
            }
        }
    }

    #[test]
    fn merged_workspace_changes_only_the_declared_parameter() {
        for original in sample_routes() {
            let mut path = format!("{original}?q=w1#anchor");
            let has_workspace = resolve(&path).workspace.as_deref() == Some("w1");
            assert_eq!(
                replace_workspace(&mut path, "w1", "w2"),
                has_workspace,
                "{original}"
            );
            if has_workspace {
                assert_eq!(resolve(&path).workspace.as_deref(), Some("w2"));
            }
            assert!(path.ends_with("?q=w1#anchor"));
        }
        for (before, after) in [
            ("/teams/a/tasks/all/a/a/", "/teams/a/tasks/all/b/a/"),
            ("/pano/a/chat/a/a", "/pano/a/chat/b/a"),
            (
                "/workspaces/a/settings/skills/a",
                "/workspaces/b/settings/skills/a",
            ),
            ("/workspaces/a/board/chat/a", "/workspaces/b/board/chat/a"),
        ] {
            let mut path = before.to_owned();
            assert!(replace_workspace(&mut path, "a", "b"));
            assert_eq!(path, after);
        }
    }

    #[test]
    fn concrete_paths() {
        assert_eq!(
            resolve("/workspaces/private/tasks/secret?token=abc#title").pattern,
            "/workspaces/:id/tasks/:taskId"
        );
        assert_eq!(resolve("/secret").pattern, "unknown");
        for (url, id) in [
            ("/", "V028"),
            ("/tasks/paused/?a=1", "V022"),
            ("/workspaces/a/tasks/new", "V027"),
            ("/teams/10", "V028"),
            ("/events/hooks/new", "V010"),
            ("/missing", "V019"),
            ("/tasks//x/y", "V019"),
        ] {
            assert_eq!(resolve(url).main, id, "{url}");
        }
        assert_eq!(
            resolve("/teams/t/kanban/chat/a/b#top"),
            Route {
                pattern: "/teams/:teamId/kanban/chat/:workspaceId/:taskId",
                main: "V014",
                chat: Some("V026"),
                workspace: Some("a".into())
            }
        );
    }
}

#[cfg(any(test, feature = "preview"))]
pub fn sample_routes() -> impl Iterator<Item = String> {
    TABLE.lines().skip(1).map(|row| {
        row.split('\t')
            .next()
            .unwrap()
            .split('/')
            .map(|part| match part {
                ":filter" => "active",
                ":workspaceId" | ":id" => "w1",
                ":taskId" => "t1",
                s if s.starts_with(':') => "sample",
                s => s,
            })
            .collect::<Vec<_>>()
            .join("/")
    })
}
