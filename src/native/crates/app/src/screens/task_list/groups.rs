// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One ordering for global, team and workspace feeds. Indices borrow no row data.
use super::*;
use chrono::{DateTime, Local, Utc};
use std::cmp::Reverse;

pub(in crate::shell) struct Section {
    pub id: &'static str,
    pub title: &'static str,
    pub rows: Vec<usize>,
}

pub(in crate::shell) fn sections(
    tasks: &[Task],
    spaces: &[Space],
    filter: &str,
    indices: impl IntoIterator<Item = usize>,
    workspace: bool,
    team: bool,
    now: DateTime<Utc>,
) -> Vec<Section> {
    let today = now.with_timezone(&Local).date_naive();
    let mut groups = [
        ("needs", "Needs you"),
        ("stuck", "Stuck"),
        ("ongoing", "Working"),
        ("notstarted", "Not started"),
        ("cron", "Scheduled"),
        ("today", "Today"),
        ("yesterday", "Yesterday"),
        ("week", "Last 7 days"),
        ("earlier", "Earlier"),
        ("recent", "Recently completed"),
    ]
    .map(|(id, title)| Section {
        id,
        title,
        rows: Vec::new(),
    });
    let lookup: HashMap<_, _> = spaces
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();
    let root = |id: &str| {
        lookup
            .get(id)
            .map(|&i| lookup.get(spaces[i].parent.as_str()).copied().unwrap_or(i))
    };
    let mut online = vec![false; spaces.len()];
    for space in spaces {
        if let Some(i) = root(&space.id) {
            online[i] |= space.connected;
        }
    }
    for i in indices {
        let t = &tasks[i];
        let status = work::listed_as(&t.status, &t.schedule);
        let finished = matches!(status, "completed" | "rejected");
        let pending = !finished && (t.pending || status == "notstarted" && t.human);
        let bucket = if finished && workspace && matches!(filter, "active" | "") {
            9
        } else if !(if filter == "pending" {
            pending
        } else {
            crate::model::groups(filter).contains(&status)
        }) {
            continue;
        } else if finished {
            match t
                .updated
                .map(|at| (today - at.with_timezone(&Local).date_naive()).num_days())
            {
                Some(..=0) => 5,
                Some(1) => 6,
                Some(2..=6) => 7,
                _ => 8,
            }
        } else if pending || t.asks {
            0
        } else {
            match status {
                "blocked" => 1,
                "ongoing"
                    if !team
                        && !lookup
                            .get(t.key.space.as_str())
                            .is_some_and(|&j| spaces[j].connected) =>
                {
                    1
                }
                "ongoing" => 2,
                "notstarted" => 3,
                "cron" => 4,
                _ => continue,
            }
        };
        groups[bucket].rows.push(i);
    }
    for section in &mut groups {
        let rows = &mut section.rows;
        match section.id {
            "needs" | "stuck" | "ongoing" => {
                rows.sort_by_key(|&i| Reverse(tasks[i].last_word.or(tasks[i].updated)))
            }
            "cron" => rows.sort_by_cached_key(|&i| tasks[i].due(now)),
            "notstarted" => rows.sort_by(|&a, &b| tasks[a].order.total_cmp(&tasks[b].order)),
            _ => rows.sort_by_key(|&i| Reverse(tasks[i].updated)),
        }
        if section.id == "recent" {
            rows.truncate(3);
        }
        if !workspace {
            // Stable sort preserves activity, queue and next-run order inside each part.
            let mut unknown = HashMap::new();
            rows.sort_by_cached_key(|&i| {
                let t = &tasks[i];
                let id = t.key.space.as_str();
                let rank = match root(id) {
                    Some(j) => (!online[j] as usize, j),
                    None => {
                        let n = unknown.len();
                        (2, *unknown.entry(id).or_insert(n))
                    }
                };
                (
                    rank,
                    section.id == "needs" && !t.pending && !(t.human && t.status == "notstarted"),
                )
            });
        }
    }
    groups.into_iter().filter(|g| !g.rows.is_empty()).collect()
}

#[test]
fn one_section_per_task_and_latest_word_first() {
    let spaces = [
        Space {
            id: "w".into(),
            connected: true,
            ..Default::default()
        },
        Space {
            id: "off".into(),
            ..Default::default()
        },
    ];
    let mut tasks: Vec<_> = [
        "ongoing",
        "ongoing",
        "ongoing",
        "blocked",
        "ongoing",
        "notstarted",
        "notstarted",
        "cron",
        "ongoing",
        "unknown",
    ]
    .into_iter()
    .map(|s| Task {
        status: s.into(),
        key: Key {
            space: "w".into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .collect();
    let now = Utc::now();
    tasks[1].last_word = Some(now.fixed_offset());
    tasks[2].key.space = "off".into();
    tasks[4].asks = true;
    tasks[5].human = true;
    let group = |filter, workspace| {
        sections(
            &tasks,
            &spaces,
            filter,
            0..tasks.len(),
            workspace,
            false,
            now,
        )
        .into_iter()
        .map(|s| (s.id, s.rows))
        .collect::<Vec<_>>()
    };
    assert_eq!(
        group("", true),
        [
            ("needs", vec![4, 5]),
            ("stuck", vec![2, 3]),
            ("ongoing", vec![1, 0, 8]),
            ("notstarted", vec![6]),
            ("cron", vec![7])
        ]
    );
    assert_eq!(group("active", false)[0].1, [5, 4]);
    assert_eq!(group("pending", false), [("needs", vec![5])]);
    assert_eq!(group("scheduled", false), [("cron", vec![7])]);
    assert!(group("completed", false).is_empty());
}

#[test]
fn local_days_and_forks() {
    let now = Utc::now();
    let mut tasks: Vec<_> = [None, Some(7), Some(0), Some(6), Some(1)]
        .into_iter()
        .map(|days| Task {
            status: "completed".into(),
            pending: true,
            updated: days
                .map(|d| (now.with_timezone(&Local) - chrono::Days::new(d)).fixed_offset()),
            ..Default::default()
        })
        .collect();
    let groups = sections(&tasks, &[], "completed", 0..5, false, false, now);
    assert_eq!(
        groups.iter().map(|s| s.id).collect::<Vec<_>>(),
        ["today", "yesterday", "week", "earlier"]
    );
    assert_eq!(groups[3].rows, [1, 0]);
    assert!(sections(&tasks, &[], "pending", 0..5, false, false, now).is_empty());
    assert_eq!(
        sections(&tasks, &[], "active", 0..5, true, false, now)[0].rows,
        [2, 4, 3]
    );
    let spaces = [("w", ""), ("next", ""), ("fork", "w")].map(|(id, parent)| Space {
        id: id.into(),
        parent: parent.into(),
        connected: true,
        ..Default::default()
    });
    for (i, id) in ["gone", "fork", "next", "w", "gone"].iter().enumerate() {
        tasks[i].key.space = id.to_string();
        tasks[i].status = "notstarted".into();
        tasks[i].pending = false;
    }
    assert_eq!(
        sections(&tasks, &spaces, "active", 0..5, false, false, now)[0].rows,
        [1, 3, 2, 0, 4]
    );
}
