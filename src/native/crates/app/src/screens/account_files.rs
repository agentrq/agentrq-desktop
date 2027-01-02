// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The file stays local between checking and approval. Confirmation sends
//! exactly the checked bytes, even if the selected file has since changed.
use super::account::*;
use std::{io::Read, path::PathBuf, sync::Arc};

// Only an explicit cancellation is silent. A missing desktop file
// chooser or a dropped channel must leave a visible, retryable error.
pub(super) fn picked<T, E: std::fmt::Display, C>(
    result: std::result::Result<std::result::Result<Option<T>, E>, C>,
) -> std::result::Result<Option<T>, String> {
    result
        .map_err(|_| "The file dialog closed unexpectedly. Try again.".to_owned())?
        .map_err(|e| format!("Could not open the file dialog. {e}"))
}

#[test]
fn picker_cancellation_is_distinct_from_failure() {
    let pick = picked::<u8, &str, ()>;
    assert_eq!(pick(Ok(Ok(Some(1)))), Ok(Some(1)));
    assert_eq!(pick(Ok(Ok(None))), Ok(None));
    assert!(pick(Err(())).unwrap_err().contains("unexpectedly"));
    assert!(
        pick(Ok(Err("No portal")))
            .unwrap_err()
            .contains("No portal")
    );
}

const DEFAULT_LIMIT: u64 = 16 << 20;
const MAX_LIMIT: u64 = 128 << 20;

// Preview agent instructions literally. Preserve line breaks and tabs, but
// make invisible formatting and direction changes visible before consent.
fn note_link(note: &Value) -> Option<(&str, &str)> {
    let path = note["link"].as_str()?;
    let label = note["linkText"].as_str()?.trim();
    (path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && !label.is_empty())
    .then_some((path, label))
}
#[test]
fn only_link_structured_in_app_notes() {
    let note = json!({"link":"/teams/a/settings?tab=data","linkText":"Export the team"});
    assert_eq!(
        note_link(&note),
        Some(("/teams/a/settings?tab=data", "Export the team"))
    );
    for path in [
        "https://example.org",
        "//example.org",
        "/\\example.org",
        "/\n",
        "relative",
    ] {
        assert!(note_link(&json!({"link":path,"linkText":"a"})).is_none());
    }
    assert!(note_link(&json!({"link":"/teams","linkText":" "})).is_none());
    assert!(note_link(&json!("plain")).is_none());
}
fn visible(text: &str) -> String {
    let mut out = String::new();
    for c in text.replace("\r\n", "\n").chars() {
        if !matches!(c, '\n' | '\t')
            && (c.is_control()
                || matches!(c as u32,
            0xad | 0x34f | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x890..=0x891 |
            0x8e2 | 0x115f..=0x1160 | 0x17b4..=0x17b5 | 0x180b..=0x180f |
            0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0x3164 |
            0xfe00..=0xfe0e | 0xfeff | 0xffa0 | 0xfff0..=0xfffb | 0x110bd |
            0x110cd | 0x13430..=0x1343f | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a |
            0xe0000..=0xe0fff))
        {
            out.push_str(&format!("[U+{:04X}]", c as u32));
        } else {
            out.push(c)
        }
    }
    out
}
fn bounded(reader: impl Read, limit: u64) -> client::api::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader.take(limit + 1).read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err(Error::TooLarge);
    }
    Ok(data)
}
const TOO_LARGE: &str = "This file is larger than this server takes. Write to the people who run it: they can let it take larger ones";

fn refusal(code: u16, body: &Value) -> String {
    let detail = &body["error"];
    let reasons = list(&detail["reasons"]);
    if !reasons.is_empty() {
        let mut message = String::from("This file cannot be imported.");
        for why in reasons {
            message.push_str(&format!("\n• {}", visible(s(why))));
        }
        return message;
    }
    let mut message = detail["message"]
        .as_str()
        .unwrap_or(if code == 413 {
            TOO_LARGE
        } else {
            "Failed to import your data"
        })
        .to_owned();
    if let Some(time) = detail["retryAt"].as_str() {
        message.push_str(&format!(
            ". Try again after {}.",
            local_time(time, "%a, %H:%M")
        ));
    }
    message
}

// Refusing the confirmation must not discard the reviewed bytes or
// collapse the user's open previews. A new file starts a new review.
fn keep_review(previous: &mut Value, response: &Value) -> bool {
    if previous["import"]["status"] == "checked" && response["refusal"].is_string() {
        previous["refusal"] = response["refusal"].clone();
        return true;
    }
    false
}

#[std::prelude::v1::test]
fn rejected_confirm_keeps_preview_and_approval() {
    let mut checked = json!({"import":{"status":"checked","approval":"a","counts":{"tasks":3}}});
    let refusal = json!({"refusal":"Permission denied"});
    assert!(keep_review(&mut checked, &refusal));
    assert_eq!(checked["refusal"], "Permission denied");
    assert_eq!(checked["import"]["approval"], "a");
    assert_eq!(checked["import"]["counts"]["tasks"], 3);
    assert!(!keep_review(
        &mut checked,
        &json!({"import":{"status":"started"}})
    ));
    assert!(!keep_review(&mut Value::Null, &refusal));
}

fn local_time(iso: &str, format: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|d| d.with_timezone(&chrono::Local).format(format).to_string())
        .unwrap_or_else(|_| iso.into())
}

fn recent(last: &Value, now: chrono::DateTime<chrono::Utc>) -> bool {
    chrono::DateTime::parse_from_rfc3339(s(&last["finishedAt"]))
        .is_ok_and(|d| now - d.to_utc() <= chrono::Duration::days(7))
}

fn number(v: &Value) -> u64 {
    v.as_u64().unwrap_or_default()
}

fn plural(n: u64, word: &str) -> String {
    let noun = match (n, word) {
        (1, _) => word.to_owned(),
        (_, "memory") => "memories".into(),
        _ => format!("{word}s"),
    };
    format!("{n} {noun}")
}

fn summary(c: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    for (key, word) in [
        ("workspaces", "workspace"),
        ("tasks", "task"),
        ("messages", "message"),
        ("memories", "memory"),
        ("presets", "preset"),
        ("panoDocs", "Pano doc"),
        ("settings", "setting"),
        ("events", "event"),
        ("triggers", "trigger"),
        ("workflows", "workflow"),
        ("skills", "skill"),
    ] {
        let n = number(&c[key]);
        if n > 0 {
            lines.push(plural(n, word));
        }
    }
    let tasks = list(&c["completedTasks"]).len() as u64;
    if tasks > 0 {
        lines.push(format!(
            "what {} here {} when done",
            plural(tasks, "task"),
            if tasks == 1 { "starts" } else { "start" }
        ));
    }
    let workspaces = list(&c["completedWorkspaces"]).len() as u64;
    if workspaces > 0 {
        lines.push(format!(
            "settings of {} here",
            plural(workspaces, "workspace")
        ));
    }
    let files = number(&c["files"]["fetch"]);
    if files > 0 {
        lines.push(format!("{} fetched afterwards", plural(files, "file")));
    }
    for addon in list(&c["addOns"]) {
        let n = number(&addon["count"]);
        if n > 0 {
            lines.push(format!("{}: {n}", visible(s(&addon["label"]))));
        }
    }
    lines
}

fn file_report(found: &Value, now: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let fetch = number(&found["fetch"]);
    let missing = list(&now["missing"]);
    let waiting = number(&now["waiting"]);
    let here = number(&now["in"]);
    let all = here + waiting + missing.iter().map(|m| number(&m["files"])).sum::<u64>();
    if now.is_null() && fetch > 0 {
        let hosts = list(&found["from"])
            .iter()
            .map(|v| visible(s(v)))
            .collect::<Vec<_>>();
        out.push(format!(
            "{} {} once the import is done. This server fetches {} from {}.",
            plural(fetch, "file"),
            if fetch == 1 { "follows" } else { "follow" },
            if fetch == 1 { "it" } else { "them" },
            hosts.join(", ")
        ));
    }
    if all > 0 {
        out.push(format!(
            "{here} of {} {} here.{}",
            plural(all, "file"),
            if all == 1 { "is" } else { "are" },
            if waiting > 0 {
                " The rest is being fetched, which may take hours. You can leave this page."
            } else {
                ""
            }
        ));
        for m in missing {
            let n = number(&m["files"]);
            out.push(format!(
                "{} at {} did not come, as {}:",
                plural(n, "file"),
                visible(s(&m["host"])),
                visible(s(&m["why"]))
            ));
            let names = list(&m["names"]);
            out.extend(names.iter().map(|v| visible(s(v))));
            if let Some(extra @ 1..) = n.checked_sub(names.len() as u64) {
                out.push(format!("and {extra} more"));
            }
        }
        if waiting == 0 && !missing.is_empty() {
            out.push("To try these again, import the same file once more: only what is missing comes in.".into());
        }
    }
    if !list(&found["left"]).is_empty() {
        out.push("These do not come along:".into());
        out.extend(list(&found["left"]).iter().map(|v| visible(s(v))));
    }
    out
}

fn review_text(value: &str) -> String {
    if value.is_empty() {
        "It has no text.".into()
    } else {
        visible(value)
    }
}

// The status endpoint also returns the last finished import on every visit.
// Only invalidate the lists for a transfer we actually saw in progress.
fn import_finished(data: &mut Value, status: &str, team: bool) -> bool {
    if matches!(status, "queued" | "running") {
        data["importPending"] = json!(true);
        return false;
    }
    if data["importPending"] != true {
        return false;
    }
    data["importPending"] = json!(false);
    if status != "done" {
        return false;
    }
    if team && let Some(fields) = data.as_object_mut() {
        fields.remove("teams");
    }
    true
}

#[test]
fn completed_transfer_refreshes_lists_once_without_reloading_a_review() {
    let mut data = json!({"teams":{"teams":[]}});
    assert!(!import_finished(&mut data, "done", true));
    assert!(!import_finished(&mut data, "checked", true));
    assert!(!import_finished(&mut data, "queued", true));
    assert!(!import_finished(&mut data, "failed", true));
    assert!(!import_finished(&mut data, "done", true));
    assert!(!import_finished(&mut data, "running", false));
    assert!(import_finished(&mut data, "done", false));
    assert!(data.get("teams").is_some());
    assert!(!import_finished(&mut data, "running", true));
    assert!(import_finished(&mut data, "done", true));
    assert!(data.get("teams").is_none());
    assert!(!import_finished(&mut data, "done", true));
}

impl Page {
    fn review_work(&self, c: &Value, cx: &Ctx<Page>) -> View {
        let mut body = col().gap(px(6.));
        for group in list(&c["shown"]) {
            body = body.child(self.heading(format!("{}:", visible(s(&group["label"])))));
            for title in list(&group["items"]) {
                body = body.child(self.help(visible(s(title))));
            }
        }
        for (key, texts, title) in [
            (
                "schedules",
                "scheduleTexts",
                "These scheduled tasks run again here. Once the import is done, delete them on the old server, or they run on both:",
            ),
            (
                "activeTriggers",
                "activeTriggerTexts",
                "These triggers make tasks for your agents when their event is published:",
            ),
            (
                "activeSteps",
                "activeStepTexts",
                "These workflow steps make tasks for your agents when their workflow runs, which a scheduled task may start:",
            ),
            (
                "completedTasks",
                "completedTaskTexts",
                "These tasks are here already, from an older file. From now on each starts something, and its agent is told this in addition:",
            ),
            (
                "completedWorkspaces",
                "",
                "These workspaces are here already, and get settings from this file:",
            ),
        ] {
            if list(&c[key]).is_empty() {
                continue;
            }
            body = body.child(self.heading(title));
            for (i, t) in list(&c[key]).iter().enumerate() {
                let mut label = visible(s(t));
                if let Some(value) = c[texts][i].as_str() {
                    if key == "schedules"
                        && let Some(time) = c["scheduleTimes"][i].as_str().filter(|v| !v.is_empty())
                    {
                        label.push_str(&format!(" ({})", visible(time)));
                    }
                    let k = format!("text-{key}-{i}");
                    let open = self.checked(&k, false);
                    body = body.child(self.toggle(&k, &label, open, cx));
                    if open {
                        body = body.child(self.help(review_text(value)));
                    }
                } else {
                    body = body.child(self.help(label));
                }
            }
        }
        body
    }

    pub fn export(&self, team: Option<&str>, cx: &Ctx<Page>) -> View {
        let kind = if team.is_some() { "team" } else { "account" };
        if list(&self.data["user"]["exportsOff"])
            .iter()
            .any(|v| v == kind)
        {
            return self.help("The admin of this server has switched this export off. Ask them if you need your data.");
        }
        let team = team.map(str::to_string);
        self.action(
            if self.path == "/no-organization" {
                ui::forms::Action::Secondary
            } else {
                ui::forms::Action::Export
            },
            false,
            if self.pending_label == Some("export") {
                "Preparing…"
            } else if team.is_some() {
                "Export the team"
            } else {
                "Export my data"
            },
            cx,
            move |page, _, cx| {
                let route = page.path.clone();
                let folder = std::env::home_dir().unwrap_or_else(|| PathBuf::from("."));
                let pick =
                    cx.prompt_for_new_path(&folder, Some(&format!("agentrq-{kind}.json.gz")));
                let req = match &team {
                    Some(id) => r::get_data_kind_export("team").query("of", id),
                    None => r::get_account_export(),
                };
                cx.spawn(async move |page, cx| {
                    let choice = picked(pick.await);
                    let _ = page.update(cx, |p, cx| {
                        if p.path != route {
                            return;
                        }
                        let path = match choice {
                            Ok(Some(path)) => path,
                            Ok(None) => return,
                            Err(message) => {
                                p.error = message;
                                cx.notify();
                                return;
                            }
                        };
                        if p.busy {
                            p.error =
                                "The export was not started: the page was busy. Try again.".into();
                            cx.notify();
                            return;
                        }
                        p.run(
                            move |api, account| async move {
                                let reply = if account.is_empty() {
                                    req
                                } else {
                                    req.account(&account)
                                }
                                .response(&api)
                                .await?;
                                crate::attachment::save(&path, &reply.body)?;
                                Ok(json!(
                                    reply
                                        .notes
                                        .iter()
                                        .map(|n| n.text.clone())
                                        .collect::<Vec<_>>()
                                ))
                            },
                            |p, notes, _| {
                                p.message = format!(
                                    "Export saved. {}",
                                    list(&notes).iter().map(s).collect::<Vec<_>>().join(" ")
                                )
                            },
                            cx,
                        );
                        if p.busy {
                            p.pending_label = Some("export");
                        }
                        cx.notify()
                    });
                })
                .detach();
            },
        )
    }
    fn upload(
        &mut self,
        team: bool,
        bytes: Arc<Vec<u8>>,
        approval: Option<String>,
        cx: &mut Ctx<Page>,
    ) {
        let saved = bytes.clone();
        // The first upload only asks what the file holds.
        let write = approval.is_some();
        self.execute(
            write,
            move |api, account| async move {
                macro_rules! send {
                    ($req:expr) => {{
                        let mut req = $req.limits(bytes.len() as u64, MAX_LIMIT);
                        if !account.is_empty() {
                            req = req.account(&account)
                        }
                        if let Some(key) = approval {
                            req = req.query("confirm", true).query("approval", key)
                        }
                        match req.send(&api).await {
                            Ok(v)=>serde_json::to_value(v)?,
                            Err(Error::Http(code,body))=>json!({"refusal":refusal(code,&body)}),
                            Err(e)=>return Err(e),
                        }
                    }};
                }
                let response = if team {
                    send!(r::post_data_kind_import("team", (*bytes).clone()))
                } else {
                    send!(r::post_account_import((*bytes).clone()))
                };
                Ok(response)
            },
            |_, _, _| {},
            move |p, mut v, _| {
                if p.upload_bytes.is_some() && keep_review(&mut p.data["import"], &v) {
                    return;
                }
                if v["maxBytes"].is_null() {
                    v["maxBytes"] = p.data["import"]["maxBytes"].clone();
                }
                p.choices
                    .retain(|k, _| !k.starts_with("text-") && k != "texts");
                // A small import may already be done in the confirmation reply.
                p.data["importPending"] = json!(p.upload_bytes.is_some());
                p.upload_bytes = (v["import"]["status"] == "checked").then_some(saved);
                p.data["import"] = v;
            },
            cx,
        )
    }
    pub fn import(&mut self, team: bool, cx: &mut Ctx<Page>) -> View {
        let req = if team {
            r::get_data_kind_import("team")
        } else {
            r::get_account_import()
        };
        let Some(result) = self.read("import", json!({}), request!(req), cx) else {
            return self.wait(cx);
        };
        let last = &result["import"];
        let ended = recent(last, chrono::Utc::now());
        let waiting = number(&last["files"]["waiting"]);
        let date = local_time(s(&last["finishedAt"]), "%b %-d, %H:%M");
        let limit = result["maxBytes"]
            .as_u64()
            .unwrap_or(DEFAULT_LIMIT)
            .min(MAX_LIMIT);
        let mut body = col().gap(px(12.));
        let status = s(&last["status"]);
        if import_finished(&mut self.data, status, team) {
            let page = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = page.update(cx, |p, cx| {
                    if team {
                        p.refresh_teams(cx);
                    } else {
                        p.refresh_workspaces(cx);
                    }
                    cx.notify();
                });
            });
        }
        let c = &last["counts"];
        let lines = summary(c);
        let plan = self.upload_bytes.is_some();
        let held = visible(s(&c["heldBack"]));
        if !team {
            body=body.child(ui::typography::Style::Help.text(format!("Bring in a file that Export my data downloaded, from this server or another. What is in your account stays. Your first import brings in everything in the file; after that, a file brings in only what was made after the file you imported last was exported. Imports take up to {} MB.",limit>>20), self.p))
                .child(ui::typography::Style::Help.text("Tasks and Pano docs can be in only one account on this server. If you imported them into another account here, delete that account first.",self.p));
        }
        if let Some(message) = result["refusal"].as_str() {
            body = body.child(self.heading(message.to_owned()));
        }
        if plan {
            body = body.child(self.heading("What this import does"));
            let none = number(&c["tasks"]) == 0 && number(&c["panoDocs"]) == 0;
            if none && !held.is_empty() {
                body = body.child(
                    self.heading(format!("No task or Pano doc of this file comes in. {held}")),
                );
            }
            body = body.child(self.heading(if lines.is_empty() {
                "This file brings in nothing new."
            } else {
                "This file brings in:"
            }));
            for line in lines {
                body = body.child(self.help(format!("• {line}")));
            }
            if !none && !held.is_empty() {
                body = body.child(self.help(held.clone()));
            }
            body = body.child(self.review_work(c, cx));
        } else if matches!(status, "running" | "queued") {
            body=body.child(self.help("Your import is under way. You can leave this page. If the server restarts meanwhile, it goes on by itself, after up to 5 minutes."));
        } else if ended && status == "done" {
            let result = if lines.is_empty() {
                "nothing was new".into()
            } else {
                lines.join(", ")
            };
            body =
                body.child(self.help(format!("Your import of {} is done: {result}. {held}", date)));
        } else if ended && status == "failed" {
            body = body.child(self.heading(format!(
                "Your import of {} brought nothing in.{}",
                date,
                if list(&last["reasons"]).is_empty() {
                    " It failed on our side: try again."
                } else {
                    ""
                }
            )));
        }
        if number(&c["tasks"]) > 0 && plan {
            let exception = if list(&c["schedules"]).is_empty() {
                ""
            } else {
                ", but for the scheduled tasks above,"
            };
            body=body.child(self.help(format!("Tasks come in with all their messages. Finished ones stay finished and open ones come in blocked, so{exception} no agent starts one because of this import. Your agents can still look up any of them and read it: import only a file that you, or somebody you trust, exported.")));
        }
        if plan
            && [
                "agentTexts",
                "completedTaskTexts",
                "scheduleTexts",
                "activeTriggerTexts",
                "activeStepTexts",
            ]
            .iter()
            .any(|k| !list(&c[*k]).is_empty())
        {
            body=body.child(self.heading("Open each to read what your agents are told. Import it only if you know what it says."));
        }
        let files = file_report(
            if plan || ended {
                &c["files"]
            } else {
                &Value::Null
            },
            if !plan && (ended || waiting > 0) {
                &last["files"]
            } else {
                &Value::Null
            },
        );
        if !files.is_empty() {
            body = body.child(self.heading("Attachments and files of Pano docs:"));
        }
        for line in files {
            body = body.child(self.help(line));
        }
        if plan && number(&c["unchanged"]) > 0 {
            body = body.child(self.help(format!(
                "Left as they are: {} {}.",
                plural(number(&c["unchanged"]), "record"),
                if team {
                    "already in the team"
                } else {
                    "older than the file you imported last, or already in your account"
                }
            )));
        }
        if plan && !list(&c["skipped"]).is_empty() {
            body = body.child(self.heading("Left out:"));
            for why in list(&c["skipped"]) {
                body = body.child(self.help(visible(s(why))));
            }
            if !team {
                body = body.child(self.heading(if held.is_empty() {
                    "What this import leaves out cannot be imported later."
                } else {
                    "Of what is left out, only what is in another account can be imported later."
                }));
            }
        }
        if plan || ended {
            for (i, note) in list(&last["notes"])
                .iter()
                .chain(list(&last["reasons"]))
                .chain(list(&last["addOnNotes"]))
                .enumerate()
            {
                let mut entry =
                    row().child(self.help(visible(note.as_str().unwrap_or(s(&note["text"])))));
                if let Some((path, label)) = note_link(note) {
                    let path = path.to_owned();
                    let title = visible(label);
                    entry = entry.child(
                        ui::rows::pressable(format!("import-note-{i}"), title.clone(), self.p)
                            .role(gpui::Role::Link)
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::BOLD)
                            .underline()
                            .child(title)
                            .on_click(cx.listener(move |p, _, _, cx| p.go(&path, cx))),
                    );
                }
                body = body.child(entry);
            }
        }
        if let Some(bytes) = self.upload_bytes.clone() {
            let approval = s(&last["approval"]).to_owned();
            let texts = list(&last["counts"]["agentTexts"]);
            if !texts.is_empty() {
                body = body.child(self.heading(
                    "Your agents can read these texts by themselves, in any task from now on:",
                ));
            }
            let mut groups = std::collections::BTreeMap::new();
            for (at, entry) in texts.iter().enumerate() {
                groups
                    .entry(s(&entry["kind"]))
                    .or_insert_with(Vec::new)
                    .push((at, entry));
            }
            for (kind, items) in groups {
                let label = match kind {
                    "workspace" => "Workspaces and their missions",
                    "note" => "What a workspace has its agent do after each task",
                    "memory" => "Memories",
                    "skill" => "Files of skills",
                    "preset" => "Presets",
                    "panoDoc" => "Pano docs",
                    "event" => "What events ask of who publishes them",
                    "workflow" => "Descriptions of workflows",
                    other => other,
                };
                let group = format!("text-kind-{kind}");
                let expanded = self.checked(&group, false);
                body = body.child(self.toggle(
                    &group,
                    &format!("{} ({})", visible(label), items.len()),
                    expanded,
                    cx,
                ));
                if !expanded {
                    continue;
                }
                let page = format!("text-page-{kind}");
                let shown = self
                    .choices
                    .get(&page)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(100usize);
                for &(at, entry) in items.iter().take(shown) {
                    let key = format!("text-{at}");
                    let open = self.checked(&key, false);
                    let label = visible(s(&entry["title"]));
                    let file = bytes.clone();
                    let token = approval.clone();
                    let fetch = entry["text"].is_null();
                    body =
                        body.child(
                            ui::rows::pressable(format!("import-text-{at}"), label.clone(), self.p)
                                .aria_expanded(open)
                                .gap(px(6.))
                                .child(if open { "▾" } else { "▸" })
                                .child(label)
                                .on_click(cx.listener(move |p, _, _, cx| {
                                    if p.busy {
                                        return;
                                    }
                                    p.choices.insert(key.clone(), (!open).to_string());
                                    if !open && fetch {
                                        let query = |req: client::api::Request<r::ImportResult>| {
                                            req.limits(file.len() as u64, MAX_LIMIT)
                                                .query("text", at)
                                                .query("approval", &token)
                                        };
                                        let done =
                                            move |p: &mut Page, v: Value, _: &mut Ctx<Page>| {
                                                p.data["import"]["import"]["counts"]["agentTexts"]
                                                    [at]["text"] = v["text"].clone();
                                            };
                                        if team {
                                            let req =
                                                r::post_data_kind_import("team", (*file).clone())
                                                    .limits(file.len() as u64, MAX_LIMIT)
                                                    .query("text", at)
                                                    .query("approval", &token);
                                            p.run(request!(req), done, cx)
                                        } else {
                                            p.run(
                                                request!(query(r::post_account_import(
                                                    (*file).clone()
                                                ))),
                                                done,
                                                cx,
                                            )
                                        }
                                    }
                                    cx.notify();
                                })),
                        );
                    if open {
                        body = body.child(
                            gpui::div()
                                .id(("import-body", at))
                                .max_h(px(192.))
                                .overflow_y_scroll()
                                .child(self.help(if let Some(text) = entry["text"].as_str() {
                                    review_text(text)
                                } else if self.busy {
                                    "Reading it from your file…".into()
                                } else {
                                    format!(
                                        "{}. Close it and open it again to try once more.",
                                        if self.error.is_empty() {
                                            "It was not read"
                                        } else {
                                            &self.error
                                        }
                                    )
                                })),
                        )
                    }
                }
                if items.len() > shown {
                    body = body.child(self.button("Show more", cx, move |p, _, _| {
                        p.choices.insert(page.clone(), (shown + 100).to_string());
                    }))
                }
            }
            return ui::confirmation::Confirmation::new(
                ui::confirmation::Variant::Neutral,
                if team { "Import a team" } else { "Import data" },
                self.p,
                self.tight,
            )
            .prompt(
                body,
                if self.busy { "Starting…" } else { "Import" },
                self.busy,
                cx,
                |p, _| {
                    if p.busy {
                        return;
                    }
                    p.choices
                        .retain(|k, _| !k.starts_with("text-") && k != "texts");
                    p.upload_bytes = None;
                    p.invalidate("import");
                },
                move |p, cx| {
                    if !p.busy {
                        p.upload(team, bytes.clone(), Some(approval.clone()), cx)
                    }
                },
            );
        }

        if matches!(status, "running" | "queued") || waiting > 0 {
            if !self.demo && self.error.is_empty() && self.data["followingImport"] != true {
                self.data["followingImport"] = json!(true);
                let delay = if matches!(status, "running" | "queued") {
                    3
                } else {
                    15
                };
                cx.spawn(async move |page, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(delay))
                        .await;
                    let _ = page.update(cx, |p, cx| {
                        p.data["followingImport"] = json!(false);
                        if !p.busy && p.upload_bytes.is_none() && p.error.is_empty() {
                            p.invalidate("import");
                        }
                        cx.notify()
                    });
                })
                .detach();
            }
            body = body
                .child(self.button("Refresh", cx, |p, _, _| {
                    p.invalidate("import");
                }))
                .when(!team && waiting > 0, |d| {
                    d.child(self.button("Stop fetching", cx, |p, _, cx| {
                        p.run(
                            request!(r::post_account_import_files_stop()),
                            |p, v, _| p.data["import"] = v,
                            cx,
                        )
                    }))
                });
        }
        let action = self.action(
            ui::forms::Action::Import,
            self.busy || matches!(status, "running" | "queued"),
            if self.busy {
                "Checking…"
            } else if team {
                "Import a team"
            } else {
                "Import data"
            },
            cx,
            move |page, _, cx| {
                let route = page.path.clone();
                let pick = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: None,
                });
                cx.spawn(async move |page, cx| {
                    let paths = match picked(pick.await) {
                        Ok(paths) => paths,
                        Err(message) => {
                            let _ = page.update(cx, |p, cx| {
                                if p.path == route {
                                    p.error = message;
                                    cx.notify();
                                }
                            });
                            return;
                        }
                    };
                    if let Some(path) = paths.and_then(|mut paths| paths.pop()) {
                        let data = cx
                            .background_executor()
                            .spawn(async move { bounded(std::fs::File::open(path)?, limit) })
                            .await;
                        let _ = page.update(cx, |p, cx| {
                            if p.path != route {
                                return;
                            }
                            match data {
                                Ok(bytes) => p.upload(team, Arc::new(bytes), None, cx),
                                Err(Error::TooLarge) => p.error = TOO_LARGE.into(),
                                Err(e) => p.error = e.to_string(),
                            }
                            cx.notify()
                        });
                    }
                })
                .detach()
            },
        );
        if !team && !self.tight {
            gpui::div()
                .flex()
                .items_center()
                .gap(px(24.))
                .child(body.flex_1().min_w_0().gap(px(8.)))
                .child(action)
        } else {
            body.child(action.justify_end())
        }
    }
}
#[test]
fn refuses_oversize_before_upload() {
    assert_eq!(bounded(&b"abc"[..], 3).unwrap(), b"abc");
    assert!(matches!(bounded(&b"abcd"[..], 3), Err(Error::TooLarge)))
}

#[test]
fn preview_exposes_controls() {
    assert_eq!(
        visible("a\r\nb\t\u{202e}\u{200b}\0\u{fe0f}"),
        "a\nb\t[U+202E][U+200B][U+0000]\u{fe0f}"
    );
}

#[test]
fn checked_archive_text_is_a_string_for_both_endpoints() {
    for text in ["", "Review this\n\u{202e}"] {
        let wire = json!({"text": text});
        let account: r::ImportResult = serde_json::from_value(wire.clone()).unwrap();
        let team: r::AccountImportResponse = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(json!(account), wire);
        assert_eq!(json!(team), wire);
    }
}

#[test]
fn import_summary_counts_existing_work_separately() {
    assert!(summary(&Value::Null).is_empty());
    assert_eq!(
        summary(
            &json!({"tasks":1,"memories":2,"completedTasks":["abc"],"completedWorkspaces":["w"],"files":{"fetch":3},"addOns":[{"label":"extra","count":2}]})
        ),
        [
            "1 task",
            "2 memories",
            "what 1 task here starts when done",
            "settings of 1 workspace here",
            "3 files fetched afterwards",
            "extra: 2"
        ]
    );
    assert_eq!(review_text(""), "It has no text.");
    assert_eq!(review_text("a\u{200b}"), "a[U+200B]");
}
#[test]
fn retry_files_only_after_transfers_end() {
    let found = json!({"fetch":1,"from":["host"],"left":["private"]});
    assert_eq!(
        file_report(&found, &Value::Null),
        [
            "1 file follows once the import is done. This server fetches it from host.",
            "These do not come along:",
            "private"
        ]
    );
    let mut now = json!({"waiting":1,"in":2,"missing":[{"host":"a","why":"expired","files":2,"names":["b"]}]});
    let lines = file_report(&found, &now);
    assert!(lines[0].starts_with("2 of 5 files"));
    assert_eq!(
        &lines[1..4],
        ["2 files at a did not come, as expired:", "b", "and 1 more"]
    );
    assert!(!lines.join("").contains("try these"));
    now["waiting"] = json!(0);
    assert!(file_report(&found, &now).join("").contains("try these"));
}

#[test]
fn import_failure_and_expiry() {
    let moving = "everything you have is being moved from or to this organization: try again when that is done";
    let body = json!({"error":{"code":409, "message":moving}});
    assert_eq!(refusal(409, &body), moving);
    assert_eq!(explain(Error::Http(409, body)), moving);
    assert_eq!(refusal(413, &Value::Null), TOO_LARGE);
    assert_eq!(
        refusal(422, &json!({"error":{"reasons":["a","b"]}})),
        "This file cannot be imported.\n• a\n• b"
    );
    assert_eq!(
        refusal(
            429,
            &json!({"error":{"message":"Slow down","retryAt":"noon"}})
        ),
        "Slow down. Try again after noon."
    );
    let last = json!({"finishedAt":"2026-01-01T00:00:00Z"});
    let now = "2026-01-08T00:00:00Z"
        .parse::<chrono::DateTime<chrono::Utc>>()
        .unwrap();
    assert!(recent(&last, now));
    assert!(!recent(&last, now + chrono::Duration::seconds(1)));
    assert!(!recent(&Value::Null, now));
    assert!(!local_time(s(&last["finishedAt"]), "%b %-d").is_empty());
}
