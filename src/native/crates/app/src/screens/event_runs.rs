// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Task and issue run lists shared by events and workflows.
use super::*;

impl Ops {
    pub(in super::super) fn runs(&mut self, cx: &mut Cx) -> Div {
        if let Some(error) = self.data["runsError"].as_str() {
            return col().child(self.note(error.to_owned())).child(self.action(
                "retry-runs",
                "Try again",
                cx,
                Ops::reload,
            ));
        }
        let made = !list(&self.data["made"]["issues"]).is_empty();
        let has_tasks = !list(&self.data["tasks"]).is_empty();
        let mut rows = col().gap(px(8.));
        let mut links = std::mem::take(&mut self.links);
        for issues in [true, false] {
            if (issues && !made) || (!issues && made && !has_tasks) {
                continue;
            }
            let has_items = if issues { made } else { has_tasks };
            let search_key = run_search_key(issues, has_tasks);
            let query = self.val(search_key, cx);
            let q = query.to_lowercase();
            let title = if issues {
                "Issues"
            } else if made {
                "Tasks"
            } else {
                "Runs"
            };
            rows = rows.child(
                line()
                    .items_start()
                    .gap(px(12.))
                    .mb(px(4.))
                    .when(!issues && made, |d| d.mt(px(16.)))
                    .child(
                        grow()
                            .gap(px(2.))
                            .child(text(title, 14., 20., self.p.ink).font_weight(FontWeight::BOLD))
                            .when(!issues, |d| {
                                d.child(text(if self.key == "V029" {
                        "The tasks this workflow's steps made, newest first."
                    } else {
                        "What this event's triggers made each time it fired, newest first."
                    },12.,16.,self.p.quiet))
                            }),
                    )
                    .when(has_items, |d| {
                        d.child(self.search_field(
                            search_key,
                            if issues { "issues" } else { "tasks" },
                            cx,
                        ))
                    }),
            );
            if !self.narrow && has_items {
                rows = rows.child(
                    line()
                        .pl(px(28.))
                        .child(self.note(if issues { "Issue" } else { "Task" }).flex_1())
                        .child(
                            self.note(if issues { "Project" } else { "Workspace" })
                                .w(px(160.)),
                        )
                        .child(self.note("Created")),
                );
            }
            let items = if issues {
                &self.data["made"]["issues"]
            } else {
                &self.data["tasks"]
            };
            let spaces = &self.data["workspaces"];
            let place = |task: &Value| {
                if issues {
                    return s(&task["projectName"]).to_owned();
                }
                list(spaces)
                    .iter()
                    .find(|w| w["id"] == task["workspaceId"])
                    .map(name)
                    .unwrap_or_default()
            };
            let filtered = list(items)
                .iter()
                .filter(|item| q.is_empty() || run_matches(item, &place(item), issues, &q));
            let groups = run_groups(filtered, issues, false);
            if groups.is_empty() && !q.is_empty() {
                let noun = if issues { "issue" } else { "run" };
                rows = rows.child(
                    self.note(format!("No {noun} matches “{query}”."))
                        .px(px(8.))
                        .py(px(24.)),
                );
            }
            for (label, items) in groups {
                rows = rows.child(
                    self.group_heading(
                        &label,
                        items.len(),
                        "",
                        Some(run_icon(s(&items[0]["status"]), self.p)),
                        cx,
                    )
                    .mt_0()
                    .mb_0(),
                );
                if self.folded.contains(&label) {
                    continue;
                }
                let section =
                    self.sections
                        .rows(format!("runs-{issues}-{label}"), items.len(), 40., 8.);
                rows = rows.child(section.render(|index| {
                    let task = items[index];
                    let where_to = place(task);
                    let title = s(&task["title"]).to_owned();
                    let content = line()
                        .w_full()
                        .min_h(px(40.))
                        .gap(px(12.))
                        .pl(px(28.))
                        .child(run_icon(s(&task["status"]), self.p))
                        .when(issues, |d| {
                            d.child(self.note(s(&task["identifier"]).to_owned()))
                        })
                        .child(
                            grow()
                                .child(text(title, 13., 19.5, self.p.button).truncate())
                                .when(self.narrow, |v| {
                                    v.child(self.note(where_to.clone()).truncate())
                                }),
                        )
                        .when(!self.narrow, |v| {
                            v.child(self.note(where_to).w(px(160.)).truncate())
                        })
                        .child(tipped(
                            self.note(age(&task["createdAt"])),
                            format!("run-time-{issues}-{}", id(task)),
                            full_time(&task["createdAt"]),
                        ));
                    if issues {
                        content.into_any_element()
                    } else {
                        let path =
                            format!("/workspaces/{}/tasks/{}", s(&task["workspaceId"]), id(task));

                        self.entry(&mut links, path, task, cx)
                            .child(content)
                            .into_any_element()
                    }
                }));
            }
        }
        self.links = links;
        if !made && !has_tasks {
            let message = if self.key == "V029" {
                self.note("A run begins when the start event fires; the task each step makes is listed here.")
            } else {
                example(
                    &[
                        (
                            "Each time this event fires, what its triggers make is listed here. A hook fires it when its service calls; an agent fires it with ",
                            false,
                        ),
                        ("workspace publishEvent", true),
                        (".", false),
                    ],
                    12.,
                    20.,
                    self.p.quiet,
                )
            };
            return rows.child(
                col()
                    .items_center()
                    .py(px(50.))
                    .gap(px(4.))
                    .child(
                        text("No runs yet", 14., 20., self.p.ink).font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(message.line_height(px(20.)).text_center().max_w(px(448.))),
            );
        }
        rows
    }
}
fn run_matches(item: &Value, place: &str, issue: bool, query: &str) -> bool {
    let status = match s(&item["status"]) {
        "notstarted" => "not started",
        "completed" if !issue => "done",
        "cron" if !issue => "scheduled",
        other => other,
    };
    [s(&item["title"]), place, status]
        .iter()
        .any(|v| v.to_lowercase().contains(query))
}

#[std::prelude::v1::test]
fn runs_match_individual_visible_fields_with_the_displayed_status() {
    let mut row = json!({"identifier":"STF-2","title":"QA issue","status":"notstarted"});
    for query in ["qa issue", "not started", "checkout"] {
        assert!(run_matches(&row, "Checkout", true, query));
    }
    for query in ["stf", "issue checkout", "notstarted"] {
        assert!(!run_matches(&row, "Checkout", true, query));
    }
    row["status"] = json!("completed");
    assert!(run_matches(&row, "", false, "done"));
    assert!(run_matches(&row, "", true, "completed"));
    row["status"] = json!("cron");
    assert!(run_matches(&row, "", false, "scheduled"));
}

fn run_search_key(issues: bool, has_tasks: bool) -> &'static str {
    if issues && has_tasks {
        "issue-search"
    } else {
        "search"
    }
}

#[std::prelude::v1::test]
fn mixed_runs_have_independent_searches_and_single_lists_keep_the_shortcut() {
    assert_ne!(run_search_key(true, true), run_search_key(false, true));
    assert_eq!(run_search_key(false, true), "search");
    assert_eq!(run_search_key(true, false), "search");
}
