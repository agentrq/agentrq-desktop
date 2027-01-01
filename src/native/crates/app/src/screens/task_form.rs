// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V027 · One draft for the parent form. Only its delivery target changes.
use super::*;
use crate::shell::preferences::AccountClock;
use chrono::Datelike;
use chrono::{Local, TimeZone, Timelike};
use ui::forms::{
    Choice, ClockInput, Clocked, DateInput, Dated, Schedule, SegmentStyle, Select, SelectKind,
    segmented,
};
use ui::tooltip::{Hint, Side};
pub(super) const CHOICE: [(&str, &str); 4] = [
    ("Agent", "chosenAgent"),
    ("Model", "chosenModel"),
    ("Effort", "chosenEffort"),
    ("Mode", "chosenMode"),
];

fn cron(value: Schedule) -> Result<String, &'static str> {
    let now = Local::now();
    let (stamp, days) = match value {
        Schedule::None => return Ok(String::new()),
        Schedule::Once(dt) => {
            let utc = Local
                .from_local_datetime(&dt)
                .single()
                .ok_or("Choose an unambiguous local time.")?
                .to_utc();
            return Ok(utc.format("%-M %-H %-d %-m *").to_string());
        }
        Schedule::Daily(t) => (t, None),
        Schedule::Weekly { time, days } => (time, Some(days)),
    };
    let local = now.date_naive().and_time(stamp);
    let utc = Local
        .from_local_datetime(&local)
        .single()
        .ok_or("Choose an unambiguous local time.")?
        .to_utc();
    let delta = (utc.date_naive() - local.date()).num_days();
    let suffix = days.map_or("*".to_string(), |days| {
        (0..7)
            .filter(|&i| days[i])
            .map(|i| (i as i64 + delta).rem_euclid(7).to_string())
            .collect::<Vec<_>>()
            .join(",")
    });
    if suffix.is_empty() {
        return Err("Select a weekday.");
    }
    Ok(format!("{} {} * * {suffix}", utc.minute(), utc.hour()))
}
const FREQUENCIES: [(&str, &str); 10] = [
    ("15min", "Every 15 mins"),
    ("30min", "Every 30 mins"),
    ("hourly", "Hourly"),
    ("2hour", "Bi-hourly"),
    ("12hour", "Twice a day"),
    ("daily", "Daily"),
    ("weekly", "Weekly"),
    ("monthly", "Monthly"),
    ("custom", "Custom..."),
    ("saved", "As saved"),
];

fn strategy(saved: &str) -> &'static str {
    if saved.is_empty() {
        "none"
    } else if scheduled_task_instances::one_time(saved) {
        "onetime"
    } else {
        "repeated"
    }
}
fn frequency_line(
    preset: &str,
    time: &str,
    days: &str,
    saved: &str,
    now: chrono::DateTime<Local>,
) -> Option<String> {
    match preset {
        "saved" => return Some(saved.to_owned()),
        "15min" => return Some("*/15 * * * *".into()),
        "30min" => return Some("*/30 * * * *".into()),
        "hourly" => return Some("0 * * * *".into()),
        "2hour" => return Some("0 */2 * * *".into()),
        _ => {}
    }
    let stamp = chrono::NaiveTime::parse_from_str(time, "%H:%M").ok()?;
    let local = now.date_naive().and_time(stamp);
    let utc = |dt| Local.from_local_datetime(&dt).single().map(|d| d.to_utc());
    let first = utc(local)?;
    let h = first.hour();
    let minute = first.minute();
    let tail = match preset {
        "12hour" => {
            let h2 = utc(local.checked_add_signed(chrono::Duration::hours(12))?)?.hour();
            format!("{},{} * * *", h.min(h2), h.max(h2))
        }
        "weekly" => format!("{h} * * {}", first.weekday().num_days_from_sunday()),
        "monthly" => format!("{h} {} * *", utc(local.with_day(1)?)?.day()),
        "daily" => format!("{h} * * *"),
        "custom" => {
            let mut selected = std::collections::BTreeSet::new();
            for weekday in days.chars() {
                let offset = i64::from(weekday.to_digit(10)?)
                    - i64::from(local.weekday().num_days_from_sunday());
                let date = utc(local.checked_add_signed(chrono::Duration::days(offset))?)?;
                selected.insert(date.weekday().num_days_from_sunday().to_string());
            }
            if selected.is_empty() {
                return None;
            }
            format!(
                "{h} * * {}",
                selected.into_iter().collect::<Vec<_>>().join(",")
            )
        }
        _ => return None,
    };
    Some(format!("{minute} {tail}"))
}
/// The date and time typed for one run. A date picked before a time starts
/// at midnight.
fn one_time_value(date: &str, time: &str) -> String {
    let time = if time.is_empty() { "00:00" } else { time };
    format!("{date}T{time}")
}
#[test]
fn a_date_alone_starts_at_midnight() {
    assert_eq!(one_time_value("2027-01-02", ""), "2027-01-02T00:00");
    assert_eq!(one_time_value("2027-01-02", "09:30"), "2027-01-02T09:30");
    assert_eq!(one_time_value("", ""), "T00:00");
}
fn schedule_line(t: &Desktop, original: &Value, cx: &Cx) -> Option<String> {
    let saved = string(original, "cronSchedule");
    let form = base(&t.path);
    match t.work.get("schedule-mode") {
        "none" => Some(String::new()),
        "onetime" => {
            let raw = one_time_value(
                &t.work.value("Launch date", cx),
                &t.work.value("Launch time", cx),
            );
            let date = chrono::NaiveDateTime::parse_from_str(&raw, "%Y-%m-%dT%H:%M").ok()?;
            if strategy(saved) == "onetime"
                && scheduled_task_instances::due(original).is_some_and(|v| {
                    v.with_timezone(&Local).format("%Y-%m-%dT%H:%M").to_string() == raw
                })
            {
                return Some(saved.into());
            }
            let mut result = cron(Schedule::Once(date)).ok()?;
            if !string(original, "missedAt").is_empty() && result == saved {
                result.pop();
                result.push('?');
            }
            Some(result)
        }
        "repeated" => {
            let preset = &t.work.schedules.get(form)?.read(cx).selected()?.id;
            frequency_line(
                preset,
                &t.work.value("Repeat time", cx),
                t.work.or("active-days", "12345"),
                saved,
                Local::now(),
            )
        }
        _ => Some(saved.to_owned()),
    }
}
fn toggle_day(days: &str, day: char) -> String {
    if !days.contains(day) {
        format!("{days}{day}")
    } else if days.len() == 1 {
        days.into()
    } else {
        days.replace(day, "")
    }
}
#[test]
fn task_schedule_strategies() {
    assert_eq!(strategy(""), "none");
    assert_eq!(strategy("30 5 1 2 *"), "onetime");
    assert_eq!(strategy("0 9 * * *"), "repeated");
    assert_eq!(toggle_day("1", '1'), "1");
    assert_eq!(toggle_day("12", '1'), "2");
    assert_eq!(toggle_day("12", '3'), "123");
    let now = Local.with_ymd_and_hms(2026, 5, 6, 12, 0, 0).unwrap();
    let line = |preset, time, days| frequency_line(preset, time, days, "0 11 * * MON", now);
    assert_eq!(line("saved", "", "").unwrap(), "0 11 * * MON");
    for (i, (id, _)) in FREQUENCIES.iter().enumerate() {
        let result = line(id, "09:00", "135").unwrap();
        assert_eq!(result.split_whitespace().count(), 5);
        if i < 4 {
            assert_eq!(
                result,
                ["*/15 * * * *", "*/30 * * * *", "0 * * * *", "0 */2 * * *"][i]
            )
        }
        if *id == "custom" {
            assert_eq!(result.matches(',').count(), 2)
        }
        if *id == "12hour" {
            assert_eq!(result.matches(',').count(), 1)
        }
    }
    assert_eq!(line("daily", "25:00", ""), None);
    assert_eq!(line("custom", "09:00", ""), None);
    assert_eq!(line("bad", "09:00", ""), None);
}
fn back_path(previous: Option<&str>, root: &str, scheduled: bool) -> String {
    if let Some(prev) = previous
        && (base(prev).ends_with("/board")
            || base(prev).ends_with("/kanban")
            || base(prev) == format!("/workspaces/{root}") && !scheduled)
    {
        return prev.into();
    }
    format!(
        "/workspaces/{root}{}",
        if scheduled { "?scheduled=true" } else { "" }
    )
}
fn attach(t: &mut Desktop, _: &mut Window, cx: &mut Cx) {
    let picker = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    let path = base(&t.path).to_string();
    let session = t.work.session.clone();
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = picker.await {
            let _ = this.update(cx, |t, cx| {
                if Rc::ptr_eq(&session, &t.work.session) {
                    let files = paths.into_iter().map(Upload::File).collect();
                    take_files(t, path, files, cx);
                }
            });
        }
    })
    .detach()
}
const MB: u64 = 1 << 20;
/// What a server that says no limits takes: one file, and one request.
const OLDER_LIMITS: (u64, u64) = (3 * MB, 4 * MB);
fn upload_size(file: &Upload) -> u64 {
    match file {
        Upload::File(path) => path.metadata().map_or(0, |m| m.len()),
        Upload::Pasted(image) => image.bytes.len() as u64,
        Upload::Stored { data, .. } => data.len() as u64 / 4 * 3,
    }
}
/// The picked files the server takes, in their order, and why not the others,
/// in the web's words.
fn fitting(picked: Vec<Upload>, held: &[Upload], limits: (u64, u64)) -> (Vec<Upload>, Vec<String>) {
    let (file_bytes, request_bytes) = limits;
    // The words of the request need room too.
    let room = request_bytes.saturating_sub(MB / 4);
    let encoded = |size: u64| size.div_ceil(3) * 4;
    let mut taken: u64 = held.iter().map(|f| encoded(upload_size(f))).sum();
    let in_mb = |bytes: u64| (bytes as f64 / MB as f64 * 10.).ceil() / 10.;
    let mut fits = vec![];
    let mut refused = vec![];
    for file in picked {
        let (name, size) = (file.name(), upload_size(&file));
        if size > file_bytes {
            refused.push(format!(
                "\"{name}\" is {} MB. A file may be at most {} MB here.",
                in_mb(size),
                in_mb(file_bytes)
            ));
        } else if taken + encoded(size) > room {
            refused.push(format!(
                "\"{name}\" does not fit: the files of one message may be about {} MB together. Send it in another message.",
                room * 3 / 4 / MB
            ));
        } else {
            taken += encoded(size);
            fits.push(file);
        }
    }
    (fits, refused)
}
fn hold(t: &mut Desktop, form: String, picked: Vec<Upload>, limits: (u64, u64), cx: &mut Cx) {
    let held = t.work.files.entry(form).or_default();
    let (fits, refused) = fitting(picked, held, limits);
    held.extend(fits);
    if !refused.is_empty() {
        t.toast = Some(refused.join(" "));
    }
    cx.notify()
}
/// Adds files to the new task's, refusing at once what the server would refuse
/// when the task is sent.
pub(super) fn take_files(t: &mut Desktop, form: String, picked: Vec<Upload>, cx: &mut Cx) {
    let api = cx
        .try_global::<terminal::SessionClient>()
        .map(|s| s.0.clone());
    let Some(api) = api.filter(|_| !t.demo) else {
        return hold(t, form, picked, OLDER_LIMITS, cx);
    };
    let session = t.work.session.clone();
    cx.spawn(async move |this, cx| {
        let user = cx
            .background_executor()
            .spawn(async move {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .ok()?;
                rt.block_on(r::get_auth_user().send(&api)).ok()
            })
            .await;
        let stated = user.and_then(|u| u.attachment_limits);
        let limit = |v: Option<i64>, older: u64| v.map_or(older, |v| v.max(0) as u64);
        let limits = stated.map_or(OLDER_LIMITS, |l| {
            (
                limit(l.file_bytes, OLDER_LIMITS.0),
                limit(l.request_bytes, OLDER_LIMITS.1),
            )
        });
        let _ = this.update(cx, |t, cx| {
            if Rc::ptr_eq(&session, &t.work.session) {
                hold(t, form, picked, limits, cx)
            }
        });
    })
    .detach()
}
#[test]
fn a_file_the_server_would_refuse_is_left_out_with_its_reason() {
    let file = |bytes: usize| Upload::Stored {
        name: "a.bin".into(),
        mime: "application/octet-stream".into(),
        data: "A".repeat(bytes / 3 * 4).into(),
    };
    let limits = (2 * MB, 3 * MB);
    let (fits, refused) = fitting(vec![file(3 * MB as usize)], &[], limits);
    assert!(fits.is_empty());
    assert_eq!(
        refused,
        ["\"a.bin\" is 3 MB. A file may be at most 2 MB here."]
    );
    let (fits, refused) = fitting(vec![file(MB as usize); 3], &[], limits);
    assert_eq!(fits.len(), 2);
    assert!(refused[0].starts_with("\"a.bin\" does not fit"));
    let (fits, _) = fitting(vec![file(MB as usize)], &fits, limits);
    assert!(fits.is_empty());
}
fn normalized(v: &Value, key: &str) -> Value {
    match key {
        "allowAllCommands" | "clearContext" => json!(v[key] == true),
        _ => json!(string(v, key)),
    }
}
fn changes(original: &Value, latest: &Value, mine: &Value) -> Result<Value, String> {
    let mut patch = json!({});
    for key in mine.as_object().unwrap().keys() {
        let old = normalized(original, key);
        let current = normalized(latest, key);
        if old == mine[key] {
            continue;
        }
        if old != current && mine[key] != current {
            return Err(key.clone());
        }
        patch[key] = mine[key].clone();
    }
    for (field, others) in [
        ("allowAllCommands", &["assignee", "cronSchedule"][..]),
        (
            "assignee",
            &["allowAllCommands", "chosenAgent", "clearContext"][..],
        ),
        ("cronSchedule", &["allowAllCommands"][..]),
    ] {
        if patch.get(field).is_some() {
            for k in others {
                if normalized(original, k) != normalized(latest, k) {
                    return Err(k.to_string());
                }
            }
        }
    }
    Ok(patch)
}
/// Who can take a new task, as the web lists them: the workspace and its forks,
/// each with what its agent is on, then a fork made with the task.
fn takers(board: &Board, root: &str) -> Vec<(String, String, String)> {
    let parent = board.space(root);
    let mut family: Vec<&Space> = board
        .spaces
        .iter()
        .filter(|w| (w.id == root || w.parent == root) && !board.archived.contains(&w.id))
        .collect();
    family.sort_by_key(|w| w.parent == root);
    let mut takers: Vec<_> = family
        .into_iter()
        .map(|w| {
            let name = parent.filter(|_| w.parent == root).map_or_else(
                || sidebar::sidebar_name(&w.name),
                |parent| sidebar::short_name(w, parent),
            );
            let current = w.overview.as_ref().and_then(|o| o.current.as_ref());
            let detail = match current {
                Some(task) => task.title.clone(),
                None if w.connected => "Free".into(),
                None => "No agent running".into(),
            };
            (w.id.clone(), name, detail)
        })
        .collect();
    let can_fork = parent.is_some_and(|w| w.parent.is_empty() && !board.archived.contains(&w.id));
    if can_fork {
        takers.push(("new".into(), "New fork".into(), "Made with the task".into()));
    }
    takers
}
fn taker_row(
    id: String,
    name: String,
    detail: String,
    selected: bool,
    p: Palette,
    cx: &mut Cx,
) -> Stateful<Div> {
    let label = format!("{name}, {detail}");
    let picked = id.clone();
    button(format!("taker-{id}"), label, p, cx, move |t, _, _| {
        t.work.set("target", &picked);
        t.work.set("option", "");
    })
    .role(Role::ListBoxOption)
    .aria_selected(selected)
    .w_full()
    .gap(px(8.))
    .px(px(8.))
    .py(px(6.))
    .rounded(px(6.))
    .child(div().size(px(14.)).flex_none().when(selected, |d| {
        d.child(icon(
            r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
            14.,
            p.ink,
        ))
    }))
    .child(
        text(name, 12., 16., p.ink)
            .flex_none()
            .max_w(gpui::relative(0.55))
            .truncate()
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            }),
    )
    .child(
        text(detail, 11., 16., p.muted)
            .flex_1()
            .min_w_0()
            .truncate()
            .text_right(),
    )
}
fn selected(t: &Desktop, root: &str) -> String {
    let id = t.work.or("target", query(&t.path, "fork"));
    if id == "new" || t.board.space(id).is_some_and(|s| s.parent == root) {
        id.into()
    } else {
        root.into()
    }
}
fn save(t: &mut Desktop, root: String, target: String, edit: String, mut body: Value, cx: &mut Cx) {
    // The fork is made by the same request as its task, so leaving the form
    // while it runs cannot create the one and forget the other.
    let fork = (target == "new")
        .then(|| fork_name(t.board.space(&root).map_or("", |w| &w.name), &t.board));
    let forking = fork.clone();
    let parent = root.clone();
    let form = base(&t.path);
    let files = t.work.files.get(form).cloned().unwrap_or_default();
    let original = t.work.originals.get(form).cloned().unwrap_or_default();
    let scheduled = !string(&body["task"], "cronSchedule").is_empty();
    let to_fork = fork.is_some() && body["task"]["assignee"] == "agent";
    let back = back_path(t.history.previous(), &root, scheduled);
    let title = string(&body["task"], "title").to_owned();
    let to_new = fork.is_some();
    let owner = target.clone();
    let editing = !edit.is_empty();
    t.save(
        move |api| async move {
            if editing {
                let latest = r::get_workspaces_id_tasks_task_id(&target, &edit)
                    .send(&api)
                    .await?;
                let latest = json!(latest);
                let patch = match changes(&original, &latest["task"], &body["task"]) {
                    Ok(patch) => patch,
                    Err(key) => return Ok(json!({"conflict":key,"current":latest["task"],"mine":body["task"][&key]})),
                };
                if latest["updatesKeepOmitted"] == true {
                    body = json!({"keepOmitted":true,"task":patch})
                } else {
                    for (k, v) in latest["task"].as_object().into_iter().flatten() {
                        if body["task"].get(k).is_some() && patch.get(k).is_none() {
                            body["task"][k] = v.clone()
                        }
                    }
                }
                return Ok(json!(
                    r::put_workspaces_id_tasks_task_id_scheduled(
                        &target,
                        &edit,
                        &Default::default()
                    )
                    .json(&body)
                    .send(&api)
                    .await?
                ));
            }
            body["task"]["attachments"] = json!(crate::worker::encode_files(files)?);
            let mut target = target;
            if let Some(name) = forking {
                let made = r::post_workspaces_id_forks(&parent, &Default::default())
                    .json(&json!({"name":name}))
                    .send(&api)
                    .await?;
                target = string(&json!(made)["workspace"], "id").to_string();
                if target.is_empty() {
                    return Ok(json!({"error":"The server did not return a fork."}));
                }
            }
            let sent = r::post_workspaces_id_tasks(&target, &Default::default())
                .json(&body)
                .send(&api)
                .await;
            let mut result = match sent {
                Ok(sent) => json!(sent),
                Err(e) if to_new => {
                    return Ok(json!({"forked":target,"error":e.to_string()}));
                }
                Err(e) => return Err(e),
            };
            if to_new {
                result["forked"] = json!(target);
            }
            // Delivery is committed. A failed launch must not invite duplicate submission.
            let agent = string(&body["task"], "chosenAgent");
            if !scheduled
                && !agent.is_empty()
                && let Err(reason) = crate::worker::start_agent(&api, &target, agent).await
            {
                result["launchError"] = json!(reason.to_string());
            }
            Ok(result)
        },
        move |t, result, _| {
            if let Some(key) = result["conflict"].as_str() {
                t.work.set("conflict", key);
                t.work.set("latest", result["current"].to_string());
                t.work.set("mine",result["mine"].to_string());
                return;
            }
            let mut owner = owner;
            if let Some(name) = fork {
                let made = if t.demo {
                    "new-fork"
                } else {
                    string(&result, "forked")
                };
                if !made.is_empty() {
                    owner = made.to_string();
                    if t.board.space(&owner).is_none() {
                        t.board.spaces.push(Space {
                            id: owner.clone(),
                            parent: root,
                            name,
                            ..Default::default()
                        })
                    }
                    // A retry goes to this fork rather than making another.
                    t.work.set("target", &owner);
                }
            }
            if let Some(reason) = result["error"].as_str() {
                t.work.error = reason.into();
                return;
            }
            let return_to = if to_fork {
                format!("/workspaces/{owner}")
            } else {
                back
            };
            if t.demo && !editing {
                t.board.tasks.push(Task {
                    key: Key {
                        space: owner,
                        id: format!("task{}", t.board.tasks.len()),
                    },
                    title,
                    status: if scheduled { "cron" } else { "notstarted" }.into(),
                    ..Default::default()
                })
            }
            t.work.clear();
            t.visit(return_to);
            if let Some(reason) = result["launchError"].as_str() {
                t.toast = Some(format!("Task created. {reason}"))
            }
        },
        cx,
    )
}
/// Sends the form. What it refuses is said in a toast, as the web does.
fn submit(t: &mut Desktop, cx: &mut Cx) {
    send(t, cx);
    if !t.work.error.is_empty() {
        t.toast = Some(std::mem::take(&mut t.work.error))
    }
}
fn send(t: &mut Desktop, cx: &mut Cx) {
    if !t.work.get("conflict").is_empty() {
        return;
    }
    let id = segment(&t.path, "workspaces");
    let edit = segment(&t.path, "tasks");
    let editing = edit != "new";
    let title = t.work.value("Task Title", cx).trim().to_owned();
    let body = t.work.value("Instructions", cx);
    if body.trim().is_empty() || editing && title.is_empty() {
        t.work.error = "Enter instructions and a title for an edited task.".into();
        return;
    }
    let form = base(&t.path);
    let data = t.work.originals.get(form).cloned().unwrap_or_default();
    let root = t
        .board
        .space(&id)
        .filter(|w| !w.parent.is_empty())
        .map_or(&id, |w| &w.parent)
        .to_owned();
    let target = if editing { id } else { selected(t, &root) };
    let Some(payload) = task_payload(t, &target, editing, &data, &title, &body, cx) else {
        return;
    };
    save(
        t,
        root,
        target,
        if editing { edit } else { String::new() },
        payload,
        cx,
    );
}
async fn read(api: Api, ws: String, edit: String) -> ApiResult<Value> {
    let workspace = r::get_workspaces_id(&ws).send(&api).await?.workspace;
    let task = if edit != "new" {
        r::get_workspaces_id_tasks_task_id(&ws, &edit)
            .send(&api)
            .await?
            .task
    } else {
        None
    };
    let (presets, account, events, flows, skills) = tokio::join!(
        r::get_workspaces_id_presets(&ws).send(&api),
        r::get_account_presets().send(&api),
        r::get_events().send(&api),
        r::get_workflows().send(&api),
        r::get_workspaces_id_skills(&ws).send(&api)
    );
    // A task can wait for any open one, not only those the lists have loaded.
    let mut open = Vec::new();
    for status in ["ongoing,blocked", "notstarted,paused", "cron"] {
        let reply = r::get_tasks()
            .query("status", status)
            .query("limit", 50)
            .send(&api)
            .await;
        open.extend(reply.ok().and_then(|x| x.tasks).unwrap_or_default());
    }
    Ok(
        json!({"open":open,"workspace":workspace,"task":task,"skills":skills.ok().and_then(|x|x.skills),"presets":presets.ok().and_then(|x|x.presets),"account":account.ok().and_then(|x|x.presets),"events":events.ok().and_then(|x|x.events),"workflows":flows.ok().and_then(|x|x.workflows)}),
    )
}
/// The workspaces, of those the task can go to, with a running session that
/// takes /clear. It is typed into a terminal, so no other kind will do.
async fn clearable(api: &Api, family: Vec<String>) -> Vec<String> {
    let mut found = Vec::new();
    for id in family {
        if let Ok(reply) = r::get_workspaces_id_session(&id).send(api).await
            && reply.session.as_ref().is_some_and(takes_clear)
        {
            found.push(id)
        }
    }
    found
}
fn takes_clear(session: &r::SessionView) -> bool {
    session.kind.as_deref() == Some("claude-code") && session.status.as_deref() == Some("running")
}
fn offers_clear(data: &Value, target: &str) -> bool {
    data["clearable"]
        .as_array()
        .is_some_and(|ids| ids.iter().any(|id| id == target))
}
#[test]
fn clear_context_needs_a_running_terminal_agent() {
    use serde_json::json;
    let session = |kind: &str, status: &str| r::SessionView {
        kind: Some(kind.into()),
        status: Some(status.into()),
        ..Default::default()
    };
    assert!(takes_clear(&session("claude-code", "running")));
    assert!(!takes_clear(&session("claude-code", "starting")));
    assert!(!takes_clear(&session("acp", "running")));
    let data = json!({"clearable":["w"]});
    assert!(offers_clear(&data, "w"));
    assert!(!offers_clear(&data, "fork"));
    assert!(!offers_clear(&json!({}), "w"));
}
// The tasks offered to wait for: the open ones just read, and any the board
// holds beyond them.
pub(super) fn waitable(loaded: &[Task], data: &Value) -> Vec<Task> {
    let mut tasks: Vec<_> = loaded
        .iter()
        .filter(|t| t.status != "cron")
        .cloned()
        .collect();
    let read = data["open"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .filter(|t: &r::Task| blockers::single(t.cron_schedule.as_deref()))
        .filter_map(crate::records::summary);
    for task in read {
        if !tasks.iter().any(|t| t.key.id == task.key.id) {
            tasks.push(task)
        }
    }
    tasks.retain(|t| {
        matches!(
            t.status.as_str(),
            "notstarted" | "ongoing" | "blocked" | "paused" | "cron"
        )
    });
    tasks
}
#[test]
fn waiting_offers_open_tasks_beyond_the_loaded_ones() {
    let task = |id: &str, status: &str| Task {
        status: status.into(),
        key: crate::model::Key {
            space: "w".into(),
            id: id.into(),
        },
        ..Default::default()
    };
    let data = json!({"open":[
        {"id":"a","workspaceId":"w","status":"ongoing"},
        {"id":"c","workspaceId":"w","status":"notstarted"},
        {"id":"d","workspaceId":"w","status":"cron","cronSchedule":"0 9 2 1 *"},
        {"id":"e","workspaceId":"w","status":"paused","cronSchedule":"0 9 * * *"},
        7
    ]});
    let ids: Vec<_> = waitable(&[task("a", "ongoing"), task("b", "completed")], &data)
        .into_iter()
        .map(|t| t.key.id)
        .collect();
    assert_eq!(ids, ["a", "c", "d"]);
}
fn task_choice(t: &Desktop, space: &str, cx: &Cx) -> Pick {
    let agent = t.work.value("Agent", cx);
    if agent.is_empty()
        && let Some(a) = t.board.space(space).and_then(|s| s.current(""))
    {
        return crate::agent_picker::reported(a);
    }
    Pick {
        agent,
        model: t.work.value("Model", cx),
        effort: t.work.value("Effort", cx),
        mode: t.work.value("Mode", cx),
        ..Default::default()
    }
}
/// Who the agent chip names and what it says of the choice: "Agent" and
/// "Default" until one runs or is picked.
fn chip_names(
    live: Option<&crate::model::Agent>,
    selection: &Pick,
    registry: &[(String, String)],
) -> (String, String) {
    if let Some(a) = live {
        return (
            a.name.clone(),
            crate::agent_picker::title(a, selection, true),
        );
    }
    let name = match selection.agent.as_str() {
        "" => "Agent".into(),
        "claude-code" => "Claude Code".into(),
        id => crate::agent_picker::name_in(registry, id).to_owned(),
    };
    let label = if selection.model.is_empty() {
        "Default".into()
    } else {
        selection.model.clone()
    };
    (name, label)
}
#[test]
fn the_chip_names_an_agent_that_is_not_running() {
    let registry = [("codex-acp".to_owned(), "Codex".to_owned())];
    let names = |agent: &str, model: &str| {
        let pick = Pick {
            agent: agent.into(),
            model: model.into(),
            ..Default::default()
        };
        chip_names(None, &pick, &registry)
    };
    assert_eq!(names("", ""), ("Agent".into(), "Default".into()));
    assert_eq!(
        names("claude-code", "opus"),
        ("Claude Code".into(), "opus".into())
    );
    assert_eq!(names("codex-acp", ""), ("Codex".into(), "Default".into()));
    assert_eq!(names("house-agent", "").0, "house-agent");
    let running = crate::model::Agent {
        id: "codex-acp".into(),
        name: "Codex CLI".into(),
        ..Default::default()
    };
    assert_eq!(
        chip_names(Some(&running), &Pick::default(), &registry),
        ("Codex CLI".into(), "Default".into())
    );
}
fn preview_label(mut label: String) -> String {
    if let Some(rest) = label.get_mut(1..) {
        rest.make_ascii_lowercase();
    }
    label
}

#[test]
fn relative_preview_keeps_short_time_units() {
    assert_eq!(preview_label("IN 3H 5M".into()), "In 3h 5m");
    assert_eq!(preview_label("SOON".into()), "Soon");
    assert_eq!(preview_label(String::new()), "");
}

/// A schedule's time box, on the account's clock. The picked time is kept in
/// the form's field of that name, as "HH:MM".
fn clock_input(
    t: &mut Desktop,
    name: &'static str,
    initial: &str,
    size: f32,
    p: Palette,
    cx: &mut Cx,
) -> Entity<ClockInput> {
    let field = t.field(name, initial, 1, p, cx);
    let clock24 = cx
        .try_global::<AccountClock>()
        .copied()
        .unwrap_or_else(|| AccountClock::new("browser"))
        .0;
    let key = t.work.key(name);
    if let Some(clock) = t.work.clocks.get(&key)
        && clock.read(cx).clock24 == clock24
    {
        return clock.clone();
    }
    let time = chrono::NaiveTime::parse_from_str(field.read(cx).value(), "%H:%M").ok();
    let clock = cx.new(|cx| ClockInput::new(time, clock24, size, p, cx));
    cx.subscribe(&clock, move |t, _, picked: &Clocked, cx| {
        field.update(cx, |field, cx| {
            field.set_value(&picked.0.format("%H:%M").to_string(), cx)
        });
        // A time picked before a date is for today.
        if name == "Launch time" && t.work.value("Launch date", cx).is_empty() {
            let today = Local::now().format("%Y-%m-%d").to_string();
            t.work.replace("Launch date", &today, cx)
        }
        t.work.set("option", "Schedule");
        cx.notify()
    })
    .detach();
    t.work.clocks.insert(key, clock.clone());
    clock
}
/// The calendar over the typed value of a date field.
fn date_input(
    t: &mut Desktop,
    name: &'static str,
    initial: &str,
    size: f32,
    p: Palette,
    cx: &mut Cx,
) -> Entity<DateInput> {
    let field = t.field(name, initial, 1, p, cx);
    let date = field.read(cx).value().parse().ok();
    let key = t.work.key(name);
    if let Some(input) = t.work.dates.get(&key) {
        let input = input.clone();
        input.update(cx, |input, cx| input.follow(date, p, cx));
        return input;
    }
    let input = cx.new(|cx| DateInput::new(date, size, p, cx));
    cx.subscribe(&input, move |t, _, picked: &Dated, cx| {
        field.update(cx, |field, cx| field.set_value(&picked.0.to_string(), cx));
        t.work.set("option", "Schedule");
        cx.notify()
    })
    .detach();
    t.work.dates.insert(key, input.clone());
    input
}
fn options(
    t: &mut Desktop,
    root: &str,
    target: &str,
    data: &Value,
    original: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let heading = |title: &str| {
        caps(title, p.quiet)
            .font_weight(FontWeight::BOLD)
            .pb(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
    };
    let mut panel = column().p(px(16.)).gap(px(10.));
    let mut row = actions();
    match t.work.get("option") {
        "Fork" => {
            panel = panel.p(px(4.)).gap(px(2.));
            for (id, name, detail) in takers(&t.board, root) {
                let selected = id == target;
                panel = panel.child(taker_row(id, name, detail, selected, p, cx));
            }
        }
        "Schedule" => {
            let saved = string(original, "cronSchedule");
            let mode = t.work.or("schedule-mode", strategy(saved)).to_owned();
            let entity = cx.weak_entity();
            panel = panel
                .gap(px(12.))
                .child(heading("Execution Strategy"))
                .child(segmented(
                    "strategy",
                    "Execution Strategy",
                    vec!["None".into(), "One-time".into(), "Repeated".into()],
                    match mode.as_str() {
                        "onetime" => 1,
                        "repeated" => 2,
                        _ => 0,
                    },
                    SegmentStyle::Stretch,
                    p,
                    move |index, _, cx| {
                        let _ = entity.update(cx, |d, cx| {
                            d.work
                                .set("schedule-mode", ["none", "onetime", "repeated"][index]);
                            cx.notify();
                        });
                    },
                ));
            let mut fields = column().min_h(px(100.)).gap(px(8.)).mt(px(4.)).mb(px(4.));
            if mode == "onetime" {
                let initial = if strategy(saved) == "onetime" {
                    scheduled_task_instances::due(original)
                        .map(|dt| {
                            dt.with_timezone(&Local)
                                .format("%Y-%m-%dT%H:%M")
                                .to_string()
                        })
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                let (date, time) = initial.split_once('T').unwrap_or(("", ""));
                let date = date_input(t, "Launch date", date, 12., p, cx);
                let clock = clock_input(t, "Launch time", time, 12., p, cx);
                fields = fields
                    .child(ui::rows::tracked(
                        "LAUNCH DATE/TIME",
                        9.,
                        0.9,
                        p.quiet,
                        FontWeight::SEMIBOLD,
                    ))
                    .child(
                        super::row()
                            .gap(px(8.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .rounded(px(4.))
                            .px(px(12.))
                            .py(px(8.))
                            .child(div().flex_1().min_w_0().child(date))
                            .child(clock),
                    );
            } else if mode == "repeated" {
                let key = base(&t.path).to_owned();
                let stored = strategy(saved) == "repeated";
                let select = t
                    .work
                    .schedules
                    .entry(key)
                    .or_insert_with(|| {
                        let items = FREQUENCIES
                            .into_iter()
                            .filter(|(id, _)| *id != "saved" || stored)
                            .map(|(id, name)| Choice {
                                id: id.into(),
                                name: name.into(),
                                detail: String::new(),
                            })
                            .collect();
                        let e = cx.new(|cx| {
                            Select::new(
                                SelectKind::Select,
                                "Frequency",
                                items,
                                if stored { "saved" } else { "daily" },
                                p,
                                cx,
                            )
                            .compact()
                        });
                        cx.subscribe(&e, |t, _, _, cx| {
                            t.work.set("option", "Schedule");
                            t.work.set("schedule-mode", "repeated");
                            cx.notify();
                        })
                        .detach();
                        e
                    })
                    .clone();
                let preset = select.read(cx).selected().unwrap().id.clone();
                let mut line = super::row().items_start().gap(px(12.)).child(
                    column()
                        .flex_1()
                        .gap(px(6.))
                        .child(ui::rows::tracked(
                            "FREQUENCY",
                            9.,
                            0.9,
                            p.quiet,
                            FontWeight::SEMIBOLD,
                        ))
                        .child(
                            div()
                                .border_1()
                                .border_color(rgb(p.line))
                                .rounded(px(4.))
                                .py(px(1.5))
                                .child(select),
                        ),
                );
                if !matches!(
                    preset.as_str(),
                    "15min" | "30min" | "hourly" | "2hour" | "saved"
                ) {
                    let clock = clock_input(t, "Repeat time", "09:00", 10., p, cx);
                    line = line.child(
                        column()
                            .w(px(110.))
                            .gap(px(6.))
                            .child(ui::rows::tracked(
                                "TIME",
                                9.,
                                0.9,
                                p.quiet,
                                FontWeight::SEMIBOLD,
                            ))
                            .child(
                                div()
                                    .border_1()
                                    .border_color(rgb(p.line))
                                    .rounded(px(4.))
                                    .px(px(8.))
                                    .py(px(6.))
                                    .child(clock),
                            ),
                    );
                }
                fields = fields.child(line);
                // The "Wait for" button goes away here, so say what becomes of
                // tasks already picked.
                if !t.work.get("blockers").is_empty() {
                    fields = fields.child(hint(
                        "A repeating task waits for nothing, so the picked tasks are left out.",
                        p,
                    ));
                }
                if preset == "custom" {
                    let days = t.work.or("active-days", "12345");
                    let mut buttons = actions();
                    for (day, name) in "0123456"
                        .chars()
                        .zip(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"])
                    {
                        buttons =
                            buttons.child(chip(name, days.contains(day), p, cx, move |t, _, _| {
                                t.work.set(
                                    "active-days",
                                    toggle_day(t.work.or("active-days", "12345"), day),
                                )
                            }));
                    }
                    fields = fields.child(caps("Active Days", p.quiet)).child(buttons);
                }
            }
            panel = panel.child(fields);
            if mode != "none" {
                let line = schedule_line(t, original, cx).unwrap_or_default();
                let preview = if line.is_empty() {
                    String::new()
                } else if saved == line {
                    scheduled_task_instances::relative_due(original)
                } else {
                    scheduled_task_instances::relative_due(&json!({"cronSchedule":line}))
                };
                panel = panel.child(
                    actions()
                        .justify_between()
                        .border_t_1()
                        .border_color(rgb(p.line))
                        .pt(px(12.))
                        .child(
                            text(
                                if line.is_empty() {
                                    "----".to_owned()
                                } else {
                                    line
                                },
                                9.,
                                14.,
                                p.quiet,
                            )
                            .font_family(ui::fonts::system_mono()),
                        )
                        .child(
                            text(
                                preview_label(preview),
                                9.,
                                14.,
                                if t.dark { 0x00bcff } else { 0x0084d1 },
                            )
                            .font_weight(FontWeight::BOLD),
                        ),
                );
            }
            return panel;
        }
        "Wait for" => {
            panel = panel.child(heading("Wait for")).child(text(
                "No agent is given this task until these are completed.",
                10.,
                14.,
                p.muted,
            ));
            let ids = t
                .work
                .get("blockers")
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let tasks = waitable(&t.board.tasks, data);
            for (i, id) in ids.iter().enumerate() {
                let task = tasks.iter().find(|task| &task.key.id == id);
                let title = task
                    .map(|task| task.title.clone())
                    .unwrap_or_else(|| t.work.or(&format!("blocker-title-{id}"), id).to_owned());
                let dot = task.map_or(p.muted, |task| task.tone().color(p));
                let omit = id.clone();
                panel = panel.child(
                    super::row()
                        .when(i == 0, |d| d.mt(px(8.)))
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(4.))
                        .child(div().flex_none().size(px(6.)).rounded_full().bg(rgb(dot)))
                        .child(
                            text(title.clone(), 12., 16., p.ink)
                                .font_weight(FontWeight::MEDIUM)
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        )
                        .child(
                            button(
                                format!("remove-{id}"),
                                format!("Do not wait for {title}"),
                                p,
                                cx,
                                move |t, _, _| {
                                    let next = t
                                        .work
                                        .get("blockers")
                                        .split_whitespace()
                                        .filter(|k| *k != omit)
                                        .collect::<Vec<_>>()
                                        .join(" ");
                                    t.work.set("blockers", next);
                                },
                            )
                            .child(icon(
                                r#"<path stroke-width="2.5" d="M6 18L18 6M6 6l12 12"/>"#,
                                12.,
                                p.muted,
                            )),
                        ),
                );
            }
            if ids.len() < 20
                && let Some((None, list)) = &t.blockers
            {
                list.update(cx, |list, _| list.exclude(ids));
                panel = panel.child(div().mt(px(8.)).child(list.clone()));
            }
        }
        "On completion" => {
            panel = panel.child(heading("On completion"));
            let kind = t.work.or(
                "completion-kind",
                if list(data, "events").is_empty() {
                    "workflowId"
                } else {
                    "eventId"
                },
            );
            let workflow = kind == "workflowId";
            let entity = cx.weak_entity();
            panel = panel.child(segmented(
                "completion-kind",
                "On completion",
                vec!["Event".into(), "Workflow".into()],
                usize::from(workflow),
                SegmentStyle::Stretch,
                p,
                move |index, _, cx| {
                    let _ = entity.update(cx, |t, cx| {
                        let key = base(&t.path);
                        t.work.completions.remove(key);
                        t.work
                            .set("completion-kind", ["eventId", "workflowId"][index]);
                        t.work.set("trigger", "none");
                        cx.notify();
                    });
                },
            ));
            let mut items = vec![Choice {
                id: "none".into(),
                name: "None".into(),
                detail: String::new(),
            }];
            // A workflow with no start event cannot run: it is listed as
            // such, or its absence would look like a fault.
            let mut idle = vec![];
            for v in list(data, if workflow { "workflows" } else { "events" }) {
                let id = format!("{kind}:{}", string(v, "id"));
                let mut name = string(v, "name").to_owned();
                if workflow && string(v, "startEventId").is_empty() {
                    name.push_str(" (no start event)");
                    idle.push(id.clone());
                }
                items.push(Choice {
                    id,
                    name,
                    detail: String::new(),
                });
            }
            let selected = t.work.or("trigger", "none").to_owned();
            let select = t
                .work
                .completions
                .entry(base(&t.path).to_owned())
                .or_insert_with(|| {
                    let e = cx.new(|cx| {
                        Select::new(
                            SelectKind::Select,
                            if workflow { "Workflow" } else { "Event" },
                            items,
                            &selected,
                            p,
                            cx,
                        )
                        .compact()
                        .disabling(&idle)
                    });
                    cx.subscribe(&e, |t, _, picked, cx| {
                        t.work.set("option", "On completion");
                        t.work.set("trigger", picked.0.clone());
                        cx.notify();
                    })
                    .detach();
                    e
                })
                .clone();
            // The compact select in the web's boxed field.
            panel = panel.child(
                div()
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(if t.dark { 0x09090b } else { 0xf9fafb }))
                    .child(select),
            );
            if workflow {
                panel = panel.child(text(
                    "Runs the whole pipeline, not just one event",
                    10.,
                    14.,
                    p.muted,
                ));
            }
        }
        _ => return div(),
    }
    panel.child(row)
}
#[derive(Default)]
pub(super) struct FormSize {
    width: Option<f32>,
    height: Option<f32>,
    drag: Option<(Edge, f32, f32)>,
}
#[derive(Clone, Copy)]
enum Edge {
    Left,
    Right,
    Bottom,
}
impl FormSize {
    fn resize(&mut self, x: f32, y: f32, room: f32, limit: f32) {
        match self.drag {
            Some((Edge::Bottom, start, height)) => {
                self.height = Some((height + y - start).clamp(160., limit.max(160.)))
            }
            Some((side, start, width)) => {
                let moved = if matches!(side, Edge::Left) {
                    start - x
                } else {
                    x - start
                };
                self.width = Some((width + 2. * moved).clamp(384., room.max(384.)));
            }
            None => {}
        }
    }
}

impl FormSize {
    fn key(&mut self, side: Edge, size: f32, limit: f32, key: &str) -> bool {
        let (value, min) = match side {
            Edge::Bottom => (&mut self.height, 160.),
            Edge::Left | Edge::Right => (&mut self.width, 384.),
        };
        let next = match (side, key) {
            (_, "enter") => None,
            (_, "home") => Some(min),
            (_, "end") => Some(limit),
            (Edge::Bottom, "up") | (Edge::Left, "right") | (Edge::Right, "left") => {
                Some(size - 32.)
            }
            (Edge::Bottom, "down") | (Edge::Left, "left") | (Edge::Right, "right") => {
                Some(size + 32.)
            }
            _ => return false,
        };
        *value = next.map(|n| n.clamp(min, limit.max(min)));
        self.drag = None;
        true
    }
}

#[test]
fn resize_from_keyboard() {
    let mut form = FormSize::default();
    for (edge, key) in [(Edge::Left, "left"), (Edge::Right, "right")] {
        assert!(form.key(edge, 512., 640., key));
        assert_eq!(form.width, Some(544.));
        assert!(form.key(edge, 512., 640., "home"));
        assert_eq!(form.width, Some(384.));
        assert!(form.key(edge, 512., 640., "end"));
        assert_eq!(form.width, Some(640.));
        assert!(form.key(edge, 512., 640., "enter"));
        assert_eq!(form.width, None);
    }
    assert!(!form.key(Edge::Bottom, 200., 320., "right"));
    assert!(form.key(Edge::Bottom, 170., 320., "up"));
    assert_eq!(form.height, Some(160.));
    assert!(form.key(Edge::Bottom, 300., 320., "down"));
    assert_eq!(form.height, Some(320.));
}

fn grip(side: Edge, size: f32, limit: f32, p: Palette, cx: &Cx) -> Stateful<Div> {
    let label = match side {
        Edge::Left => "Resize left",
        Edge::Right => "Resize right",
        Edge::Bottom => "Resize instructions",
    };
    let grip = row()
        .id(label)
        .aria_label(label)
        .role(Role::Slider)
        .aria_numeric_value(size as f64)
        .aria_description("Use arrows to resize or Enter to reset.")
        .tooltip(ui::tooltip::title("Drag to resize · double-click to reset"))
        .focusable()
        .tab_stop(true)
        .focus_visible(ui::rows::focus_ring)
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
            if e.keystroke.modifiers == gpui::Modifiers::default()
                && t.work.form_size.key(side, size, limit, &e.keystroke.key)
            {
                t.work.set("expanded", "false");
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .absolute()
        .justify_center()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |t, e: &gpui::MouseDownEvent, _, cx| {
                let vertical = matches!(side, Edge::Bottom);
                if e.click_count > 1 {
                    if vertical {
                        t.work.form_size.height = None
                    } else {
                        t.work.form_size.width = None
                    }
                    t.work.form_size.drag = None;
                } else {
                    let start = if vertical { e.position.y } else { e.position.x };
                    t.work.form_size.drag = Some((side, ui::scale::units(start), size));
                }
                t.work.set("expanded", "false");

                cx.stop_propagation();
                cx.notify();
            }),
        );
    if matches!(side, Edge::Bottom) {
        grip.size(px(14.))
            .bottom_0()
            .right_0()
            .cursor_row_resize()
            .child(icon(r#"<path d="M7 21 21 7M13 21 21 13"/>"#, 12., p.quiet))
    } else {
        grip.top(px(16.))
            .bottom(px(16.))
            .w(px(16.))
            .cursor_col_resize()
            .when(matches!(side, Edge::Left), |g| g.left(px(-16.)))
            .when(matches!(side, Edge::Right), |g| g.right(px(-16.)))
            .child(div().w(px(4.)).h(px(40.)).rounded_full().bg(rgb(p.rail)))
    }
}

fn task_presets(data: &Value) -> Suggestions {
    let mut menu = Suggestions::default();
    menu.presets(&data["presets"], "Workspace preset");
    menu.presets(&data["account"], "Account preset");
    menu
}
#[test]
fn workspace_presets_take_precedence() {
    let data = json!({"presets":[{"name":"review","body":"local"}],
        "account":[{},{"name":"review","body":"other"},{"name":"publish","body":"share"}]});
    assert_eq!(
        task_presets(&data).presets,
        vec![
            ("#review".into(), "local".into()),
            ("#publish".into(), "share".into())
        ]
    );
    assert!(task_presets(&Value::Null).presets.is_empty());
}

fn completion_hint(data: &Value, choice: &str) -> String {
    match choice.split_once(':') {
        Some(("workflowId", id)) if !id.is_empty() => {
            let name = list(data, "workflows")
                .iter()
                .find(|v| string(v, "id") == id)
                .map_or("", |v| string(v, "name"));
            format!("Runs workflow {name} on completion")
        }
        Some(("eventId", id)) if !id.is_empty() => "Event Emitted on Completion".into(),
        _ => "Emit Event or Run Workflow on Completion".into(),
    }
}

#[test]
fn completion_hint_tracks_selection() {
    let data = json!({"workflows":[{"id":"w","name":"Review"}]});
    assert_eq!(
        completion_hint(&data, "workflowId:w"),
        "Runs workflow Review on completion"
    );
    assert_eq!(
        completion_hint(&data, "eventId:e"),
        "Event Emitted on Completion"
    );
    assert_eq!(
        completion_hint(&data, "none"),
        "Emit Event or Run Workflow on Completion"
    );
}
fn has_triggers(data: &Value) -> bool {
    ["events", "workflows"]
        .iter()
        .any(|key| !list(data, key).is_empty())
}

#[test]
fn drag_both_edges_keeps_the_form_centered_and_bounds_the_input() {
    let mut size = FormSize::default();
    size.resize(300., 100., 800., 500.);
    assert_eq!(size.width, None);
    for (edge, x) in [(Edge::Left, 90.), (Edge::Right, 110.)] {
        size.drag = Some((edge, 100., 600.));
        size.resize(x, 100., 800., 500.);
        assert_eq!(size.width, Some(620.));
    }
    size.resize(-100., 100., 800., 500.);
    assert_eq!(size.width, Some(384.));
    size.resize(700., 100., 800., 500.);
    assert_eq!(size.width, Some(800.));
    size.drag = Some((Edge::Bottom, 100., 200.));
    size.resize(0., 40., 800., 500.);
    assert_eq!(size.height, Some(160.));
    size.resize(0., 800., 800., 500.);
    assert_eq!(size.height, Some(500.));
    assert!(!has_triggers(&json!({"events":[],"workflows":null})));
    assert!(has_triggers(&json!({"events":[{}]})));
    assert!(has_triggers(&json!({"workflows":[{}]})));
}

fn task_payload(
    t: &mut Desktop,
    target: &str,
    editing: bool,
    data: &Value,
    title: &str,
    body: &str,
    cx: &Cx,
) -> Option<Value> {
    let assignee = t
        .work
        .or("assignee", data["assignee"].as_str().unwrap_or("agent"));
    let agent = assignee == "agent";
    let Some(schedule) = schedule_line(t, data, cx) else {
        t.work.error = "Check the date, time and selected weekdays.".into();
        return None;
    };
    if !schedule.is_empty() && schedule.split_whitespace().count() != 5 {
        t.work.error = "Enter a five-field cron schedule.".into();
        return None;
    }
    let mut task = json!({"title":title,"body":body,"assignee":assignee,"cronSchedule":schedule,
        "allowAllCommands":agent&&t.work.enabled("YOLO",data["allowAllCommands"]==true),
        "clearContext":agent&&target!="new"&&(editing||t.work.data.as_ref().is_some_and(|d|offers_clear(d,target)))&&t.work.enabled("Clear context",data["clearContext"]==true)});
    for (name, k) in CHOICE {
        let v = if !agent {
            String::new()
        } else if t.work.fields.contains_key(&t.work.key(name)) {
            t.work.value(name, cx)
        } else {
            string(data, k).into()
        };
        if editing || !v.is_empty() {
            task[k] = json!(v)
        }
    }
    let mut payload = json!({});
    if !editing {
        task["status"] = json!(if schedule.is_empty() {
            "notstarted"
        } else {
            "cron"
        });
        task["createdBy"] = json!("human");
        if let Some((kind, id)) = t.work.get("trigger").split_once(':') {
            task[kind] = json!(id)
        }
        if schedule.is_empty() || scheduled_task_instances::one_time(&schedule) {
            let ids: Vec<_> = t.work.get("blockers").split_whitespace().collect();
            if !ids.is_empty() {
                payload["blockerTaskIds"] = json!(ids)
            }
        }
    }
    t.cancel_voice();
    payload["task"] = task;
    Some(payload)
}

/// New Task and the Pano composer share the same draft, picker and submission rules.
#[allow(clippy::too_many_arguments)]
fn task_tools(
    t: &mut Desktop,
    home: String,
    target: String,
    data: &Value,
    original: &Value,
    editing: bool,
    compact: bool,
    pano: bool,
    busy: bool,
    body: &Entity<Editor>,
    attach: fn(&mut Desktop, &mut Window, &mut Cx),
    p: Palette,
    cx: &mut Cx,
) -> Div {
    #[cfg(not(feature = "voice"))]
    let _ = (body, busy);
    let assigned = original["assignee"].as_str().unwrap_or("agent");
    let agent = t.work.or("assignee", assigned) == "agent";
    for (key, field) in CHOICE {
        t.field(key, string(original, field), 1, p, cx);
    }
    let mut toolbar = row()
        .flex_wrap()
        .gap(px(if compact { 2. } else { 8. }))
        .min_w_0()
        .flex_shrink(1.);
    if !editing {
        toolbar = toolbar.child(
            button("attach", "Attach files", p, cx, attach).tooltip(ui::tooltip::title("Attach files"))
                .h(px(28.))
                .w(px(if compact { 24. } else { 28. }))
                .justify_center()
                .child(icon(
                    r#"<path stroke-width="2" d="M15.172 7l-6.586 6.586a2 2 0 102.828 2.828l6.414-6.586a4 4 0 00-5.656-5.656l-6.415 6.585a6 6 0 108.486 8.486L20.5 13"/>"#,
                    16.,
                    p.quiet,
                )),
        );
        #[cfg(feature = "voice")]
        {
            toolbar = toolbar.child(t.microphone(
                body,
                if target == "new" { &home } else { &target },
                true,
                compact,
                busy,
                p,
                cx,
            ));
        }
    }
    if compact {
        toolbar = toolbar.child(
            button("assignee", "Switch assignee", p, cx, move |t, _, _| {
                t.work
                    .set("assignee", if agent { "human" } else { "agent" })
            })
            .hint(
                if agent {
                    "For the agent: switch to human"
                } else {
                    "For a human: switch to agent"
                },
                Side::Top,
                p,
            )
            .size(px(27.))
            .bg(rgb(p.line))
            .justify_center()
            .child(icon(
                if agent { icons::AGENT } else { icons::PERSON },
                14.,
                p.quiet,
            )),
        )
    } else {
        if !editing {
            toolbar = toolbar.child(
                div()
                    .flex_none()
                    .mx(px(4.))
                    .w(px(1.))
                    .h(px(16.))
                    .bg(rgb(p.line)),
            );
        }
        let mut group = bar(p).h(px(30.));
        for (label, v) in [("AGENT", "agent"), ("HUMAN", "human")] {
            let active = t.work.or("assignee", assigned) == v;
            group = group.child(
                button(label, label, p, cx, move |t, _, _| {
                    t.work.set("assignee", v)
                })
                .hint(
                    if v == "agent" {
                        "Assign to Agent"
                    } else {
                        "Assign to Human"
                    },
                    Side::Top,
                    p,
                )
                .h(px(24.))
                .px(px(10.))
                .when(active, |d| {
                    d.bg(rgb(p.stage)).shadow(ui::theme::shadow_sm())
                })
                .child(
                    text(label, 10., 14., if active { p.ink } else { p.quiet })
                        .font_weight(FontWeight::BOLD),
                ),
            )
        }
        toolbar = toolbar.child(group)
    }
    if agent && offers_clear(data, &target) {
        let on = t
            .work
            .enabled("Clear context", original["clearContext"] == true);
        toolbar = toolbar.child(
            button("clear-context", "Clear context", p, cx, move |t, _, _| {
                t.work.set("Clear context", (!on).to_string())
            })
            .hint(
                if on {
                    "Clear context: the agent will be sent /clear before it picks this task up"
                } else {
                    "Start this task on a clean context — sends /clear to the agent first"
                },
                Side::Top,
                p,
            )
            .size(px(28.))
            .justify_center()
            .rounded(px(6.))
            .bg(rgb(if on { p.ink } else { p.hover }))
            .child(icon(
                // An eraser: a broom at this size reads as a pen, which is "edit".
                r#"<path stroke-width="2.5" d="M8 20H20M14.5 4.5l5 5a1.5 1.5 0 010 2.12l-7.4 7.4a1.5 1.5 0 01-2.12 0l-5-5a1.5 1.5 0 010-2.12l7.4-7.4a1.5 1.5 0 012.12 0zM8 9l7 7"/>"#,
                14.,
                if on { p.stage } else { p.quiet },
            )),
        );
    }
    for (opt, svg) in [
        ("Fork", icons::FORK),
        ("YOLO", icons::FLAME),
        (
            "Schedule",
            r#"<path stroke-width="2" d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"/>"#,
        ),
        (
            "Wait for",
            r#"<g stroke-width="2.5"><circle cx="12" cy="12" r="9"/><path d="M6 6l12 12"/></g>"#,
        ),
        (
            "On completion",
            r#"<path stroke-width="2.5" d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
        ),
        ("Default", r#"<path d="M5 20l7-16 7 16M8 14h8"/>"#),
    ] {
        if pano && opt == "Fork"
            || editing && matches!(opt, "Fork" | "Wait for" | "On completion")
            || !agent && matches!(opt, "YOLO" | "Default")
            || opt == "On completion" && !has_triggers(data)
            || opt == "Wait for" && t.work.get("schedule-mode") == "repeated"
        {
            continue;
        }
        let on = if opt == "Default" {
            t.popup == Some(Popup::Agent)
        } else if opt == "YOLO" {
            t.work.enabled(opt, original["allowAllCommands"] == true)
        } else {
            t.work.get("option") == opt
        };
        // The web marks a button for what is set, not for its open popover.
        let active = on && matches!(opt, "Default" | "YOLO")
            || opt == "Fork" && target != home
            || opt == "Wait for" && !t.work.get("blockers").is_empty()
            || opt == "On completion" && t.work.get("trigger").contains(':')
            || opt == "Schedule"
                && t.work
                    .or("schedule-mode", strategy(string(original, "cronSchedule")))
                    != "none";
        let (color, fill, border) = match (opt, active, t.dark) {
            // The agent chip stays light while its picker is open.
            ("Default", true, false) => (p.ink, 0xe5e7eb, p.line),
            ("Default", true, true) => (p.ink, 0x3f3f46, p.line),
            ("Wait for", true, false) => (0xbb4d00, 0xfffbeb, 0xfee685),
            ("Wait for", true, true) => (0xffb900, 0x392415, 0x973c00),
            ("Schedule", true, false) => (0x1447e6, 0xeff6ff, 0xbedbff),
            ("Schedule", true, true) => (0x51a2ff, 0x172442, 0x193cb8),
            ("On completion", true, false) => (0x8200db, 0xfaf5ff, 0xe9d4ff),
            ("On completion", true, true) => (0xc27aff, 0x2b1a3f, 0x6e11b0),
            (_, true, _) => (p.stage, p.ink, p.line),
            (_, false, _) => (p.quiet, if t.dark { p.line } else { 0xf3f4f6 }, p.line),
        };
        let space = target.clone();
        let tip = match opt {
            "Fork" if target == "new" => Some("Goes to a new fork".into()),
            "Fork" => t.board.space(&target).map(|space| {
                let name = t.board.space(&space.parent).map_or_else(
                    || sidebar::sidebar_name(&space.name),
                    |parent| sidebar::short_name(space, parent),
                );
                format!("Goes to {name}")
            }),
            "YOLO" => Some(
                if on {
                    "YOLO Active: Agent will execute all commands without approval"
                } else {
                    "YOLO Mode: Skip approval for sensitive commands"
                }
                .to_owned(),
            ),
            "Schedule" => Some(
                schedule_line(t, original, cx)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Set Schedule".into()),
            ),
            "On completion" => Some(completion_hint(data, t.work.get("trigger"))),
            "Wait for" => Some(match t.work.get("blockers").split_whitespace().count() {
                0 => "Wait for other tasks".into(),
                1 => "Waits for 1 task".into(),
                n => format!("Waits for {n} tasks"),
            }),
            _ => None,
        };
        let mut item = button(opt, opt, p, cx, move |t, w, cx| {
            t.blockers = None;
            if opt == "Wait for" && !on {
                let ids = t.work.get("blockers").split_whitespace();
                let ids = ids.map(str::to_owned).collect();
                t.work.set("option", opt);
                t.pick_blocker(None, ids, p, w, cx)
            } else if opt == "YOLO" {
                t.work.set(opt, (!on).to_string())
            } else if opt == "Default" {
                t.work.set("option", "");
                let draft = task_choice(t, &space, cx);
                t.open_agent_panel(
                    space.clone(),
                    crate::agent_picker::Purpose::Task,
                    draft.clone(),
                    draft,
                    p,
                    cx,
                )
            } else {
                t.work.set("option", if on { "" } else { opt })
            }
        })
        .when(opt != "YOLO", |button| {
            button.opener(
                on,
                cx.listener(move |t, _, w, cx| {
                    if opt == "Default" {
                        t.close_menu(&(), w, cx);
                    } else {
                        t.blockers = None;
                        t.work.set("option", "");
                        cx.notify();
                    }
                }),
            )
        })
        // The open popover says it, and the tooltip would lie over it.
        .when_some(tip.filter(|_| !on), |d, tip| d.hint(tip, Side::Top, p))
        .h(px(28.))
        .min_w(px(28.))
        .gap(px(5.))
        .justify_center()
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(fill));
        if opt == "Default" {
            let selection = task_choice(t, &target, cx);
            let live = t
                .board
                .space(&target)
                .and_then(|s| s.current(&selection.agent));
            let (name, label) = chip_names(live, &selection, &t.registry);
            let tip = format!("{name} · {label}");
            let anchor = t.agent_anchor.clone();
            item = item
                .aria_label(format!("Agent: {tip}"))
                .aria_expanded(on)
                .when(!on, |d| d.hint(tip.clone(), Side::Top, p))
                .child(
                    div()
                        .on_children_prepainted(move |children, _, _| {
                            if let Some(b) = children.first() {
                                anchor.set((b.left(), b.top()))
                            }
                        })
                        .child(ui::agent_logo(
                            &format!("{} {name}", selection.agent),
                            14.,
                            p,
                            false,
                            false,
                            p.stage,
                        )),
                );
            if !compact {
                item = item
                    .px(px(6.))
                    .child(
                        text(label.to_owned(), 10., 14., color)
                            .font_weight(FontWeight::SEMIBOLD)
                            .max_w(px(140.))
                            .truncate(),
                    )
                    .child(icon(
                        if on {
                            r#"<path stroke-width="2.5" d="M5 15l7-7 7 7"/>"#
                        } else {
                            r#"<path stroke-width="2.5" d="M19 9l-7 7-7-7"/>"#
                        },
                        12.,
                        p.muted,
                    ));
            }
        } else {
            item = item.child(icon(svg, 14., color));
            if opt == "Wait for" && !t.work.get("blockers").is_empty() {
                item = item.px(px(6.)).child(text(
                    t.work
                        .get("blockers")
                        .split_whitespace()
                        .count()
                        .to_string(),
                    10.,
                    14.,
                    color,
                ));
            }
            if !compact && opt == "YOLO" {
                item = item
                    .px(px(10.))
                    .child(text(opt, 10., 14., color).font_weight(FontWeight::SEMIBOLD));
            }
        }
        if on && t.commands.is_none() && matches!(opt, "Wait for" | "Schedule" | "On completion") {
            let width: f32 = match opt {
                "Wait for" => 340.,
                "On completion" => 260.,
                _ => 320.,
            };
            let popup = column()
                .id("task-option-menu")
                .occlude()
                .w(px(if compact { width.min(288.) } else { width }))
                .max_h(px(360.))
                .overflow_y_scroll()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
                .shadow(ui::theme::shadow_2xl())
                .on_mouse_down_out(cx.listener(move |t, _, _, cx| {
                    // A nested list can be completely outside this panel. Keep
                    // the parent mounted through mouse-up so the option can fire.
                    let path = base(&t.path);
                    let picking = match opt {
                        "Schedule" => {
                            t.work
                                .schedules
                                .get(path)
                                .is_some_and(|v| v.read(cx).is_open())
                                || t.work
                                    .clocks
                                    .iter()
                                    .any(|((k, _), v)| k == path && v.read(cx).is_open(cx))
                                || t.work
                                    .dates
                                    .iter()
                                    .any(|((k, _), v)| k == path && v.read(cx).is_open())
                        }
                        "On completion" => t
                            .work
                            .completions
                            .get(path)
                            .is_some_and(|v| v.read(cx).is_open()),
                        _ => false,
                    };
                    if t.work.get("option") == opt && !picking {
                        t.work.set("option", "");
                        cx.notify();
                    }
                }))
                .child(options(t, &home, &target, data, original, p, cx));
            let right = opt == "On completion";
            let menu = ui::Layer::offset(
                if right {
                    gpui::Anchor::BottomRight
                } else {
                    gpui::Anchor::BottomLeft
                },
                gpui::point(px(if right { 28. } else { 0. }), px(-12.)),
                popup,
            );
            toolbar = toolbar.child(div().relative().child(menu).child(item))
        } else {
            toolbar = toolbar.child(item)
        }
    }

    toolbar
}
fn pano_defaults(data: &Value, allow: bool, ws: &str) -> Value {
    json!({"allowAllCommands":data["workspace"]["allowAllCommands"].as_bool().unwrap_or(allow),
        "clearContext":offers_clear(data,ws)&&data["workspace"]["clearContextDefault"]==true})
}
impl Desktop {
    pub(in crate::shell) fn pano_options(
        &mut self,
        ws: String,
        allow: bool,
        compact: bool,
        busy: bool,
        field: &Entity<Editor>,
        attach: fn(&mut Desktop, &mut Window, &mut Cx),
        p: Palette,
        cx: &mut Cx,
    ) -> Div {
        if self.work.route != self.path {
            self.work.refresh();
            self.work.route = self.path.clone();
        }
        if self.work.get("supervisor") != ws {
            self.work.clear();
            self.work.refresh();
            self.work.set("supervisor", ws.clone());
        }
        let id = ws.clone();
        let data=self.load(json!({"events":[{"id":"e0","name":"Published"}]}),move|api|async move{
        let (space,session,events,flows)=tokio::join!(r::get_workspaces_id(&id).send(&api),r::get_workspaces_id_session(&id).send(&api),r::get_events().send(&api),r::get_workflows().send(&api));
        let clear = session.ok().and_then(|r|r.session).is_some_and(|s|s.id.as_ref().is_some_and(|id|!id.is_empty())&&takes_clear(&s));
        Ok(json!({"workspace":space.ok().and_then(|r|r.workspace),"clearable":if clear{vec![id]}else{vec![]},
            "events":events.ok().and_then(|r|r.events),"workflows":flows.ok().and_then(|r|r.workflows)}))
    },cx).unwrap_or_default();
        let defaults = pano_defaults(&data, allow, &ws);
        task_tools(
            self,
            ws.clone(),
            ws.clone(),
            &data,
            &defaults,
            false,
            compact,
            true,
            busy,
            field,
            attach,
            p,
            cx,
        )
    }
    pub(in crate::shell) fn pano_payload(
        &mut self,
        ws: &str,
        allow: bool,
        title: &str,
        body: &str,
        cx: &Cx,
    ) -> Option<Value> {
        let defaults = pano_defaults(self.work.data.as_ref().unwrap_or(&Value::Null), allow, ws);
        let payload = task_payload(self, ws, false, &defaults, title, body, cx);
        if payload.is_none() {
            self.toast = Some(std::mem::take(&mut self.work.error))
        }
        payload
    }
    pub(in crate::shell) fn close_pano_options(&mut self) -> bool {
        if self.work.get("option").is_empty() {
            return false;
        }
        self.work.set("option", "");
        true
    }
    pub(in crate::shell) fn reset_pano_options(&mut self) {
        if base(&self.work.route) == "/pano" {
            self.work.clear()
        }
    }
}
#[test]
fn pano_uses_only_the_supervisors_clear_default() {
    let data = json!({"clearable":["w"],"workspace":{"clearContextDefault":true}});
    assert_eq!(
        pano_defaults(&data, true, "w"),
        json!({"allowAllCommands":true,"clearContext":true})
    );
    assert_eq!(
        pano_defaults(&data, false, "x"),
        json!({"allowAllCommands":false,"clearContext":false})
    );
}

pub(super) fn render(
    t: &mut Desktop,
    p: Palette,
    viewport: f32,
    viewport_height: f32,
    cx: &mut Cx,
) -> Div {
    use ui::editor::Inline;
    let page_width = viewport
        - if viewport < 1024. {
            0.
        } else if t.collapsed {
            34.
        } else {
            274.
        };
    let small = page_width < 768.;
    let compact = page_width < 640.;
    let room = page_width - if compact { 24. } else { 32. };
    // The web pads its column by 4, 8 and 16 px as it widens.
    let padding = if compact {
        4.
    } else if small {
        8.
    } else {
        16.
    };
    let expanded = t.work.enabled("expanded", false);
    let width = t
        .work
        .form_size
        .width
        .unwrap_or(if expanded { room } else { 1024. })
        .min(room);
    let limit = (viewport_height - 395.).max(160.);
    let height = t
        .work
        .form_size
        .height
        .unwrap_or(if expanded { limit } else { 160. })
        .clamp(160., limit);

    let ws = segment(&t.path, "workspaces");
    let edit = segment(&t.path, "tasks");
    let editing = edit != "new";
    let home = t
        .board
        .space(&ws)
        .filter(|s| !s.parent.is_empty())
        .map_or(&ws, |w| &w.parent)
        .clone();
    if !editing && home != ws {
        t.path = new_task(&ws, &home);
        t.work.route = t.path.clone();
    }
    let requested = query(&t.path, "fork").to_owned();
    if t.work.get("last-link") != requested {
        t.work.set("target", &requested);
        t.work.set("last-link", requested)
    }
    let target = if editing {
        ws.clone()
    } else {
        selected(t, &home)
    };
    let load_ws = ws.clone();
    let family: Vec<String> = std::iter::once(home.clone())
        .chain(
            t.board
                .spaces
                .iter()
                .filter(|w| w.parent == home)
                .map(|w| w.id.clone()),
        )
        .collect();
    let demo = json!({"clearable":[home],"task":if editing{json!({"title":"Compare nightly observations","body":"Check the northern field.","cronSchedule":"0 9 * * *","assignee":"agent"})}else{Value::Null},"presets":[{"name":"Review","body":"Check the observations."}],"events":[{"id":"e0","name":"Published"}]});
    let load = move |api: Api| async move {
        let mut data = read(api.clone(), load_ws, edit).await?;
        data["clearable"] = json!(clearable(&api, family).await);
        Ok(data)
    };
    let Some(data) = t.load(demo, load, cx) else {
        return if t.work.loading {
            hint("Loading task…", p)
        } else {
            t.pending(p)
        };
    };
    let form = base(&t.path).to_owned();
    let original=t.work.originals.entry(form.clone()).or_insert_with(||if editing{data["task"].clone()}else{json!({"allowAllCommands":data["workspace"]["allowAllCommands"],"clearContext":data["workspace"]["clearContextDefault"]})}).clone();
    let name = t
        .board
        .space(&home)
        .map_or_else(|| home.clone(), |w| w.name.clone());
    let back = back_path(t.history.previous(), &home, false);
    let plain = Palette {
        rail: p.stage,
        accent: p.stage,
        ..p
    };
    let title = t.field("Task Title", string(&original, "title"), 1, plain, cx);
    title.update(cx, |e, _| {
        e.inline = Some(Inline {
            size: 13.,
            weight: FontWeight::BOLD,
            line: 19.5,
            height: 19.5,
        })
    });
    let body = t.field(
        "Instructions",
        string(&original, "body"),
        if t.work.enabled("expanded", false) {
            18
        } else {
            6
        },
        plain,
        cx,
    );
    body.update(cx, |e, _| {
        let mut menu = task_presets(&data);
        for skill in list(&data, "skills") {
            if skill["enabled"] == false || string(skill, "name").is_empty() {
                continue;
            }
            let name = format!("/{}", string(skill, "name"));
            menu.details.insert(
                name.clone(),
                (string(skill, "description").into(), "skill".into()),
            );
            menu.skills.push(name);
        }
        e.descriptions = menu.details;
        e.candidates = menu.skills;
        e.presets = menu.presets;
        e.inline = Some(Inline {
            size: 13.,
            weight: FontWeight::MEDIUM,
            line: 19.5,
            height: height - 20.,
        })
    });
    #[cfg(feature = "voice")]
    let voice_workspace = if target == "new" { &home } else { &target };
    let toolbar = task_tools(
        t,
        home.clone(),
        target.clone(),
        &data,
        &original,
        editing,
        compact,
        false,
        t.work.saving,
        &body,
        attach,
        p,
        cx,
    );
    let ready = !body.read(cx).value().trim().is_empty();
    let toolbar = row()
        .gap(px(if compact { 4. } else { 8. }))
        .px(px(12.))
        .py(px(8.))
        .bg(rgb(if t.dark { p.stage } else { 0xfcfcfd }))
        .min_h(px(if compact { 45. } else { 53. }))
        .border_t_1()
        .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
        .justify_between()
        .child(toolbar)
        .when(!compact, |d| {
            d.child(
                text(
                    if editing {
                        shortcut_hint!("", enter, " to save")
                    } else {
                        shortcut_hint!("", enter, " to create")
                    },
                    10.,
                    15.,
                    p.muted,
                )
                .flex_none()
                .font_weight(FontWeight::MEDIUM),
            )
        })
        .child(
            button(
                "send",
                if editing { "Save task" } else { "Create task" },
                p,
                cx,
                |t, _, cx| submit(t, cx),
            )
            .size(px(if compact { 28. } else { 36. }))
            .rounded_full()
            .justify_center()
            .bg(rgb(p.accent))
            .when(!ready, |d| d.opacity(0.30))
            .child(icon(
                r#"<path stroke-width="2.5" d="M5 10l7-7m0 0l7 7m-7-7v18"/>"#,
                16.,
                p.stage,
            )),
        );
    let mut files = actions();
    for (i, file) in t.work.files.get(&form).into_iter().flatten().enumerate() {
        files = files.child(chip(
            format!("{} ×", file.name()),
            false,
            p,
            cx,
            move |t, _, _| {
                if let Some(files) = t.work.files.get_mut(base(&t.path))
                    && i < files.len()
                {
                    files.remove(i);
                }
            },
        ))
    }
    let mut box_ = card(p).child(t.measure_agent_box())
        .border_color(rgb(p.ink)).shadow(ui::theme::shadow_lg()).relative()
        .child(
            row()
                .h(px(39.)).pt(px(8.)).gap(px(8.))
                .px(px(16.))
                .border_b_1()
                .border_color(rgb(p.line))
                .child(icon(
                    r#"<path stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"/>"#,
                    14.,
                    p.muted,
                ))
                .child(fill().relative().ml(px(4.)).child(title.clone()).when(title.read(cx).value().is_empty(),|v|v.child(
                    text(if editing {"Task Title"}else{"Task Title (optional)"},13.,19.5,if t.dark {0x52525c}else{p.muted}).font_weight(FontWeight::BOLD).absolute().inset_0().truncate())))
                .child(
                    button("expand", if expanded {"Restore editor size"}else{"Expand editor"}, p, cx, move |t, _, cx| {
                        let expanded = !t.work.enabled("expanded", false);
                        t.work.set("expanded", expanded.to_string());
                        t.work.form_size.width=None;
                        t.work.form_size.height=None;
                        cx.notify();
                    }).hint(if expanded {"Restore editor size"}else{"Expand editor"},Side::Top,p).size(px(22.)).justify_center()
                    .child(icon(
                        r#"<path stroke-width="2" d="M3.75 3.75v4.5m0-4.5h4.5m-4.5 0L9 9M3.75 20.25v-4.5m0 4.5h4.5m-4.5 0L9 15M20.25 3.75h-4.5m4.5 0v4.5m0-4.5L15 9m5.25 11.25h-4.5m4.5 0v-4.5m0 4.5L15 15"/>"#,
                        14.,
                        p.muted,
                    )),
                ),
        )
        .child(
            div().relative().min_h(px(height)).px(px(16.)).pt(px(12.)).pb(px(8.))
                .child(body.clone()).when(body.read(cx).value().is_empty(),|d|d.child(text("Provide detailed context or instructions...",13.,19.5,p.muted).font_weight(FontWeight::MEDIUM).absolute().top(px(12.)).left(px(16.)).right(px(16.))))
                .child(grip(Edge::Bottom,height,limit,p,cx)))
        .child(files);
    #[cfg(feature = "voice")]
    {
        box_ = box_.children(t.voice_status(&body, voice_workspace, p, cx));
    }
    box_ = box_
        .child(toolbar)
        .when(t.work.get("option") == "Fork", |d| {
            d.child(
                options(t, &home, &target, &data, &original, p, cx).on_mouse_down_out(cx.listener(
                    |t, _, _, cx| {
                        t.work.set("option", "");
                        cx.notify()
                    },
                )),
            )
        })
        .when(!small, |d| {
            d.child(grip(Edge::Left, width, room, p, cx)).child(grip(
                Edge::Right,
                width,
                room,
                p,
                cx,
            ))
        });
    let host = cx.weak_entity();
    let dragging = t.work.form_size.drag.is_some();
    box_ = box_.child(
        gpui::canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                if !dragging {
                    return;
                }
                let drag = host.clone();
                w.on_mouse_event(move |e: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = drag.update(cx, |t, cx| {
                            t.work.form_size.resize(
                                ui::scale::units(e.position.x),
                                ui::scale::units(e.position.y),
                                room,
                                limit,
                            );
                            cx.notify();
                        });
                    }
                });
                w.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = host.update(cx, |t, cx| {
                            t.work.form_size.drag = None;
                            cx.notify();
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0(),
    );
    if !t.work.get("conflict").is_empty() {
        let current: Value = serde_json::from_str(t.work.get("latest")).unwrap_or_default();
        let key = t.work.get("conflict");
        let mine: Value = serde_json::from_str(t.work.get("mine")).unwrap_or_default();
        box_ =
            box_.child(crate::screens::field_clash(
                key,
                &current[key],
                &mine,
                p,
                small,
            ))
            .child(actions().children(
                [("Keep mine", false), ("Use the saved one", true)].map(|(label, replace)| {
                    let saved = current[key].clone();
                    chip(label, false, p, cx, move |t, _, _| {
                        t.work.resolve(saved.clone(), replace)
                    })
                }),
            ));
    }
    let cancel = back.clone();
    column()
        .on_drop(cx.listener(move |t, paths: &gpui::ExternalPaths, _, cx| {
            // An edit saves no new files, so none are taken.
            if !t.work.saving && !editing {
                let files = paths.0.iter().filter(|p| p.is_file());
                let files = files.cloned().map(Upload::File).collect();
                let form = base(&t.path).to_owned();
                take_files(t, form, files, cx);
            }
        }))
        .when(cx.has_active_drag() && !editing, |d| {
            d.child(hint("Drop files to attach", p))
        })
        .flex_1()
        .min_h_0()
        .pt(px(if small { 20. } else { 8. }))
        .when(small, |d| d.px(px(8.)))
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
            let k = &e.keystroke;
            if k.key == "enter" && (k.modifiers.control || k.modifiers.platform) {
                submit(t, cx);
                cx.stop_propagation();
                cx.notify()
            } else if k.key == "escape" {
                // An open option closes first; the next press leaves.
                if t.work.get("option").is_empty() {
                    t.visit(cancel.clone());
                } else {
                    t.work.set("option", "");
                }
                cx.stop_propagation();
                cx.notify()
            }
        }))
        .child(workspace_form::header(
            &name,
            if editing { "Edit Task" } else { "New Task" },
            back.clone(),
            p,
            cx,
        ))
        .child(
            scroll("task-form")
                .items_center()
                .pt(px(if small { 32. } else { 64. }))
                .px(px(padding))
                .child(
                    column()
                        .flex_shrink_0()
                        .w_full()
                        .max_w(px(width))
                        .child(
                            {
                                let prompt = if editing {
                                    "Edit Task"
                                } else {
                                    "What do you want to achieve?"
                                };
                                if small {
                                    ui::rows::tracked(
                                        prompt,
                                        20.,
                                        -0.5,
                                        p.button,
                                        FontWeight::BLACK,
                                    )
                                    .line_height(px(28.))
                                    .justify_center()
                                } else {
                                    ui::rows::tracked(
                                        prompt,
                                        30.,
                                        -0.75,
                                        p.button,
                                        FontWeight::BLACK,
                                    )
                                    .line_height(px(36.))
                                    .justify_center()
                                }
                            }
                            .mb(px(32.)),
                        )
                        .child(box_)
                        .child(
                            row().justify_end().mt(px(16.)).child(
                                button("cancel", "Cancel", p, cx, move |t, _, _| {
                                    t.visit(back.clone())
                                })
                                .h(px(38.))
                                .px(px(17.))
                                .child(ui::rows::tracked(
                                    "CANCEL",
                                    11.,
                                    1.1,
                                    p.quiet,
                                    FontWeight::BLACK,
                                )),
                            ),
                        ),
                ),
        )
}
#[test]
fn draft_and_conflict() {
    let mut pages = Pages {
        route: "/workspaces/w/tasks/new?fork=a".into(),
        ..Default::default()
    };
    pages.set("target", "f");
    pages.route = "/workspaces/w/tasks/new?fork=b".into();
    assert_eq!(pages.get("target"), "f");
    pages.route = "/workspaces/z/tasks/new".into();
    assert_eq!(pages.get("target"), "");
    let orig = json!({"title":"old","body":"text"});
    let latest = json!({"title":"old","body":"other"});
    let mine = json!({"title":"new","body":"text"});
    assert_eq!(
        changes(&orig, &latest, &mine).unwrap(),
        json!({"title":"new"})
    );
    assert_eq!(
        changes(&orig, &json!({"title":"their"}), &mine).unwrap_err(),
        "title"
    );
    assert_eq!(
        back_path(Some("/kanban?member=x"), "w", true),
        "/kanban?member=x"
    );
    assert_eq!(back_path(None, "w", true), "/workspaces/w?scheduled=true");
    assert_eq!(cron(Schedule::None).unwrap(), "");
    assert!(
        cron(Schedule::Daily(chrono::NaiveTime::MIN))
            .unwrap()
            .ends_with("* * *")
    );
}

#[tokio::test]
#[ignore = "creates disposable records on an isolated pinned backend"]
async fn pinned_workspace_flow() -> ApiResult<()> {
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    r::post_auth_root_login(&r::PostAuthRootLoginBody {
        root_token: Some(std::env::var("CLIENT_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&api)
    .await?;
    let name = format!("workspace-{}", chrono::Utc::now().timestamp_millis());
    let id = r::post_workspaces(&Default::default())
        .json(&json!({"workspace":{"name":name,"description":"Review observations"}}))
        .send(&api)
        .await?
        .workspace
        .unwrap()
        .id
        .unwrap();
    let setup = read(api.clone(), id.clone(), "new".into()).await?;
    assert_eq!(setup["workspace"]["name"], name);
    let current = r::get_workspaces_id(&id).send(&api).await?;
    let base = json!(current.workspace);
    let draft = json!({"description":"Review calibration","inputSendDelaySeconds":5});
    let changes = workspace_settings::patch(
        &base,
        &base,
        &draft,
        current.updates_keep_omitted == Some(true),
    )
    .unwrap();
    r::patch_workspaces_id(&id, &Default::default())
        .json(&json!({"workspace":changes}))
        .send(&api)
        .await?;
    let updated = r::get_workspaces_id(&id)
        .send(&api)
        .await?
        .workspace
        .unwrap();
    assert_eq!(updated.name.as_deref(), Some(name.as_str()));
    assert_eq!(updated.description.as_deref(), Some("Review calibration"));
    assert_eq!(updated.input_send_delay_seconds, Some(5));
    let preset = json!({"name":"review","body":"Check results"});
    r::post_workspaces_id_presets(&id, &Default::default())
        .json(&preset)
        .send(&api)
        .await?;
    assert_eq!(
        read(api.clone(), id.clone(), "new".into()).await?["presets"][0]["body"],
        "Check results"
    );
    r::put_workspaces_id_presets_name(&id, "review", &Default::default())
        .json(&json!({"name":"review","body":"Check again"}))
        .send(&api)
        .await?;
    r::delete_workspaces_id_presets_name(&id, "review")
        .send(&api)
        .await?;
    // Workspace creation and fork creation share the server rate limit.
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let fork = r::post_workspaces_id_forks(&id, &Default::default())
        .json(&json!({"name":format!("{name}-fork001")}))
        .send(&api)
        .await?
        .workspace
        .unwrap()
        .id
        .unwrap();
    let mut task = json!({"title":"Review","body":"Check observations","createdBy":"human","assignee":"agent","status":"cron","cronSchedule":"0 9 * * *","allowAllCommands":false,"clearContext":false});
    let key = r::post_workspaces_id_tasks(&fork, &Default::default())
        .json(&json!({"task":task}))
        .send(&api)
        .await?
        .task
        .unwrap()
        .id
        .unwrap();
    let edit = read(api.clone(), fork.clone(), key.clone()).await?;
    assert_eq!(edit["task"]["title"], "Review");
    task["title"] = json!("Updated");
    r::put_workspaces_id_tasks_task_id_scheduled(&fork, &key, &Default::default())
        .json(&json!({"task":task}))
        .send(&api)
        .await?;
    assert_eq!(
        read(api.clone(), fork.clone(), key.clone()).await?["task"]["title"],
        "Updated"
    );
    r::get_workspaces_id_memories(&id).send(&api).await?;
    r::get_workspaces_id_skills(&id).send(&api).await?;
    r::get_account_paused_tasks().send(&api).await?;
    r::get_account_paused_work().send(&api).await?;
    r::get_workspaces_id_stats(&id)
        .query("range", "7d")
        .send(&api)
        .await?;
    r::get_stats().query("range", "7d").send(&api).await?;
    r::delete_workspaces_id_tasks_task_id(&fork, &key)
        .send(&api)
        .await?;
    r::post_workspaces_id_merge(&fork, &Default::default())
        .json(&json!({"deleteFolder":false}))
        .send(&api)
        .await?;
    r::delete_workspaces_id(&id).send(&api).await?;
    Ok(())
}

#[gpui::test]
fn escape_closes_an_open_option_before_leaving(cx: &mut gpui::TestAppContext) {
    let path = "/workspaces/w0/tasks/new";
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.work.set("option", "Schedule");
            let field = d.work.fields[&d.work.key("Instructions")].clone();
            w.focus(&field.focus_handle(cx), cx);
        });
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| {
        let d = app.read(cx);
        assert_eq!(d.path, path);
        assert!(d.work.get("option").is_empty());
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_ne!(app.read(cx).path, path));
}

#[gpui::test]
fn a_pasted_file_is_attached_to_the_new_task(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    let field = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.read(cx).work.fields[&app.read(cx).work.key("Instructions")].clone()
    });
    let path = std::path::PathBuf::from("/tmp/notes.txt");
    let pasted = gpui::ExternalPaths([path.clone()].into_iter().collect());
    field.update(cx, |_, cx| {
        cx.emit(EditorEvent::Attach(vec![
            gpui::ClipboardEntry::ExternalPaths(pasted),
        ]))
    });
    cx.run_until_parked();
    app.read_with(cx, |d, _| {
        let files = &d.work.files["/workspaces/w0/tasks/new"];
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name(), "notes.txt");
    });
}

#[gpui::test]
fn the_fork_picker_says_what_each_agent_is_on(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    app.update(cx, |d, _| {
        let root = d.board.space("w0").unwrap().name.clone();
        let fork = d.board.spaces.iter_mut().find(|w| w.id == "w1").unwrap();
        fork.parent = "w0".into();
        fork.name = format!("{root} North");
        fork.connected = false;
        fork.overview = None;
        let parent = d.board.spaces.iter_mut().find(|w| w.id == "w0").unwrap();
        parent.connected = true;
        parent.overview = None;
        let rows = takers(&d.board, "w0");
        assert_eq!((rows[0].0.as_str(), rows[0].2.as_str()), ("w0", "Free"));
        let north = rows.iter().find(|r| r.0 == "w1").unwrap();
        assert_eq!(
            (north.1.as_str(), north.2.as_str()),
            ("north", "No agent running")
        );
        assert_eq!(rows.last().unwrap().1, "New fork");
        d.board.archived.insert("w0".into());
        let left = takers(&d.board, "w0");
        assert!(left.iter().all(|r| r.0 != "w0" && r.0 != "new"));
    });
}
