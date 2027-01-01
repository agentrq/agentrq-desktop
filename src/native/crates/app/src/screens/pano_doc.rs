// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V020. Drafts keep their original version until save or an explicit reload.
use super::{pano::*, *};
use std::{ops::Range, rc::Rc};
use ui::editor::{Editor, Mode};
#[derive(Default)]
pub(super) struct Article {
    pub doc: Option<Doc>,
    pub revision: Option<u64>,
    pub loading: bool,
    pub error: Option<String>,
    pub enlarged: bool,
    editing: bool,
    preview: bool,
    conflict: bool,
    busy: bool,
    color: String,
    files: Vec<r::PanoUpload>,
    pending: Vec<r::PanoUpload>,
    shares: Vec<r::PanoDocShare>,
    teams: Vec<r::Team>,
    share_error: Option<String>,
    initialized: bool,
    draft_version: Option<i64>,
    mention: MentionMenu,
    lookup: TaskLookup,
}
#[derive(Default)]
struct TaskLookup {
    active: Option<(String, usize)>,
    tasks: Option<Vec<crate::model::Task>>,
    generation: u64,
}
impl TaskLookup {
    // A new # starts a fresh request. Further typing only filters the result.
    fn begin(&mut self, space: &str, start: usize) -> Option<u64> {
        if self
            .active
            .as_ref()
            .is_some_and(|(id, pos)| id == space && *pos == start)
        {
            return None;
        }
        self.active = Some((space.into(), start));
        self.generation += 1;
        self.tasks = None;
        Some(self.generation)
    }
    fn accepts(&self, generation: u64) -> bool {
        self.active.is_some() && self.generation == generation
    }
}
#[test]
fn mentions_refresh_once_and_ignore_old_responses() {
    let mut state = TaskLookup::default();
    let first = state.begin("a", 5).unwrap();
    assert!(state.accepts(first));
    assert_eq!(state.begin("a", 5), None);
    state.tasks = Some(Vec::new());
    let next = state.begin("b", 5).unwrap();
    assert!(state.tasks.is_none());
    assert!(!state.accepts(first));
    assert!(state.accepts(next));
    let later = state.begin("b", 15).unwrap();
    state.active = None;
    assert!(!state.accepts(later));
    assert!(state.begin("b", 15).is_some());
}

impl Article {
    // Keep the conflicted draft, including uploads, until a replacement is available.
    fn finish_reload(&mut self, result: Result<Doc>) -> Option<Doc> {
        self.busy = false;
        match result {
            Ok(doc) => {
                self.doc = Some(doc.clone());
                Some(doc)
            }
            Err(e) => {
                self.error = Some(classify(&e).1);
                None
            }
        }
    }
}
pub(super) fn doc_action(
    id: &'static str,
    label: &'static str,
    p: Palette,
    cx: &Cx,
    act: impl Fn(&mut Desktop, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let path = match label {
        "Enlarge" => {
            r#"<path stroke-width="2" d="M3.75 3.75v4.5m0-4.5h4.5m-4.5 0L9 9M3.75 20.25v-4.5m0 4.5h4.5m-4.5 0L9 15M20.25 3.75h-4.5m4.5 0v4.5m0-4.5L15 9m5.25 11.25h-4.5m4.5 0v-4.5m0 4.5L15 15"/>"#
        }
        "Shrink" | "Reduce" => {
            r#"<path stroke-width="2" d="M9 9V4.5M9 9H4.5M9 9 3.75 3.75M9 15v4.5M9 15H4.5M9 15l-5.25 5.25M15 9h4.5M15 9V4.5M15 9l5.25-5.25M15 15h4.5M15 15v4.5m0-4.5 5.25 5.25"/>"#
        }
        "Make it a task" => PANO_TASK,
        "Edit" => {
            r#"<path stroke-width="1.75" d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L6.832 19.82a4.5 4.5 0 0 1-1.897 1.13l-2.685.8.8-2.685a4.5 4.5 0 0 1 1.13-1.897L16.863 4.487Z"/>"#
        }
        _ => PANO_DELETE,
    };
    let dark = p.stage == ui::theme::DARK.stage;
    let surface = p.on(if label == "Delete" {
        ui::theme::Interaction::ToolbarDelete
    } else {
        ui::theme::Interaction::Toolbar
    });
    let ink = if dark { 0xd4d4d8 } else { 0x4a5565 };
    button(id, label, surface, cx, act)
        .tooltip(ui::tooltip::title(if label == "Reduce" {
            "Shrink"
        } else {
            label
        }))
        .relative()
        .size(px(36.))
        .border_1()
        .bg(rgb(if dark { p.line } else { p.stage }))
        .border_color(rgb(if dark { p.rail } else { p.line }))
        .rounded(px(8.))
        .child(ui::motion::Hover(
            format!("toolbar-{id}").into(),
            move |t| {
                row()
                    .id("glyph")
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .child(icon(
                        path,
                        16.,
                        ui::motion::tint(ink, surface.hover_ink(), t),
                    ))
            },
        ))
}
fn classify(e: &Error) -> (bool, String) {
    match e{
 Error::Http(409,v) if v["error"]["reason"]=="filesBusy"||v["reason"]=="filesBusy"=>(false,"File processing is busy. Retry when ready.".into()),
 Error::Http(409,_)=>(true,"This note changed while you were editing it, so your changes were not saved. Copy what you need from your draft, then load the latest version, which replaces it.".into()),
 Error::Http(404,_)=>(false,"This note does not exist or has expired.".into()),
 _=>(false,failure(e))
 }
}
fn link_name(name: &str) -> String {
    let mut out = String::new();
    let mut bad = false;
    for c in name.chars().skip_while(|c| !c.is_ascii_alphanumeric()) {
        if out.len() == 128 {
            break;
        }
        if c.is_ascii_alphanumeric() || "._-".contains(c) {
            out.push(c);
            bad = false
        } else if !bad {
            out.push('-');
            bad = true
        }
    }
    if out.is_empty() { "file".into() } else { out }
}
fn add_link(md: &mut String, files: &mut Vec<r::PanoUpload>, mut file: r::PanoUpload) {
    file.filename = Some(link_name(file.filename.as_deref().unwrap_or_default()));
    files.retain(|old| old.filename != file.filename);
    if !md.is_empty() && !md.ends_with('\n') {
        md.push_str("\n\n");
    }
    md.push_str(&link(&file));
    files.push(file);
}
#[test]
fn links_keep_indentation_and_replace_uploads() {
    let mut files = vec![];
    let mut md = "    code".to_string();
    for data in ["one", "two"] {
        add_link(
            &mut md,
            &mut files,
            r::PanoUpload {
                filename: Some("a b.png".into()),
                mime_type: Some("image/png".into()),
                data: Some(data.into()),
                ..Default::default()
            },
        );
        md.push('\n');
    }
    assert_eq!(md, "    code\n\n![a-b.png](a-b.png)\n![a-b.png](a-b.png)\n");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].data.as_deref(), Some("two"));
}
fn link(f: &r::PanoUpload) -> String {
    let name = f.filename.as_deref().unwrap_or_default();
    let prefix = if f
        .mime_type
        .as_deref()
        .unwrap_or_default()
        .starts_with("image/")
    {
        "!"
    } else {
        ""
    };
    format!("{prefix}[{name}]({name})")
}
#[derive(Clone, Debug, PartialEq)]
struct Item {
    line: usize,
    at: usize,
    title: String,
    done: bool,
    assigned: bool,
    manual: bool,
    /// Assigned and not yet done: the server keeps the box as the task is, so
    /// it is not ticked by hand.
    follows: bool,
}
/// Whether the task link closing an item's line says its task is finished.
fn finished(line: &str) -> bool {
    matches!(assignment_status(line), Some("completed" | "done"))
}
fn assignment_status(line: &str) -> Option<&str> {
    line.trim_end()
        .strip_suffix("\")")
        .and_then(|l| l.rsplit_once('"'))
        .and_then(|(_, title)| {
            title
                .split_whitespace()
                .find(|w| !matches!(*w, "manual" | "unticked"))
        })
}
#[test]
fn checklist_status_skips_manual_flags() {
    assert_eq!(
        assignment_status(r#"- [ ] test → [@A](/workspaces/w/tasks/t "manual ongoing")"#),
        Some("ongoing")
    );
    assert_eq!(assignment_status("no link"), None);
}
fn items(source: &str) -> Vec<Item> {
    let mut fence = None;
    source
        .lines()
        .enumerate()
        .filter_map(|(line, s)| {
            let raw = s.trim_start();
            if raw.starts_with("~~~") || raw.starts_with("\x60\x60\x60") {
                let ch = raw.as_bytes()[0];
                if fence == Some(ch) {
                    fence = None
                } else if fence.is_none() {
                    fence = Some(ch)
                }
                return None;
            }
            if fence.is_some() {
                return None;
            }
            let (marker, rest) = raw.split_once(char::is_whitespace)?;
            if !matches!(marker, "-" | "*" | "+")
                && !marker
                    .strip_suffix(['.', ')'])
                    .is_some_and(|n| n.parse::<u64>().is_ok())
            {
                return None;
            }
            let rest = rest.trim_start();
            let done = match rest.get(..3)? {
                "[x]" | "[X]" => true,
                "[ ]" => false,
                _ => return None,
            };
            let at = s.len() - rest.len() + 1;
            let (title, assigned) = rest[3..]
                .rsplit_once(" → [@")
                .filter(|(_, s)| s.contains("](/workspaces/") && s.contains("/tasks/"))
                .map_or((&rest[3..], false), |(s, _)| (s, true));
            let manual = assigned && s.trim_end().ends_with(" manual\")");
            Some(Item {
                line,
                at,
                title: title.trim().into(),
                done,
                assigned,
                manual,
                follows: assigned && !manual && !finished(s),
            })
        })
        .collect()
}
enum ItemEdit {
    Toggle,
    Manual,
    Assign(String, Key),
}
fn rewrite(source: &str, item: &Item, op: ItemEdit) -> String {
    let mut lines = source.split('\n').map(str::to_owned).collect::<Vec<_>>();
    let Some(line) = lines.get_mut(item.line) else {
        return source.into();
    };
    let mut done = item.done;
    match op {
        ItemEdit::Toggle => done = !done,
        ItemEdit::Assign(name, k) => {
            if item.assigned
                && let Some(pos) = line.rfind(" → [@")
            {
                line.truncate(pos)
            }
            let name = name.replace(['[', ']', '\n', '\r'], "");
            line.push_str(&format!(
                " → [@{name}](/workspaces/{}/tasks/{} \"notstarted\")",
                k.space, k.id
            ))
        }
        ItemEdit::Manual if item.assigned => {
            if item.manual {
                *line = line.replace(" manual\")", "\")");
                done = line.ends_with("\"completed\")") || line.ends_with("\"done\")")
            } else if let Some(last) = line.rfind("\")") {
                line.insert_str(last, " manual")
            } else if let Some(last) = line.rfind(')') {
                line.insert_str(last, " \"notstarted manual\"")
            }
        }
        _ => {}
    }
    line.replace_range(item.at..item.at + 1, if done { "x" } else { " " });
    lines.join("\n")
}
fn lifetime(value: &str) -> Result<i64> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    value
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or(Error::Invalid("Lifetime must be a positive number of days"))
}
pub(super) async fn share(
    api: &Api,
    id: &str,
    team: &str,
    version: i64,
    remove: bool,
) -> Result<()> {
    if remove {
        r::delete_pano_id_shares_team_id(id, team)
            .query("version", version)
            .send(api)
            .await?;
    } else {
        r::put_pano_id_shares_team_id(
            id,
            team,
            &r::TeamVersionRequest {
                version: Some(version),
                ..Default::default()
            },
        )
        .send(api)
        .await?;
    }
    Ok(())
}
async fn attach(api: &Api, id: &str, files: &[r::PanoUpload]) -> Result<()> {
    let req = r::post_pano_id_attachments(
        id,
        &r::PostPanoIdAttachmentsBody {
            files: Some(files.to_vec()),
            ..Default::default()
        },
    );
    limited(api, req, files).await?.send(api).await?;
    Ok(())
}
async fn comment(api: &Api, id: &str, text: String) -> Result<()> {
    r::post_pano_id_comments(
        id,
        &r::PostPanoIdCommentsBody {
            body: Some(text),
            ..Default::default()
        },
    )
    .send(api)
    .await?;
    Ok(())
}
impl Desktop {
    fn article(&mut self) -> &mut Article {
        self.pages
            .articles
            .entry(base(&self.path).into())
            .or_default()
    }
    fn reload_doc(&mut self, key: &str) {
        if let Some(a) = self.pages.articles.get_mut(key) {
            a.revision = None
        }
        self.pages.refresh()
    }
    fn reload_draft(&mut self, p: Palette, cx: &mut Cx) {
        let key = base(&self.path).to_owned();
        let a = self.article();
        if a.busy || !a.conflict {
            return;
        }
        a.busy = true;
        let id = key.rsplit('/').next().unwrap().to_owned();
        run(
            self.profile.clone(),
            cx,
            move |api| async move { read(&api, &id).await },
            move |t, result, cx| {
                let Some(a) = t.pages.articles.get_mut(&key) else {
                    return;
                };
                if base(&t.path) != key {
                    a.busy = false;
                    return;
                }
                if let Some(doc) = a.finish_reload(result) {
                    t.start_draft(&doc, p, cx);
                }
            },
        )
    }
    fn start_draft(&mut self, d: &Doc, p: Palette, cx: &mut Cx) {
        let id = d.id.as_deref().unwrap_or("new");
        let a = self.article();
        a.draft_version = d.version;
        a.editing = true;
        a.preview = false;
        a.conflict = false;
        a.files.clear();
        a.error = None;
        a.color = paper(d.color.as_deref().unwrap_or("")).name.into();
        let n = &mut self.pages.notes;
        for (label, value, mode) in [
            ("Title", d.title.clone().unwrap_or_default(), Mode::Field),
            (
                "Write in markdown",
                d.markdown.clone().unwrap_or_default(),
                Mode::TextArea(12),
            ),
            (
                "Lives for",
                d.ttl_days.map(|v| v.to_string()).unwrap_or_default(),
                Mode::Field,
            ),
        ] {
            let field = n.field(id, label, &value, mode, p, cx);
            field.update(cx, |e, cx| e.set_value(&value, cx))
        }
    }
    fn load_doc(&mut self, id: &str, p: Palette, cx: &mut Cx) {
        let key = base(&self.path).to_owned();
        let revision = self.pages.revision;
        let edit = id == "new" || suffix(&self.path).contains("edit=1");
        let offline_demo = self.demo;
        let a = self.article();
        if a.loading || a.busy || a.editing || a.revision == Some(revision) {
            return;
        }
        a.revision = Some(revision);
        let initial = !a.initialized && edit;
        if offline_demo || id == "new" {
            if self.demo && !self.pages.notes.loaded {
                self.pages.notes.docs = demo();
                self.pages.notes.loaded = true
            }
            let d = if id == "new" {
                let color = suffix(&self.path)
                    .strip_prefix("?color=")
                    .unwrap_or("yellow");
                Doc {
                    id: Some("new".into()),
                    color: Some(paper(color).name.into()),
                    ..Default::default()
                }
            } else {
                self.pages
                    .notes
                    .docs
                    .iter()
                    .find(|d| d.id.as_deref() == Some(id))
                    .cloned()
                    .unwrap_or_else(|| Doc {
                        id: Some(id.into()),
                        ..demo().remove(0)
                    })
            };
            let a = self.article();
            a.doc = Some(d.clone());
            a.initialized = true;
            if offline_demo && a.teams.is_empty() {
                a.teams.push(r::Team {
                    id: Some("red".into()),
                    name: Some("Sky survey".into()),
                    version: Some(1),
                    ..Default::default()
                })
            }
            if initial {
                self.start_draft(&d, p, cx)
            }
            return;
        }
        a.loading = true;
        let doc_id = id.to_owned();
        let with_teams = !self.connection.teams.is_empty();
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                let d = read(&api, &doc_id).await?;
                let sharing = if with_teams {
                    Some(
                        async {
                            let teams = r::get_teams().send(&api).await?.teams.unwrap_or_default();
                            let shares = r::get_pano_id_shares(&doc_id)
                                .send(&api)
                                .await?
                                .shares
                                .unwrap_or_default();
                            Ok::<_, Error>((teams, shares))
                        }
                        .await,
                    )
                } else {
                    None
                };
                Ok((d, sharing))
            },
            move |t, res, cx| {
                let Some(a) = t.pages.articles.get_mut(&key) else {
                    return;
                };
                a.loading = false;
                // A reader refresh may finish after the user opened the editor.
                if a.editing || a.busy {
                    a.revision = None;
                    return;
                }
                match res {
                    Ok((d, sharing)) => {
                        a.doc = Some(d.clone());
                        a.error = None;
                        a.initialized = true;
                        a.teams.clear();
                        a.shares.clear();
                        a.share_error = None;
                        if let Some(sharing) = sharing {
                            match sharing {
                                Ok((teams, shares)) => {
                                    a.teams = teams;
                                    a.shares = shares;
                                    a.share_error = None
                                }
                                Err(e) => a.share_error = Some(failure(&e)),
                            }
                        }
                        if initial && base(&t.path) == key {
                            t.start_draft(&d, p, cx)
                        }
                    }
                    Err(e) => {
                        if matches!(e, Error::Http(403 | 404, _)) {
                            a.doc = None;
                            a.initialized = false;
                        }
                        a.error = Some(classify(&e).1)
                    }
                }
            },
        )
    }
    fn save_draft(&mut self, id: &str, cx: &mut Cx) {
        let key = base(&self.path).to_string();
        let n = &self.pages.notes;
        let title = n.value(id, "Title", cx);
        let md = n.value(id, "Write in markdown", cx);
        let days = lifetime(&n.value(id, "Lives for", cx));
        let a = self.article();
        if a.busy || a.conflict {
            return;
        }
        let days = match days {
            Ok(v) => v,
            Err(e) => {
                a.error = Some(failure(&e));
                return;
            }
        };
        if title.trim().is_empty() || md.trim().is_empty() {
            a.error = Some("Enter a title and note text.".into());
            return;
        }
        let Some(mut doc) = a.doc.clone() else { return };
        doc.version = a.draft_version;
        doc.title = Some(title.trim().into());
        doc.markdown = Some(md.clone());
        doc.excerpt = Some(md);
        doc.color = Some(a.color.clone());
        doc.ttl_days = Some(days);
        let mut data = body(&doc);
        data.ttl_days = Some(days);
        data.color = doc.color.clone();
        data.files = Some(a.files.clone());
        a.busy = true;
        a.error = None;
        let id = id.to_string();
        if self.demo {
            if id == "new" {
                doc.id = Some(format!("d{}", chrono::Utc::now().timestamp_millis()))
            }
            self.saved(key, Ok(doc));
            return;
        }
        run(
            self.profile.clone(),
            cx,
            move |api| async move { save(&api, &id, data).await },
            move |t, res, _| t.saved(key, res),
        )
    }
    fn saved(&mut self, key: String, res: Result<Doc>) {
        let Some(a) = self.pages.articles.get_mut(&key) else {
            return;
        };
        a.busy = false;
        match res {
            Ok(d) => {
                let target = format!("/pano/{}", d.id.as_deref().unwrap_or_default());
                self.pages.notes.write(d);
                self.pages.articles.remove(&key);
                self.pages.refresh();
                if base(&self.path) == key {
                    self.visit(target)
                } else {
                    self.toast = Some("Saved.".into());
                }
            }
            Err(e) => {
                let (conflict, msg) = classify(&e);
                a.conflict = conflict;
                if base(&self.path) != key {
                    self.toast = Some(Self::save_failure(&e, &msg));
                }
                a.error = Some(msg)
            }
        }
    }
    fn note_files(&mut self, draft: bool, cx: &mut Cx) {
        let key = base(&self.path).to_owned();
        let id = key.rsplit('/').next().unwrap().to_owned();
        let a = self.article();
        if a.busy {
            return;
        }
        a.busy = true;
        pick(self, cx, move |t, res, cx| {
            let Some(a) = t.pages.articles.get_mut(&key) else {
                return;
            };
            a.busy = false;
            if base(&t.path) != key || a.editing != draft {
                return;
            }
            let files = match res {
                Ok(v) => v,
                Err(e) => {
                    a.error = Some(failure(&e));
                    return;
                }
            };
            if files.is_empty() {
                return;
            }
            if draft {
                let mut md = t.pages.notes.value(&id, "Write in markdown", cx);
                for f in files {
                    add_link(&mut md, &mut a.files, f);
                }
                t.pages.notes.set(&id, "Write in markdown", &md, cx)
            } else {
                a.pending = files;
                t.attach_note(key, cx)
            }
        })
    }
    fn attach_note(&mut self, key: String, cx: &mut Cx) {
        let Some(a) = self.pages.articles.get_mut(&key) else {
            return;
        };
        if a.busy || a.pending.is_empty() {
            return;
        }
        let id = key.rsplit('/').next().unwrap().to_owned();
        if self.demo {
            if let Some(d) = &mut a.doc {
                d.attachments
                    .get_or_insert_default()
                    .extend(a.pending.drain(..).map(|f| r::PanoFile {
                        id: f.filename.clone(),
                        filename: f.filename,
                        ..Default::default()
                    }));
                self.pages.notes.write(d.clone())
            }
            return;
        }
        a.busy = true;
        let files = a.pending.clone();
        run(
            self.profile.clone(),
            cx,
            move |api| async move { attach(&api, &id, &files).await },
            move |t, res, _| {
                if let Some(a) = t.pages.articles.get_mut(&key) {
                    a.busy = false;
                    match res {
                        Ok(()) => {
                            a.pending.clear();
                            t.reload_doc(&key)
                        }
                        Err(e) => a.error = Some(classify(&e).1),
                    }
                }
            },
        )
    }
    fn expand_note_diagram(&mut self, language: String, source: String, cx: &mut Cx) {
        let path = self.path.clone();
        self.request += 1;
        let serial = self.request;
        cx.spawn(async move |this, cx| {
            let display = cx
                .background_executor()
                .spawn(async move { crate::attachment::diagram(&language, &source) })
                .await;
            let _ = this.update(cx, |t, cx| {
                if t.path == path && t.request == serial {
                    t.present_file(display);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn open_note_file(
        &mut self,
        d: Doc,
        file: r::PanoFile,
        download: bool,
        cx: &mut Cx,
    ) {
        let id = d.id.unwrap_or_default();
        let fid = file.id.unwrap_or_default();
        let name = file.filename.unwrap_or_default();
        let mime = file.mime_type.unwrap_or_default();
        let suggested = name.clone();
        let team = self.team().trim_start_matches("/teams/").to_owned();
        let path = self.path.clone();
        self.request += 1;
        let serial = self.request;
        if self.demo {
            self.present_file(crate::attachment::open(
                name,
                &mime,
                b"Nightly observations\n\nCheck the gain.".to_vec(),
            ));
            return;
        }
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                let req = if team.is_empty() {
                    r::get_pano_id_files_file_id(&id, &fid)
                } else {
                    r::get_teams_team_id_pano_doc_id_files_file_id(&team, &id, &fid)
                };
                let bytes = req.send(&api).await?;
                Ok(if download {
                    Err(bytes)
                } else {
                    Ok(crate::attachment::open(name.clone(), &mime, bytes).with_link(file.url))
                })
            },
            move |t, res, cx| {
                if t.path != path || serial != t.request {
                    return;
                }
                match res {
                    Err(Error::Http(404, _)) => {
                        t.present_file(crate::attachment::Display::Unavailable)
                    }
                    Err(e) => t.toast = Some(failure(&e)),
                    Ok(Ok(display)) => t.present_file(display),
                    Ok(Err(bytes)) => t.download_file(suggested, bytes.into(), None, cx),
                }
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conflict_and_busy_are_distinct() {
        assert!(classify(&Error::Http(409, json!({"error":{"message":"changed"}}))).0);
        assert!(!classify(&Error::Http(409, json!({"error":{"reason":"filesBusy"}}))).0);
        assert!(classify(&Error::Http(404, json!({}))).1.contains("expired"));
        assert_eq!(lifetime("").unwrap(), 0);
        assert_eq!(lifetime("20").unwrap(), 20);
        assert!(lifetime("-1").is_err());
        assert!(lifetime("0").is_err());
        assert_eq!(link_name(" ..a  b @.png"), "a-b-.png");
        assert_eq!(link_name("----"), "file");
    }
    #[test]
    fn edits_keep_unrelated_text() {
        let s = "~~~\n- [ ] example\n~~~\n  3. [ ] test α\n";
        let list = items(s);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "test α");
        assert_eq!(
            rewrite(s, &list[0], ItemEdit::Toggle),
            s.replace("3. [ ]", "3. [x]")
        );
        let s = rewrite(
            s,
            &list[0],
            ItemEdit::Assign(
                "north".into(),
                Key {
                    space: "w".into(),
                    id: "t".into(),
                },
            ),
        );
        let s = rewrite(&s, &items(&s)[0], ItemEdit::Manual);
        assert!(items(&s)[0].manual);
        let s = rewrite(&s, &items(&s)[0], ItemEdit::Manual);
        assert!(!items(&s)[0].manual);
    }
    #[tokio::test]
    #[ignore = "requires the isolated pinned server"]
    async fn live_notes() {
        let api = kanban_board::test_api().await;
        let file = r::PanoUpload {
            filename: Some("readings.md".into()),
            mime_type: Some("text/markdown".into()),
            data: Some("YWJj".into()),
            ..Default::default()
        };
        let mut draft = r::SavePanoDocRequest {
            title: Some("Readings".into()),
            markdown: Some(link(&file)),
            ttl_days: Some(14),
            color: Some("yellow".into()),
            files: Some(vec![file.clone()]),
            ..Default::default()
        };
        let doc = save(&api, "new", draft.clone()).await.unwrap();
        let id = doc.id.unwrap();
        let doc = read(&api, &id).await.unwrap();
        let fid = doc.files.unwrap()[0].id.clone().unwrap();
        assert_eq!(
            r::get_pano_id_files_file_id(&id, &fid)
                .send(&api)
                .await
                .unwrap(),
            b"abc"
        );
        draft.version = doc.version;
        draft.files = None;
        draft.title = Some("Revised".into());
        save(&api, &id, draft.clone()).await.unwrap();
        let err = save(&api, &id, draft).await.unwrap_err();
        assert!(classify(&err).0, "{err}");
        comment(&api, &id, "Review".into()).await.unwrap();
        attach(
            &api,
            &id,
            &[r::PanoUpload {
                filename: Some("log.md".into()),
                ..file
            }],
        )
        .await
        .unwrap();
        let d = read(&api, &id).await.unwrap();
        assert_eq!(d.comments.unwrap().len(), 1);
        assert_eq!(d.attachments.unwrap().len(), 1);
        r::delete_pano_id(&id).send(&api).await.unwrap();
    }
}

impl Desktop {
    fn post_comment(&mut self, d: Doc, cx: &mut Cx) {
        let id = d.id.clone().unwrap_or_default();
        let text = self.pages.notes.value(&id, "Comment", cx);
        if self.article().busy || text.trim().is_empty() {
            return;
        }
        if self.demo {
            let mut doc = d;
            doc.comments.get_or_insert_default().push(r::PanoComment {
                body: Some(text),
                ..Default::default()
            });
            self.pages.notes.write(doc.clone());
            self.article().doc = Some(doc);
            self.pages.notes.set(&id, "Comment", "", cx);
            return;
        }
        let key = base(&self.path).to_owned();
        let here = id.clone();
        let submitted = text.clone();
        let mentions = mention_targets(&text, &self.board.spaces);
        self.article().busy = true;
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                comment(&api, &id, text.clone()).await?;
                let mut failures = vec![];
                for (i, (s, target)) in mentions.into_iter().enumerate() {
                    if i > 0 {
                        tokio::time::sleep(std::time::Duration::from_millis(1100)).await
                    }
                    let msg = format!(
                        "> {text}\n\nYou were mentioned on Pano doc {id}. Read its comments and reply there."
                    );
                    let result = if let Some(task) = target.as_deref() {
                        r::post_workspaces_id_tasks_task_id_respond(
                            &s.id,
                            task,
                            &Default::default(),
                        )
                        .json(&json!({"response":{"action":"text","text":msg}}))
                        .send(&api)
                        .await
                        .map(|_| ())
                    } else {
                        task(
                            &api,
                            &s.id,
                            &format!("Pano • {}", d.title.as_deref().unwrap_or_default()),
                            &msg,
                            json!({}),
                            &[],
                            None,
                        )
                        .await
                        .map(|_| ())
                    };
                    if result.is_err() {
                        failures.push(s.name)
                    }
                }
                Ok(failures)
            },
            move |t, res, cx| {
                let Some(a) = t.pages.articles.get_mut(&key) else {
                    return;
                };
                a.busy = false;
                match res {
                    Ok(failed) => {
                        if t.pages.notes.value(&here, "Comment", cx) == submitted {
                            t.pages.notes.set(&here, "Comment", "", cx);
                        }
                        t.reload_doc(&key);
                        if !failed.is_empty() {
                            t.toast = Some(format!(
                                "Saved comment. Could not notify {}",
                                failed.join(", ")
                            ))
                        } else if base(&t.path) != key {
                            t.toast = Some("Saved.".into());
                        }
                    }
                    Err(e) => {
                        let message = failure(&e);
                        if base(&t.path) != key {
                            t.toast = Some(Self::save_failure(&e, &message));
                        }
                        a.error = Some(message);
                    }
                }
            },
        )
    }
    fn edit_item(
        &mut self,
        doc: Doc,
        item: Item,
        assign: Option<Space>,
        manual: bool,
        cx: &mut Cx,
    ) {
        let id = doc.id.clone().unwrap_or_default();
        let key = format!("/pano/{id}");
        let from_list = base(&self.path) == "/pano";
        let article = self.pages.articles.entry(key.clone()).or_default();
        if article.busy {
            return;
        }
        let op = if manual {
            ItemEdit::Manual
        } else {
            ItemEdit::Toggle
        };
        if self.demo {
            let mut d = doc;
            let op = assign.map_or(op, |s| {
                ItemEdit::Assign(
                    s.name,
                    Key {
                        space: s.id,
                        id: "t0".into(),
                    },
                )
            });
            d.markdown = Some(rewrite(
                d.markdown.as_deref().unwrap_or_default(),
                &item,
                op,
            ));
            d.excerpt = d.markdown.clone();
            d.checklist_done = Some(
                items(d.markdown.as_deref().unwrap())
                    .iter()
                    .filter(|i| i.done)
                    .count() as i64,
            );
            self.pages.notes.write(d.clone());
            article.doc = Some(d);
            return;
        }
        let assigned = assign.as_ref().map(|s| format!("Assigned to {}", s.name));
        article.busy = true;
        run(
            self.profile.clone(),
            cx,
            move |api| async move { apply_item(&api, &id, doc, item, op, assign, from_list).await },
            move |t, res, _| {
                if let Some(a) = t.pages.articles.get_mut(&key) {
                    a.busy = false;
                    match res {
                        Ok(warning) => {
                            t.reload_doc(&key);
                            if let Some(message) = warning.or(assigned) {
                                t.toast = Some(message)
                            }
                        }
                        Err(e) if classify(&e).0 => {
                            t.reload_doc(&key);
                            t.toast = Some("The note changed. Reloaded the latest version.".into())
                        }
                        Err(e) if from_list => t.toast = Some(failure(&e)),
                        Err(e) => a.error = Some(failure(&e)),
                    }
                }
            },
        )
    }
    fn switch_share(&mut self, id: String, team: r::Team, remove: bool, cx: &mut Cx) {
        if self.article().busy {
            return;
        }
        let key = base(&self.path).to_owned();
        let team_id = team.id.unwrap_or_default();
        let name = team.name.as_deref().unwrap_or("team");
        let notice = if remove {
            format!("Stopped sharing with {name}")
        } else {
            format!("Shared with {name}")
        };
        if self.demo {
            let a = self.article();
            if remove {
                a.shares.retain(|s| s.team_id.as_ref() != Some(&team_id))
            } else {
                a.shares.push(r::PanoDocShare {
                    team_id: Some(team_id),
                    ..Default::default()
                })
            }
            return;
        }
        self.article().busy = true;
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                share(
                    &api,
                    &id,
                    &team_id,
                    team.version.ok_or_else(missing)?,
                    remove,
                )
                .await
            },
            move |t, res, _| {
                if let Some(a) = t.pages.articles.get_mut(&key) {
                    a.busy = false;
                }
                t.reload_doc(&key);
                if res.is_ok() {
                    t.toast = Some(notice);
                }
                if let Err(e) = res {
                    t.toast = Some(if classify(&e).0 {
                        "Team membership changed. Review the latest settings.".into()
                    } else {
                        failure(&e)
                    })
                }
            },
        )
    }
}
/// Tick or assign one checklist line. A list carries a truncated excerpt and
/// an assignment starts an agent, so both read the whole document first. The
/// answer is a warning when the task started and the note could not say so.
async fn apply_item(
    api: &Api,
    id: &str,
    doc: Doc,
    item: Item,
    op: ItemEdit,
    assign: Option<Space>,
    from_list: bool,
) -> Result<Option<String>> {
    let doc = if from_list || assign.is_some() {
        let full = read(api, id).await?;
        if !same_item(&full, &item) {
            return Err(Error::Http(409, json!({})));
        }
        full
    } else {
        doc
    };
    let started = assign.is_some();
    let op = if let Some(s) = assign {
        let msg = format!(
            "{}\n\nRead Pano doc {id} with the pano tool for context, files and comments.",
            item.title
        );
        let k = task(
            api,
            &s.id,
            &item.title.chars().take(200).collect::<String>(),
            &msg,
            json!({}),
            &[],
            None,
        )
        .await?;
        ItemEdit::Assign(s.name, k)
    } else {
        op
    };
    let mut data = body(&doc);
    data.markdown = Some(rewrite(
        doc.markdown.as_deref().unwrap_or_default(),
        &item,
        op,
    ));
    match save(api, id, data).await {
        Ok(_) => Ok(None),
        Err(e) if started => Ok(Some(format!(
            "The task was created, but the note was not marked. {}",
            failure(&e)
        ))),
        Err(e) => Err(e),
    }
}
/// A list or checklist button starts every line the selection touches, as on
/// the web, not only the selected part of it: the bytes to replace, and with what.
fn prefixed(text: &str, selection: Range<usize>, prefix: &str) -> (Range<usize>, String) {
    let start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    let lines = text[start..selection.end]
        .split('\n')
        .map(|line| format!("{prefix}{line}"))
        .collect::<Vec<_>>();
    (start..selection.end, lines.join("\n"))
}
#[test]
fn list_buttons_start_the_lines() {
    let text = "one\nbuy é milk\nlast";
    for (selection, range, block) in [
        (10..10, 4..10, "- buy é"),
        (4..4, 4..4, "- "),
        (1..8, 0..8, "- one\n- buy "),
        (0..0, 0..0, "- "),
    ] {
        assert_eq!(prefixed(text, selection, "- "), (range, block.to_owned()));
    }
    assert_eq!(prefixed("", 0..0, "- [ ] ").1, "- [ ] ");
}
fn inline_format(style: &str, selected: &str, start: usize) -> (String, Range<usize>) {
    let (wrap, placeholder) = match style {
        "Bold" => ("**", "bold"),
        "Italic" => ("_", "italic"),
        _ => ("`", "code"),
    };
    let inner = if selected.is_empty() {
        placeholder
    } else {
        selected
    };
    let at = start + wrap.len();
    (format!("{wrap}{inner}{wrap}"), at..at + inner.len())
}
#[test]
fn inline_placeholders_and_selection() {
    for (style, example, inside) in [
        ("Bold", "**bold**", 2..6),
        ("Italic", "_italic_", 1..7),
        ("Code", "`code`", 1..5),
    ] {
        assert_eq!(inline_format(style, "", 0), (example.to_owned(), inside));
    }
    assert_eq!(inline_format("Italic", "é", 3), ("_é_".into(), 4..6));
}
fn format_field(field: &Entity<Editor>, style: &str, w: &mut Window, cx: &mut Cx) {
    field.update(cx, |e, cx| {
        if matches!(style, "Bold" | "Italic" | "Code") {
            let range = e.selection();
            let (next, inside) = inline_format(style, &e.value()[range.clone()], range.start);
            e.type_over(range, &next, cx);
            e.select_range(inside, cx);
        } else {
            let prefix = if style == "List" { "- " } else { "- [ ] " };
            let (range, next) = prefixed(e.value(), e.selection(), prefix);
            e.type_over(range, &next, cx);
        }
        w.focus(&e.focus_handle(cx), cx)
    })
}

impl Desktop {
    pub(super) fn personal_doc(&mut self, p: Palette, w: &mut Window, cx: &mut Cx) -> Div {
        let key = base(&self.path).to_owned();
        if self.path.contains("/chat/") && w.viewport_size().width < px(1024.) {
            return div();
        }
        let id = key.rsplit('/').next().unwrap_or_default();
        if suffix(&self.path).contains("edit=1")
            && !self.article().editing
            && !self.article().loading
            && self.article().initialized
            && let Some(d) = self.article().doc.clone()
        {
            self.start_draft(&d, p, cx)
        }
        self.load_doc(id, p, cx);
        let width_for_page = width(self, w);
        let a = self.article();
        let mut bar = row()
            .w_full()
            .flex_wrap()
            .gap(px(8.))
            .child(
                button("back-pano", "Pano", p, cx, |t, _, _| {
                    t.visit("/pano".into())
                })
                .child(ui::rows::tracked(
                    "← PANO",
                    10.,
                    1.,
                    p.quiet,
                    FontWeight::BLACK,
                )),
            )
            .child(fill());
        let mut page = column()
            .flex_none()
            .gap(px(24.))
            .p(px(if width_for_page >= 768. { 16. } else { 24. }));
        let editing = a.editing;
        let busy = a.busy;
        let conflict = a.conflict;
        let doc = a.doc.clone();
        let error = a.error.clone();
        if let Some(d) = doc.as_ref().filter(|_| !editing) {
            let edit = d.clone();
            let delete = d.clone();
            if width(self, w) >= 1024. {
                bar = bar.child(
                    doc_action(
                        "enlarge",
                        if self.pages.notes.enlarged {
                            "Shrink"
                        } else {
                            "Enlarge"
                        },
                        p,
                        cx,
                        |t, _, _| {
                            t.pages.notes.enlarged = !t.pages.notes.enlarged;
                        },
                    )
                    .aria_toggled(if self.pages.notes.enlarged {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    }),
                )
            }
            if d.created_by_workspace_id.is_none() {
                let d = d.clone();
                let anchor = MenuAnchor::default();
                let hit = anchor.clone();
                bar = bar.child(
                    doc_action("task", "Make it a task", p, cx, move |t, w, cx| {
                        t.make_task(d.clone(), hit.bounds(), p, w, cx)
                    })
                    .relative()
                    .child(anchor.measure())
                    .when(self.pages.notes.making_task, |d| {
                        d.opacity(0.4)
                            .tab_stop(false)
                            .cursor_default()
                            .a11y_synthetic_children(ui::rows::disabled)
                    }),
                )
            }
            bar = bar
                .child(doc_action("edit", "Edit", p, cx, move |t, _, cx| {
                    t.start_draft(&edit, p, cx)
                }))
                .child(doc_action("delete", "Delete", p, cx, move |t, w, cx| {
                    t.delete_note(delete.clone(), p, w, cx)
                }))
        }
        page = page.child(bar);
        if busy {
            page = page.child(text("Working…", 12., 16., p.quiet))
        }
        if let Some(error) = error {
            page = page.child(
                text(error.clone(), 12., 18., 0xe7000b)
                    .id("note-error")
                    .role(gpui::Role::Alert)
                    .aria_label(error),
            );
            if conflict {
                let note = id.to_string();
                page = page.child(
                    row()
                        .gap(px(8.))
                        .child(
                            ui::copy::button(
                                "copy",
                                "Copy draft",
                                self.pages.notes.value(&note, "Write in markdown", cx),
                                p,
                            )
                            .caption("Copy draft")
                            .px(px(10.))
                            .h(px(27.)),
                        )
                        .child(chip("reload", "Load latest", p, cx, move |t, _, cx| {
                            t.reload_draft(p, cx)
                        })),
                )
            } else if !editing {
                page = page.child(chip("retry", "Retry", p, cx, |t, _, cx| {
                    if t.article().pending.is_empty() {
                        t.article().revision = None
                    } else {
                        t.attach_note(base(&t.path).to_owned(), cx)
                    }
                }))
            }
        }
        if w.viewport_size().width < px(1024.) {
            page = page.pb(px(56.));
        }
        if let Some(doc) = doc {
            page = page.child(if editing {
                self.note_editor(doc, width_for_page, p, w, cx)
            } else {
                self.note_reader(doc, false, p, w, cx)
            })
        } else if self.article().loading {
            page = page.child("Loading the note…")
        }
        let handle = self.scrolls.entry(format!("{key}/{editing}")).or_default();
        column().h_full().flex_1().min_w_0().child(
            column()
                .id(key)
                .track_scroll(handle)
                .overflow_y_scroll()
                .size_full()
                .child(page),
        )
    }

    pub(crate) fn note_shortcut(&mut self, key: &str, cmd: bool, cx: &mut Cx) -> bool {
        let path = base(&self.path);
        if self.commands.is_some()
            || self.popup.is_some()
            || self.preview.is_some()
            || !self.pages.articles.get(path).is_some_and(|a| a.editing)
        {
            return false;
        }
        if key == "escape" {
            self.cancel_edit();
            true
        } else if cmd && key == "s" {
            let id = path.rsplit('/').next().unwrap_or_default().to_owned();
            self.save_draft(&id, cx);
            true
        } else {
            false
        }
    }
    fn cancel_edit(&mut self) {
        if self.article().busy {
            return;
        }
        if base(&self.path) == "/pano/new" {
            self.pages.articles.remove("/pano/new");
            self.visit("/pano".into())
        } else {
            let a = self.article();
            a.editing = false;
            a.files.clear();
            a.error = None;
            a.conflict = false;
            a.revision = None;
            self.path = base(&self.path).into()
        }
    }
    fn note_editor(&mut self, d: Doc, width: f32, p: Palette, w: &mut Window, cx: &mut Cx) -> Div {
        let id = d.id.clone().unwrap_or_default();
        let a = self.article();
        let color = paper(&a.color);
        let preview = a.preview;
        let disabled = a.busy;
        let files = a.files.clone();
        let n = &mut self.pages.notes;
        let field = |label: &str| n.fields[&(id.clone(), label.into())].clone();
        let title = field("Title");
        let md = field("Write in markdown");
        let ttl = field("Lives for");
        if !ttl.read(cx).numeric {
            ttl.update(cx, |e, _| {
                e.numeric = true;
                e.placeholder = Some("Default".into());
            });
        }
        for f in [&title, &md, &ttl] {
            if f.read(cx).disabled != disabled {
                f.update(cx, |e, cx| {
                    e.disabled = disabled;
                    cx.notify()
                })
            }
        }
        let head = row()
            .px(px(20.))
            .h(px(72.))
            .gap(px(12.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .size(px(36.))
                    .justify_center()
                    .bg(rgb(if self.dark {0x27272a} else {0xf3f4f6}))
                    .rounded(px(8.))
                    .child(icon(
                        r#"<path stroke-width="1.75" d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L10.582 16.07a4.5 4.5 0 0 1-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 0 1 1.13-1.897l8.932-8.931Zm0 0L19.5 7.125M18 14v4.75A2.25 2.25 0 0 1 15.75 21H5.25A2.25 2.25 0 0 1 3 18.75V8.25A2.25 2.25 0 0 1 5.25 6H10"/>"#,
                        20.,
                        p.quiet,
                    )),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        text(
                            if id == "new" { "New note" } else { "Edit note" },
                            18.,
                            22.,
                            p.button,
                        )
                        .font_weight(FontWeight::BLACK),
                    )
                    .child(
                        text(
                            format!(
                                "Pano · {}",
                                d.title.as_deref().unwrap_or("every workspace can read it")
                            ),
                            11.,
                            16.5,
                            p.quiet,
                        )
                        .truncate(),
                    ),
            )
            .child(
                button("close-note", "Cancel", p, cx, |t, _, _| t.cancel_edit()).tooltip(ui::tooltip::title("Cancel (Esc)"))
                    .size(px(36.))
                    .justify_center()
                    .child(icon(r#"<path stroke-width="1.75" d="M6 18 18 6M6 6l12 12"/>"#,20.,p.quiet)),
            );
        let weak = cx.weak_entity();
        let choices = ui::forms::segmented(
            "note-mode",
            "Note surface",
            vec!["Write".into(), "Preview".into()],
            usize::from(preview),
            ui::forms::SegmentStyle::Default,
            p,
            move |i, _, cx| {
                let _ = weak.update(cx, |t, cx| {
                    t.article().preview = i == 1;
                    cx.notify()
                });
            },
        );
        let tabs = row()
            .child(caps("Note surface", p.muted).font_weight(FontWeight::BOLD))
            .child(fill())
            .child(choices);
        let mut surface = sheet(color, self.dark)
            .flex_none()
            .gap(px(12.))
            .px(px(if width >= 640. { 20. } else { 12. }))
            .pt(px(22.))
            .pb(px(16.))
            .w_full()
            .max_w(px(672.))
            .min_h(px(if preview { 407. } else { 445. }));
        for f in [&title, &md] {
            f.update(cx, |e, _| {
                e.palette = Palette {
                    stage: color.bg,
                    button: color.ink,
                    ink: color.ink,
                    line: color.bg,
                    rail: color.bg,
                    ..p
                }
            })
        }
        use ui::editor::Inline;
        title.update(cx, |e, _| {
            e.inline = Some(Inline {
                size: 24.,
                weight: FontWeight::BLACK,
                line: 33.,
                height: 33.,
            })
        });
        md.update(cx, |e, _| {
            e.inline = Some(Inline {
                size: 14.,
                weight: FontWeight::NORMAL,
                line: 22.75,
                height: 288.,
            })
        });
        surface = surface
            .pt(px(36.))
            .px(px(if width >= 640. { 32. } else { 20. }))
            .child(div().relative().child(title.clone()).when(
                title.read(cx).value().is_empty(),
                |v| {
                    v.child(
                        text("Title", 24., 33., 0)
                            .opacity(0.3)
                            .font_weight(FontWeight::BLACK)
                            .absolute()
                            .top_0(),
                    )
                },
            ))
            .child(div().border_t_1().border_color(rgba(0x00000019)));
        surface = if preview {
            let body = md.read(cx).value().to_owned();
            surface.child(if body.trim().is_empty() {
                text("Nothing written yet.", 14., 23., color.body).italic()
            } else {
                markdown_files(&files, &body, color, p, Some(&d), 0, w, cx)
            })
        } else {
            surface.child(div().relative().child(md.clone()).when(md.read(cx).value().is_empty(),|v|v.child(text("Write in markdown. - [ ] starts a checklist item.\n\nFiles you add are linked here, like ![chart](chart.png).",14.,22.75,0).opacity(0.35).absolute().inset_0())))
        };
        let mut tools = row()
            .flex_wrap()
            .gap(px(4.))
            .p(px(4.))
            .rounded(px(8.))
            .bg(rgb(p.hover));
        for (label, path) in [
            (
                "Bold",
                "M6.75 3.744h-.753v8.25h7.125a4.125 4.125 0 0 0 0-8.25H6.75Zm0 0v.38m0 16.122h6.747a4.5 4.5 0 0 0 0-9.001h-7.5v9h.753Zm0 0v-.37m0-15.751h6a3.75 3.75 0 1 1 0 7.5h-6m0-7.5v7.5m0 0v8.25m0-8.25h6.375a4.125 4.125 0 0 1 0 8.25H6.75m.747-15.38h4.875a3.375 3.375 0 0 1 0 6.75H7.497v-6.75Zm0 7.5h5.25a3.75 3.75 0 0 1 0 7.5h-5.25v-7.5Z",
            ),
            (
                "Italic",
                "M5.248 20.246H9.05m0 0h3.696m-3.696 0 5.893-16.502m0 0h-3.697m3.697 0h3.803",
            ),
            (
                "List",
                "M8.25 6.75h12M8.25 12h12m-12 5.25h12M3.75 6.75h.007v.008H3.75V6.75Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0ZM3.75 12h.007v.008H3.75V12Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Zm-.375 5.25h.007v.008H3.75v-.008Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Z",
            ),
            (
                "Checklist item",
                "M9 12.75 11.25 15 15 9.75M4.5 4.5h15v15h-15z",
            ),
            (
                "Code",
                "M17.25 6.75 22.5 12l-5.25 5.25m-10.5 0L1.5 12l5.25-5.25m7.5-3-4.5 16.5",
            ),
            (
                "Add a file",
                "m18.375 12.739-7.693 7.693a4.5 4.5 0 0 1-6.364-6.364l10.94-10.94A3 3 0 1 1 19.5 7.372L8.552 18.32m.009-.01-.01.01m5.699-9.941-7.81 7.81a1.5 1.5 0 0 0 2.112 2.13",
            ),
        ] {
            if label == "Add a file" {
                tools = tools.child(div().w(px(1.)).mx(px(4.)).h(px(20.)).bg(rgb(p.rail)));
            }
            let f = md.clone();
            let path = format!(r#"<path stroke-width="1.75" d="{path}"/>"#);
            tools = tools.child(
                button(label, label, p, cx, move |t, w, cx| {
                    if t.article().busy {
                        return;
                    }
                    if label == "Add a file" {
                        t.note_files(true, cx)
                    } else {
                        t.article().preview = false;
                        format_field(&f, label, w, cx)
                    }
                })
                .tooltip(ui::tooltip::title(label))
                .size(px(36.))
                .justify_center()
                .child(icon(&path, 16., p.quiet)),
            )
        }
        let mut uploads = column().gap(px(4.));
        for (i, f) in files.iter().enumerate() {
            uploads = uploads.child(chip(
                ("remove", i),
                format!("{} ×", f.filename.as_deref().unwrap_or_default()),
                p,
                cx,
                move |t, _, _| {
                    let a = t.article();
                    if a.busy || i >= a.files.len() {
                        return;
                    }
                    a.files.remove(i);
                },
            ))
        }
        let mut colors = row()
            .id("paper-colors")
            .role(Role::RadioGroup)
            .aria_label("Color")
            .gap(px(8.));
        for s in PAPERS {
            let selected = color.name == s.name;
            let control = paper_card::link(s.name, s.label, cx, move |t, _, _| {
                if !t.article().busy {
                    t.article().color = s.name.into();
                }
            })
            .role(Role::RadioButton)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .tooltip(ui::tooltip::title(s.label))
            .flex_1()
            .relative()
            .h(px(44.));
            colors = colors.child(ui::motion::Hover(
                format!("swatch-{}", s.name).into(),
                move |t: f32| {
                    let scale = 1. + t * 0.05;
                    control.child(
                        row()
                            .absolute()
                            .left(gpui::relative((1. - scale) * 0.5))
                            .top(px(22. * (1. - scale)))
                            .w(gpui::relative(scale))
                            .h(px(44. * scale))
                            .justify_center()
                            .rounded(px(8.))
                            .bg(rgb(s.swatch))
                            .border_1()
                            .border_color(rgba(0x0000001a))
                            .when(selected, |d| {
                                d.shadow(vec![
                                    gpui::BoxShadow::new(px(0.), px(0.), rgb(p.accent).into())
                                        .spread_radius(px(4.)),
                                    gpui::BoxShadow::new(px(0.), px(0.), rgb(p.stage).into())
                                        .spread_radius(px(2.)),
                                ])
                                .child(icon(
                                    r#"<path stroke-width="3" d="m4.5 12.75 6 6 9-13.5"/>"#,
                                    16. * scale,
                                    s.ink,
                                ))
                            }),
                    )
                },
            ));
        }
        let save_label = if id == "new" {
            "Post note"
        } else {
            "Save changes"
        };
        let actions = row()
            .gap(px(8.))
            .flex_wrap()
            .when(id != "new", |v| {
                let dark = p.stage == ui::theme::DARK.stage;
                v.child(button("delete","Delete",p,cx,move |t,w,cx| {
                    if !t.article().busy {t.delete_note(d.clone(),p,w,cx)}
                }).size(px(38.)).rounded(px(4.)).justify_center().border_1()
                .border_color(rgb(if dark {0x5a2024} else {0xffc9c9}))
                .child(icon(r#"<path stroke-width="1.75" d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0"/>"#,20.,if dark {0xff6467} else {0xe7000b})))
            })
            .child(fill())
            .child(
                button("cancel", "Cancel", p, cx, |t, _, _| t.cancel_edit())
                    .h(px(38.)).px(px(17.))
                    .child(ui::rows::tracked("CANCEL", 11., 1.1, p.quiet, FontWeight::BLACK)),
            )
            .child(
                button("save", save_label, p, cx, move |t, _, cx| {
                    t.save_draft(&id, cx)
                })
                .h(px(38.))
                .px(px(20.))
                .bg(rgb(p.accent))
                .child(ui::rows::tracked(&save_label.to_uppercase(), 11., 1.1, p.stage, FontWeight::BLACK))
                .when(
                    disabled
                        || title.read(cx).value().trim().is_empty()
                        || md.read(cx).value().trim().is_empty(),
                    |s| s.opacity(0.5),
                ),
            );
        let label = |s: &'static str| text(s, 13., 19.5, p.button).font_weight(FontWeight::BLACK);
        let wide = width >= 1024.;
        let keycap = |key: &'static str| {
            text(key, 10., 15., p.muted)
                .px(px(4.))
                .rounded(px(4.))
                .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                .font_family(ui::fonts::system_mono())
        };
        let aside=column().min_w_0().gap(px(24.)).p(px(if width>=640.{24.}else{20.}))
            .when(wide,|s|s.w(px(340.)).flex_none().border_l_1())
            .when(!wide,|s|s.border_t_1()).border_color(rgb(p.line))
            .child(column().gap(px(8.)).child(row().child(label("Paper")).child(fill()).child(text(color.label,11.,16.5,p.quiet).font_weight(FontWeight::BOLD))).child(colors))
            .child(column().gap(px(8.)).child(label("Formatting")).child(tools)
                .child(text("A file is linked from the note as you add it, and dropped on save once nothing links it.",11.,16.5,p.muted))
                .when(!files.is_empty(),|d|d.child(uploads)))
            .child(column().gap(px(8.)).child(label("Lives for")).child(row().gap(px(8.)).child(div().w(px(96.)).child(ttl)).child(text("days after each save",12.,16.,p.quiet))))
            .child(column().gap(px(8.)).pt(px(8.)).child(actions).child(row().justify_end().gap(px(3.)).child(keycap(shortcut_hint!("", "S", ""))).child(text("to save ·",10.,15.,p.muted)).child(keycap("Esc")).child(text("to cancel",10.,15.,p.muted))));
        let surface_area = column()
            .min_w_0()
            .when(wide, |s| s.flex_1())
            .p(px(if width >= 640. { 32. } else { 20. }))
            .gap(px(24.))
            .bg(rgb(if self.dark { 0x121214 } else { 0xfbfcfd }))
            .child(tabs)
            .child(row().justify_center().child(surface));
        column()
            .rounded(px(12.))
            .bg(rgb(if self.dark { 0x18181b } else { p.stage }))
            .border_1()
            .border_color(rgb(p.line))
            .child(head)
            .child(
                (if wide {
                    row().items_stretch()
                } else {
                    column()
                })
                .child(surface_area)
                .child(aside),
            )
    }
}
// Documents cannot submit chat actions. Keep unsupported components as source,
// including media until the document file resolver can supply them.
fn note_surface(source: &str) -> Option<content::card::Surface> {
    let messages: Vec<serde_json::Value> = serde_json::from_str(source).ok()?;
    if messages.iter().any(|m| m["version"] != "1.0") {
        return None;
    }
    let mut surface = crate::records::surface(&json!({"type":"a2ui","messages":messages}))?;
    for node in &surface.components {
        if !matches!(
            node["component"].as_str()?,
            "Text" | "Row" | "Column" | "Card" | "Tabs" | "Divider" | "Icon" | "Chart"
        ) {
            return None;
        }
    }
    surface.status = content::card::Status::ReadOnly;
    Some(surface)
}

fn markdown(
    source: &str,
    color: Paper,
    p: Palette,
    doc: Option<&Doc>,
    section: usize,
    window: &mut Window,
    cx: &mut Cx,
) -> Div {
    markdown_files(&[], source, color, p, doc, section, window, cx)
}
fn markdown_files(
    uploads: &[r::PanoUpload],
    source: &str,
    color: Paper,
    p: Palette,
    doc: Option<&Doc>,
    section: usize,
    window: &mut Window,
    cx: &mut Cx,
) -> Div {
    let host = cx.weak_entity();
    let mut md = source.to_owned();
    let files: Vec<_> = doc
        .into_iter()
        .flat_map(|d| d.files.iter().flatten())
        .cloned()
        .collect();
    use crate::shell::inline_image::{self, Source};
    let mut pictures: Vec<_> = uploads
        .iter()
        .filter_map(|u| Some((u.filename.clone()?, None, Source::Draft(u.data.clone()?))))
        .collect();
    for f in &files {
        let name = f.filename.as_deref().unwrap_or_default();
        if let (Some(id), Some(fid)) = (doc.and_then(|d| d.id.clone()), f.id.clone()) {
            pictures.push((name.to_owned(), f.url.clone(), Source::Note(id, fid)));
        }
        if !name.is_empty() {
            md = md.replace(&format!("]({name})"), &format!("](attachment:{name})"))
        }
    }
    let note = doc.cloned();
    let send: content::SendAction = Rc::new(move |event, w, cx| {
        if let content::Action::AttachmentPreview { language, source } = event {
            let _ = host.update(cx, |t, cx| t.expand_note_diagram(language, source, cx));
        } else if let content::Action::Link(url) = event {
            if let Some(name) = url.strip_prefix("attachment:")
                && let Some(file) = files.iter().find(|f| f.filename.as_deref() == Some(name))
                && let Some(d) = &note
            {
                let _ = host.update(cx, |t, cx| {
                    t.open_note_file(d.clone(), file.clone(), false, cx)
                });
            } else if !url.starts_with("attachment:") {
                let _ = host.update(cx, |t, cx| t.message_link(url, w, cx));
            }
        }
    });
    // Each checklist boundary starts a new Markdown document. Preserve its selection,
    // diagram mode and zoom across redraws without sharing them with adjacent blocks.
    let id = doc.and_then(|d| d.id.as_deref()).unwrap_or("comment");
    let palette = color.markdown_palette(p);
    let state = window.use_keyed_state(format!("pano-markdown-{id}-{section}"), cx, |_, cx| {
        (
            content::Document::default(),
            content::View::new(palette, send.clone(), cx),
        )
    });
    let (document, v) = state.update(cx, |(document, v), _| {
        *document = document.update_pano(&md);
        v.pano = true;
        v.palette = palette;
        v.send = send;
        (document.clone(), v.clone())
    });
    let mut v = v;
    inline_image::install(&mut v, cx, pictures);
    document.view_with_code(&v, |lang, code| {
        if lang != "a2ui" {
            return None;
        }
        Some(note_surface(code)?.compile().view(&v, window, cx))
    })
}

#[test]
fn pano_cards_are_read_only_and_unsupported_blocks_keep_their_source() {
    let source = r#"[{"version":"1.0","createSurface":{"surfaceId":"m","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"}},{"version":"1.0","updateComponents":{"surfaceId":"m","components":[{"id":"root","component":"Text","text":"Ready"}]}}]"#;
    let card = note_surface(source).unwrap();
    assert_eq!(card.status, content::card::Status::ReadOnly);
    assert_eq!(card.components[0]["text"], "Ready");
    for bad in ["Button", "TextField", "Image", "Unknown"] {
        assert!(note_surface(&source.replace("Text", bad)).is_none());
    }
    assert!(note_surface(&source.replace("1.0", "0.9")).is_none());
    assert!(note_surface(&source.replace("root", "missing")).is_none());
    assert!(note_surface("[]").is_none());
    assert!(note_surface("invalid").is_none());
}

// The reader's side column, title and paper use independent container widths.
fn paper_metrics(width: f32) -> (f32, f32, f32) {
    let inset = if width >= 640. { 40. } else { 24. };
    let size = if width >= 768. { 30. } else { 24. };
    (inset, size, size * 1.25)
}

#[test]
fn reader_typography_does_not_depend_on_a_side_column() {
    assert_eq!(paper_metrics(639.), (24., 24., 30.));
    assert_eq!(paper_metrics(640.), (40., 24., 30.));
    assert_eq!(paper_metrics(767.), (40., 24., 30.));
    assert_eq!(paper_metrics(768.), (40., 30., 37.5));
    assert_eq!(paper_metrics(1006.), (40., 30., 37.5));
}

impl Desktop {
    pub(super) fn note_reader(
        &mut self,
        d: Doc,
        team: bool,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        let color = paper(d.color.as_deref().unwrap_or_default());
        let id = d.id.clone().unwrap_or_default();
        let available = width(self, w);
        let enlarged = available >= 1024.
            && if team {
                self.article().enlarged
            } else {
                self.pages.notes.enlarged
            };
        let wide = available >= 1024. && !enlarged;
        let (inset, size, line) = paper_metrics(available);
        let clock = AccountClock::current(cx);
        let updated = d
            .updated_at
            .as_deref()
            .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
            .map(|v| {
                v.with_timezone(&chrono::Local)
                    .format(clock.stamp_format())
                    .to_string()
            })
            .unwrap_or_else(|| {
                if self.demo {
                    "Oct 14, 11:00 AM".into()
                } else {
                    stamp(&d)
                }
            });
        let author = owner(&self.board, &d);
        let mut sheet = sheet(color, self.dark)
            .px(px(inset))
            .pt(px(40.))
            .pb(px(32.))
            .mt(px(12.))
            .gap(px(4.))
            .child(
                text(d.title.clone().unwrap_or_default(), size, line, color.ink)
                    .font_weight(FontWeight::BLACK),
            )
            .child(if team {
                row()
                    .gap(px(6.))
                    .child(ui::rows::avatar(
                        &author,
                        p,
                        24.,
                        d.additional
                            .get("ownerPicture")
                            .and_then(|v| v.as_str())
                            .and_then(|url| self.connection.picture(&self.profile, url)),
                    ))
                    .child(text(author, 11., 16., color.ink).font_weight(FontWeight::BOLD))
                    .child(text(format!("· updated {updated}"), 11., 16., color.ink))
            } else {
                let creator = d
                    .created_by_workspace_id
                    .as_deref()
                    .and_then(|id| self.board.space(id))
                    .map_or("You", |s| s.name.as_str());
                text(
                    format!("By {creator} · updated {updated} by {author}"),
                    11.,
                    16.,
                    color.ink,
                )
            })
            .when(d.checklist_total.unwrap_or_default() > 0, |dive| {
                dive.child(progress(&d, color).max_w(px(384.)).mt(px(12.)))
            })
            .child(
                div()
                    .border_t_1()
                    .border_color(rgba(0x00000019))
                    .my(px(16.)),
            );
        let source = d.markdown.as_deref().unwrap_or_default();
        let checks = items(source);
        let lines = source.lines().collect::<Vec<_>>();
        let mut start = 0;
        for item in checks {
            if item.line > start {
                sheet = sheet.child(
                    markdown(
                        &lines[start..item.line].join("\n"),
                        color,
                        p,
                        Some(&d),
                        start,
                        w,
                        cx,
                    )
                    .mb(px(4.)),
                )
            }
            start = item.line + 1;
            if team {
                sheet = sheet.child(
                    row()
                        .items_start()
                        .gap(px(8.))
                        .child(check_mark(item.done, color, 14.))
                        .child(fill().child(markdown(
                            &item.title,
                            color,
                            p,
                            Some(&d),
                            item.line,
                            w,
                            cx,
                        ))),
                );
                continue;
            }
            let doc = d.clone();
            let i = item.clone();
            let assign = item.clone();
            let other = d.clone();
            let mark = check_mark(item.done, color, 14.);
            let mut check = row()
                .group("item")
                .gap(px(8.))
                .items_start()
                .child(if item.follows {
                    held_mark(("check", item.line), mark).into_any_element()
                } else {
                    button(
                        ("check", item.line),
                        "Toggle item",
                        p,
                        cx,
                        move |t, _, cx| t.edit_item(doc.clone(), i.clone(), None, false, cx),
                    )
                    .child(mark)
                    .into_any_element()
                })
                .child(fill().child(markdown(&item.title, color, p, Some(&d), item.line, w, cx)));
            let mut assignment = None;
            if item.assigned
                && let Some((_, tail)) = lines[item.line].rsplit_once(" → [@")
                && let Some((name, link)) = tail.split_once("](")
            {
                let path = link.split([' ', ')']).next().unwrap_or_default().to_owned();
                if path.starts_with("/workspaces/") {
                    let status = assignment_status(lines[item.line]).unwrap_or_default();
                    let status = if status == "done" {
                        "Completed"
                    } else {
                        crate::model::label(status)
                    };
                    let task = path.rsplit('/').next().unwrap_or_default();
                    assignment = Some((path.clone(), format!("@{name} · {status} · {task}")));
                    check = check.child(
                        chip(
                            ("assignee", item.line),
                            format!("@{name}"),
                            p,
                            cx,
                            move |t, _, _| t.visit(path.clone()),
                        )
                        .bg(rgb(color.swatch)),
                    );
                }
            }
            sheet = sheet.child(
                check.child(
                    button(
                        ("assign", item.line),
                        if assignment.is_some() {
                            "Reassign to"
                        } else {
                            "Assign to workspace"
                        },
                        p,
                        cx,
                        move |t, w, cx| {
                            let spaces = t.board.spaces.clone();
                            let mut actions = Vec::new();
                            let title = if let Some((_, label)) = &assignment {
                                actions.push(label.clone());
                                actions.push(
                                    if assign.manual {
                                        "Tick when its task completes"
                                    } else {
                                        "Tick by hand"
                                    }
                                    .into(),
                                );
                                "Assigned"
                            } else {
                                "Assign to workspace"
                            };
                            let offset = actions.len();
                            actions.extend(spaces.iter().map(|s| {
                                if offset == 0 {
                                    s.name.clone()
                                } else {
                                    format!("Reassign to {}", s.name)
                                }
                            }));
                            if actions.is_empty() {
                                t.toast = Some("No workspaces yet.".into());
                                return;
                            }
                            let d = other.clone();
                            let i = assign.clone();
                            let current = assignment.clone();
                            t.choose(title, actions, None, p, w, cx, move |t, j, _, cx| {
                                if j >= offset {
                                    t.edit_item(
                                        d.clone(),
                                        i.clone(),
                                        Some(spaces[j - offset].clone()),
                                        false,
                                        cx,
                                    )
                                } else if j == 1 {
                                    t.edit_item(d.clone(), i.clone(), None, true, cx)
                                } else if let Some((path, _)) = &current {
                                    t.visit(path.clone())
                                }
                            })
                        },
                    )
                    .opacity(0.)
                    .group_hover("item", |style| style.opacity(1.))
                    .focus_visible(|s| s.opacity(1.))
                    .child(text("@", 14., 22., color.ink)),
                ),
            )
        }
        if start < lines.len() {
            sheet = sheet.child(
                markdown(&lines[start..].join("\n"), color, p, Some(&d), start, w, cx)
                    .when(start > 0, |d| d.mt(px(6.5)).mb(px(10.5))),
            )
        }
        let mut side = column()
            .gap(px(8.))
            .min_w_0()
            .when(wide, |s| s.w(px(320.)))
            .when(!wide, |s| s.w_full())
            .child(
                row().child(text("Id", 12., 16., p.muted).w(px(58.))).child(
                    ui::copy::button("copy-id", "Copy note ID", id.clone(), p)
                        .caption(id.clone())
                        .font_family(ui::fonts::system_mono())
                        .icon_size(0.)
                        .gap_0()
                        .text_size(px(12.))
                        .text_color(rgb(p.button)),
                ),
            )
            .child(
                row()
                    .child(text("Expires", 12., 16., p.muted).w(px(58.)))
                    .child(text(expiry(&d), 12., 16., p.button)),
            )
            .when(!team, |s| {
                s.child(
                    row()
                        .child(text("Paper", 12., 16., p.muted).w(px(58.)))
                        .child(text(color.label, 12., 16., p.button)),
                )
            });
        if !team {
            side = self.sharing(side, &id, p, cx);
        }
        let mut metadata = None;
        if enlarged && !team {
            metadata = Some(side.flex_1());
            side = column().gap(px(8.)).min_w_0();
        }
        for (label, files) in [("Linked files", &d.files), ("Attachments", &d.attachments)] {
            if !team && label == "Attachments" {
                side = side.child(
                    row()
                        .mt(px(16.))
                        .child(caps(label, p.muted).font_weight(FontWeight::BOLD))
                        .child(fill())
                        .child(
                            button("attach", "Attach files", p, cx, |t, _, cx| {
                                t.note_files(false, cx)
                            })
                            .child(caps("+ Attach", p.quiet).font_weight(FontWeight::BLACK)),
                        ),
                );
                if files.as_ref().is_none_or(Vec::is_empty) {
                    side = side.child(text("No attachments.", 11., 16., p.muted));
                }
            }
            if let Some(files) = files.as_ref().filter(|v| !v.is_empty()) {
                if team || label == "Linked files" {
                    side = side.child(
                        caps(label, p.muted)
                            .mt(px(16.))
                            .font_weight(FontWeight::BOLD),
                    );
                }
                for f in files {
                    let file = f.clone();
                    let copy = f.clone();
                    let doc = d.clone();
                    let note = d.clone();
                    let id = format!("{label}{}", f.id.as_deref().unwrap_or_default());
                    let name = f.filename.clone().unwrap_or_default();
                    side = side.child(
                        row()
                            .group("file")
                            .gap(px(6.))
                            .child(
                                button(id.clone(), name.clone(), p, cx, move |t, _, cx| {
                                    t.open_note_file(doc.clone(), file.clone(), false, cx)
                                })
                                .min_w_0()
                                .child(
                                    text(name, 12., 18., p.button)
                                        .font_family(ui::fonts::system_mono())
                                        .underline()
                                        .truncate(),
                                ),
                            )
                            .child(text(
                                format!("{} B", f.size.unwrap_or_default()),
                                10.,
                                15.,
                                p.quiet,
                            ))
                            .child(
                                button(
                                    format!("download-{id}"),
                                    "Download file",
                                    p,
                                    cx,
                                    move |t, _, cx| {
                                        t.open_note_file(note.clone(), copy.clone(), true, cx)
                                    },
                                )
                                .opacity(0.)
                                .group_hover("file", |s| s.opacity(1.))
                                .focus_visible(|s| s.opacity(1.))
                                .child(icon(
                                    ui::icons::EXPORT,
                                    14.,
                                    p.quiet,
                                )),
                            ),
                    )
                }
            }
        }
        if !team {
            let discussion = self.personal_side(d, p, w, cx);
            side = if let Some(info) = metadata {
                row()
                    .items_start()
                    .gap(px(24.))
                    .child(info)
                    .child(side.flex_1())
                    .child(discussion.min_w_0().flex_1())
            } else {
                side.child(discussion)
            }
        }
        if wide {
            row().items_start().gap(px(32.)).child(sheet).child(side)
        } else {
            column()
                .gap(px(32.))
                .child(sheet.flex_none().w_full())
                .child(side)
        }
    }
    fn sharing(&mut self, mut side: Div, id: &str, p: Palette, cx: &mut Cx) -> Div {
        let a = self.article();
        if let Some(error) = &a.share_error {
            side = side.child(chip(
                "retry-share",
                format!("{error}   Retry"),
                p,
                cx,
                |t, _, _| t.article().revision = None,
            ))
        }
        if !a.teams.is_empty() {
            side = side
                .child(
                    caps("Share with a team", p.muted)
                        .mt(px(16.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(text(
                    "Its members read it on the team's Pano, without editing it.",
                    11.,
                    16.,
                    p.muted,
                ))
        }
        for team in &a.teams {
            let team = team.clone();
            let remove = a.shares.iter().any(|s| s.team_id == team.id);
            let note = id.to_owned();
            let title = team.name.clone().unwrap_or_default();
            let unshare = format!(
                "Teammates in {title} will stop seeing {} immediately.",
                a.doc
                    .as_ref()
                    .and_then(|d| d.title.as_deref())
                    .unwrap_or("this note")
            );
            side = side.child(
                button(
                    format!("team-{}", team.id.as_deref().unwrap_or_default()),
                    format!(
                        "{} {title}",
                        if remove {
                            "Stop sharing with"
                        } else {
                            "Share with"
                        }
                    ),
                    p,
                    cx,
                    move |t, w, cx| {
                        let team = team.clone();
                        let note = note.clone();
                        if remove {
                            t.ask(
                                "Stop sharing",
                                unshare.clone(),
                                "Stop sharing",
                                p,
                                w,
                                cx,
                                move |t, cx| t.switch_share(note.clone(), team.clone(), true, cx),
                            )
                        } else {
                            t.switch_share(note, team, false, cx)
                        }
                    },
                )
                .role(gpui::Role::Switch)
                .aria_toggled(if remove {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .h(px(36.))
                .child(text(title, 12., 16., p.button).font_weight(FontWeight::BOLD))
                .child(fill())
                .child(
                    row()
                        .w(px(44.))
                        .h(px(24.))
                        .px(px(4.))
                        .rounded_full()
                        .bg(rgb(if remove {
                            p.accent
                        } else if p.stage == ui::theme::DARK.stage {
                            0x3f3f46
                        } else {
                            p.line
                        }))
                        .when(remove, |s| s.justify_end())
                        .child(
                            div()
                                .size(px(16.))
                                .rounded_full()
                                .bg(rgb(if p.stage == ui::theme::DARK.stage {
                                    if remove { 0x18181b } else { 0x9f9fa9 }
                                } else {
                                    0xffffff
                                }))
                                .shadow(ui::theme::shadow_sm()),
                        ),
                ),
            )
        }
        side
    }
    // Asked once; one that cannot be read keeps its id.
    fn read_title(&mut self, key: Key, cx: &mut Cx) {
        self.pages.titles.insert(key.clone(), None);
        let target = key.clone();
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                r::get_workspaces_id_tasks_task_id(&target.space, &target.id)
                    .send(&api)
                    .await
            },
            move |t, result, _| {
                let title = result.ok().and_then(|v| v.task).and_then(|v| v.title);
                t.pages.titles.insert(key, title);
            },
        )
    }
    fn personal_side(&mut self, d: Doc, p: Palette, w: &mut Window, cx: &mut Cx) -> Div {
        let id = d.id.clone().unwrap_or_default();
        let mut side = column().gap(px(10.));
        if let Some(tasks) = d.tasks.as_ref().filter(|v| !v.is_empty()) {
            side = side.child(
                caps("Related tasks", p.muted)
                    .mt(px(16.))
                    .font_weight(FontWeight::BOLD),
            );
            for task in tasks {
                let ws = task.workspace_id.clone().unwrap_or_default();
                let key = Key {
                    space: ws.clone(),
                    id: task.task_id.clone().unwrap_or_default(),
                };
                let path = key.path(&format!("/pano/{id}/chat"));
                let name = self.board.space(&ws).map_or(ws.clone(), |s| s.name.clone());
                if self.board.task(&key).is_none() && !self.pages.titles.contains_key(&key) {
                    self.read_title(key.clone(), cx);
                }
                let found = self.board.task(&key);
                let title = found.map_or_else(
                    || {
                        let read = self.pages.titles.get(&key).cloned().flatten();
                        read.unwrap_or_else(|| key.id.clone())
                    },
                    |task| task.title.clone(),
                );
                let status = related_status(task.status.as_deref().unwrap_or_default());
                let tooltip = title.clone();
                let tone = found.map_or_else(
                    || {
                        Task {
                            status: task.status.clone().unwrap_or_default(),
                            ..Default::default()
                        }
                        .tone()
                    },
                    Task::tone,
                );
                side = side.child(
                    row()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(format!("status-{}-{}", ws, key.id))
                                .role(Role::Image)
                                .aria_label(status)
                                .tooltip(ui::tooltip::title(status))
                                .child(ui::icons::mark(tone, p, 0, true)),
                        )
                        .child(
                            button(
                                format!("task-{}-{}", ws, key.id),
                                title.clone(),
                                p,
                                cx,
                                move |t, _, _| t.visit(path.clone()),
                            )
                            .min_w_0()
                            .tooltip(ui::tooltip::title(tooltip.clone()))
                            .child(
                                text(title, 12., 16., p.button)
                                    .font_weight(FontWeight::BOLD)
                                    .underline()
                                    .truncate(),
                            ),
                        )
                        .child(
                            button(
                                format!("ws-{}", key.id),
                                name.clone(),
                                p,
                                cx,
                                move |t, _, _| t.visit(format!("/workspaces/{ws}")),
                            )
                            .child(text(name, 11., 16., p.muted).truncate()),
                        ),
                );
            }
        }
        side = side.child(
            caps("Comments", p.muted)
                .mt(px(14.))
                .font_weight(FontWeight::BOLD),
        );
        let comments = d.comments.as_deref().unwrap_or_default();
        if comments.is_empty() {
            side = side.child(text("No comments yet.", 12., 16., p.quiet))
        }
        let clock = AccountClock::current(cx);
        for (index, c) in comments.into_iter().enumerate() {
            let name = c
                .workspace_id
                .as_deref()
                .and_then(|v| self.board.space(v))
                .map_or("You", |s| &s.name);
            let date = c
                .created_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|t| {
                    format!(
                        " · {}",
                        t.with_timezone(&chrono::Local).format(clock.stamp_format())
                    )
                })
                .unwrap_or_default();
            side = side.child(
                column()
                    .pl(px(12.))
                    .border_l_2()
                    .border_color(rgb(p.line))
                    .child(
                        row()
                            .child(
                                text(name.to_string(), 10., 15., p.button)
                                    .font_weight(FontWeight::BOLD),
                            )
                            .child(text(date, 10., 15., p.quiet)),
                    )
                    .child(
                        markdown(
                            c.body.as_deref().unwrap_or_default(),
                            Paper {
                                bg: p.stage,
                                body: p.button,
                                ..PAPERS[0]
                            },
                            p,
                            None,
                            index,
                            w,
                            cx,
                        )
                        .text_size(px(13.))
                        .line_height(px(21.)),
                    ),
            )
        }
        let input = self
            .pages
            .notes
            .field(&id, "Comment", "", Mode::TextArea(3), p, cx);
        let raw = input.read(cx).value().to_owned();
        let caret = input.read(cx).selection().start;
        let before = &raw[..caret];
        // Each option is what to show, what is typed in its place, and from where.
        let mut options = vec![];
        let mention = task_mention_at(before, &self.board.spaces)
            .map(|(space, start, q)| (space.id.clone(), space.name.clone(), start, q));
        if mention.is_none() {
            self.article().lookup.active = None;
        }
        if let Some((space, name, start, q)) = mention {
            let q = q.to_lowercase();
            if !self.demo
                && let Some(generation) = self.article().lookup.begin(&space, start)
            {
                let ws = space.clone();
                let key = base(&self.path).to_owned();
                run(
                    self.profile.clone(),
                    cx,
                    move |api| async move {
                        let result = r::get_workspaces_id_tasks(&ws)
                            .query("status", "ongoing,blocked,notstarted")
                            .query("limit", 50)
                            .send(&api)
                            .await?;
                        Ok(result
                            .tasks
                            .unwrap_or_default()
                            .into_iter()
                            .filter_map(crate::records::summary)
                            .collect())
                    },
                    move |t, result, _| {
                        let Some(article) = t.pages.articles.get_mut(&key) else {
                            return;
                        };
                        if !article.lookup.accepts(generation) {
                            return;
                        }
                        match result {
                            Ok(tasks) => article.lookup.tasks = Some(tasks),
                            Err(e) if base(&t.path) == key => {
                                t.toast = Some(format!(
                                    "Could not read the tasks of {name}: {}",
                                    failure(&e)
                                ))
                            }
                            Err(_) => {}
                        }
                    },
                );
            }
            let tasks = self
                .pages
                .articles
                .get(base(&self.path))
                .and_then(|a| a.lookup.tasks.as_ref())
                .unwrap_or(&self.board.tasks);
            let mut named: Vec<_> = tasks
                .iter()
                .filter(|task| {
                    task.key.space == space
                        && matches!(task.status.as_str(), "ongoing" | "blocked" | "notstarted")
                        && (task.key.id.to_lowercase().contains(&q)
                            || task.title.to_lowercase().contains(&q))
                })
                .collect();
            named.sort_by_key(|task| task.status != "ongoing");
            for task in named.into_iter().take(6) {
                options.push((
                    format!("#{} {}", task.key.id, task.title),
                    format!("#{} ", task.key.id),
                    start,
                ));
            }
        } else if let Some((start, q)) = mention_at(before, '@') {
            let names = self.board.spaces.iter().map(|s| s.name.as_str());
            for name in named_first(names, q, |name| *name).into_iter().take(6) {
                options.push((format!("@{name}"), format!("@{name} "), start));
            }
        }
        let selected = self.article().mention.selection(before, options.len());
        if let Some(index) = selected {
            for (i, (label, next, start)) in options.iter().enumerate() {
                let field = input.clone();
                let next = next.clone();
                let start = *start;
                side = side.child(
                    chip(("mention", i), label.clone(), p, cx, move |_, w, cx| {
                        insert_mention(&field, start, &next, w, cx)
                    })
                    .when(index == i, |s| s.bg(rgb(p.hover))),
                );
            }
        }
        let submit = d.clone();
        let disabled = raw.trim().is_empty() || self.article().busy;
        let field = input.clone();
        side.child(column().relative().id("note-comment").capture_key_down(cx.listener(move |t,e:&KeyDownEvent,w,cx|{
            let key=e.keystroke.key.as_str();
            let cmd=e.keystroke.modifiers.platform || e.keystroke.modifiers.control;
            if cmd && key=="enter" {
                t.post_comment(submit.clone(),cx)
            } else if e.keystroke.modifiers==gpui::Modifiers::default() && let Some(index)=selected {
                match key {
                    "up"|"down"|"escape" => t.article().mention.navigate(key,options.len()),
                    "enter"|"tab" => insert_mention(&field, options[index].2, &options[index].1, w, cx),
                    _=>return,
                }
            } else {return}
            cx.stop_propagation();
            cx.notify();
        })).child(input)
        .when(raw.is_empty(),|s|s.child(text(shortcut_hint!("Comment, @ a workspace to ping its agent, # after it for one of its tasks (", enter, " to send)"),13.,20.,p.muted).absolute().top(px(12.)).left(px(14.)).right(px(14.))))
        .child(button("comment", "Comment", p, cx, move |t, _, cx|t.post_comment(d.clone(),cx)).tooltip(ui::tooltip::title("Comment"))
            .absolute().bottom(px(10.)).right(px(12.)).rounded_full().size(px(24.)).justify_center().bg(rgb(p.accent)).when(disabled,|d|d.opacity(0.3)).child(icon(r#"<path stroke-width="2.5" d="M5 10l7-7m0 0l7 7m-7-7v18"/>"#,16.,p.stage))))
    }
}

#[derive(Default)]
struct MentionMenu {
    query: String,
    index: usize,
    dismissed: bool,
}
impl MentionMenu {
    fn selection(&mut self, raw: &str, count: usize) -> Option<usize> {
        if self.query != raw {
            self.query = raw.into();
            self.dismissed = false;
            self.index = 0;
        }
        self.index = self.index.min(count.saturating_sub(1));
        (count > 0 && !self.dismissed).then_some(self.index)
    }
    fn navigate(&mut self, key: &str, count: usize) {
        match key {
            "escape" => self.dismissed = true,
            "up" => self.index = (self.index + count - 1) % count,
            _ => self.index = (self.index + 1) % count,
        }
    }
}
#[test]
fn mention_navigation_follows_results() {
    let mut menu = MentionMenu::default();
    assert_eq!(menu.selection("@", 0), None);
    assert_eq!(menu.selection("@", 3), Some(0));
    menu.navigate("up", 3);
    assert_eq!(menu.selection("@", 3), Some(2));
    assert_eq!(menu.selection("@", 2), Some(1));
    menu.navigate("down", 2);
    assert_eq!(menu.selection("@", 2), Some(0));
    menu.navigate("escape", 2);
    assert_eq!(menu.selection("@", 2), None);
    assert_eq!(menu.selection("@s", 1), Some(0));
}
/// The `@` or `#` of a word being typed just before the caret, and what
/// follows it. None for one inside a word, such as `a#b`.
fn mention_at(before: &str, sigil: char) -> Option<(usize, &str)> {
    let start = before.rfind(sigil)?;
    let query = &before[start + sigil.len_utf8()..];
    let opens = before[..start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    (opens && query.chars().count() <= 40 && !query.contains(char::is_whitespace))
        .then_some((start, query))
}
/// A `#task` being typed right after a whole `@workspace`: the workspace,
/// where the `#` is and what follows it.
fn task_mention_at<'a, 'b>(
    before: &'a str,
    spaces: &'b [Space],
) -> Option<(&'b Space, usize, &'a str)> {
    let start = before.rfind('#')?;
    let query = &before[start + 1..];
    if query.len() > 40 || !query.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let head = before[..start].strip_suffix(' ')?;
    spaces
        .iter()
        .filter(|s| {
            !s.name.is_empty()
                && head
                    .strip_suffix(s.name.as_str())
                    .and_then(|head| head.strip_suffix('@'))
                    .is_some_and(|head| head.chars().next_back().is_none_or(char::is_whitespace))
        })
        // "Ops north" rather than "north".
        .max_by_key(|s| s.name.len())
        .map(|s| (s, start, query))
}
/// Those whose name holds the query, the ones that start with it first.
fn named_first<T>(
    items: impl Iterator<Item = T>,
    query: &str,
    name: impl Fn(&T) -> &str,
) -> Vec<T> {
    let query = query.to_lowercase();
    let mut found: Vec<T> = items
        .filter(|item| name(item).to_lowercase().contains(&query))
        .collect();
    found.sort_by_key(|item| !name(item).to_lowercase().starts_with(&query));
    found
}
/// Types `with` over what was typed from `start` up to the caret, keeping what follows.
fn insert_mention(field: &Entity<Editor>, start: usize, with: &str, w: &mut Window, cx: &mut Cx) {
    field.update(cx, |e, cx| {
        let caret = e.selection().start;
        e.type_over(start..caret, with, cx);
        w.focus(&e.focus_handle(cx), cx)
    })
}
#[test]
fn a_mention_is_the_word_before_the_caret() {
    assert_eq!(mention_at("@fie", '@'), Some((0, "fie")));
    assert_eq!(mention_at("see #", '#'), Some((4, "")));
    assert_eq!(mention_at("é\n@Obs", '@'), Some((3, "Obs")));
    for none in ["a#b", "##x", "#done now", "plain", ""] {
        assert_eq!(mention_at(none, '#'), None, "{none}");
    }
    assert_eq!(mention_at(&format!("#{}", "x".repeat(41)), '#'), None);
    let names = ["Deep north", "North", "South"];
    let found = named_first(names.into_iter(), "north", |name| name);
    assert_eq!(found, ["North", "Deep north"]);
}
#[test]
fn a_task_is_named_after_a_whole_workspace() {
    let spaces: Vec<Space> = ["north", "Ops north"]
        .iter()
        .map(|name| Space {
            id: (*name).into(),
            name: (*name).into(),
            ..Default::default()
        })
        .collect();
    let (space, start, query) = task_mention_at("hi @Ops north #t1", &spaces).unwrap();
    assert_eq!((space.id.as_str(), start, query), ("Ops north", 14, "t1"));
    assert_eq!(task_mention_at("@north #", &spaces).unwrap().2, "");
    for none in [
        "@south #t",
        "a@north #t",
        "@north#t",
        "@north #t-1",
        "@north #t ",
    ] {
        assert!(task_mention_at(none, &spaces).is_none(), "{none}");
    }
}
fn mention_targets(text: &str, spaces: &[Space]) -> Vec<(Space, Option<String>)> {
    let whole =
        |tail: &str| !tail.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-');
    let mut targets = vec![];
    for s in spaces {
        let mut found = false;
        let mut ids = HashSet::new();
        for (start, _) in text.match_indices(&format!("@{}", s.name)) {
            if start > 0 && !text[..start].ends_with(char::is_whitespace) {
                continue;
            }
            let named = &text[start + 1..];
            let tail = &named[s.name.len()..];
            // "Ops" inside "@Ops north" names the longer workspace only.
            let longer = spaces.iter().any(|o| {
                o.name.len() > s.name.len()
                    && named.strip_prefix(o.name.as_str()).is_some_and(whole)
            });
            if !whole(tail) || longer {
                continue;
            }
            found = true;
            if let Some(raw) = tail.strip_prefix(" #") {
                let id = raw
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap_or_default();
                if !id.is_empty() && !raw[id.len()..].starts_with(['-', '_']) && ids.insert(id) {
                    targets.push((s.clone(), Some(id.into())))
                }
            }
        }
        if found && ids.is_empty() {
            targets.push((s.clone(), None))
        }
    }
    targets
}
#[test]
fn mention_requires_an_explicit_task() {
    let board = Board::demo();
    let targets = mention_targets(
        "mail@Observatory @Observatory #t0 @Observatory #t0 @Observatory-north!",
        &board.spaces,
    );
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].1.as_deref(), Some("t0"));
    assert!(targets[1].1.is_none());
}

#[test]
fn a_longer_workspace_name_is_not_also_its_prefix() {
    let spaces: Vec<Space> = ["Ops", "Ops north"]
        .iter()
        .map(|name| Space {
            id: (*name).into(),
            name: (*name).into(),
            ..Default::default()
        })
        .collect();
    let named = |text| {
        mention_targets(text, &spaces)
            .into_iter()
            .map(|(s, _)| s.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(named("@Ops north please"), ["Ops north"]);
    assert_eq!(named("@Ops north #t1"), ["Ops north"]);
    assert_eq!(named("@Ops northern"), ["Ops"]);
    assert_eq!(named("@Ops, @Ops north"), ["Ops", "Ops north"]);
}

pub(super) fn expiry(doc: &Doc) -> String {
    let Some(end) = doc
        .expires_at
        .as_deref()
        .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
    else {
        return "Expires today".into();
    };
    match (end.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_days() {
        ..=0 => "Expires today".into(),
        1 => "Expires in 1 day".into(),
        n => format!("Expires in {n} days"),
    }
}
fn same_item(doc: &Doc, item: &Item) -> bool {
    items(doc.markdown.as_deref().unwrap_or_default()).contains(item)
}

#[test]
fn a_changed_item_starts_no_task() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api::new(&format!("http://{}", server.local_addr().unwrap())).unwrap();
    let asked = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut request = [0; 4096];
        let n = stream.read(&mut request).unwrap();
        let body = r#"{"doc":{"id":"d1","markdown":"- [ ] someone rewrote this"}}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        String::from_utf8_lossy(&request[..n]).into_owned()
    });
    let held = demo().remove(0);
    let item = items(held.markdown.as_deref().unwrap()).remove(0);
    let space = Board::demo().spaces.remove(0);
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(apply_item(
            &api,
            "d1",
            held,
            item,
            ItemEdit::Toggle,
            Some(space),
            false,
        ));
    assert!(matches!(result, Err(Error::Http(409, _))));
    assert!(asked.join().unwrap().starts_with("GET "));
}

#[test]
fn excerpt_click_does_not_overwrite_a_changed_item() {
    let mut d = demo().remove(0);
    let check = items(d.excerpt.as_ref().unwrap()).remove(0);
    assert!(same_item(&d, &check));
    d.markdown = d.markdown.map(|s| s.replace("gain", "focus"));
    assert!(!same_item(&d, &check));
}

pub(super) fn excerpt(
    doc: &Doc,
    team: bool,
    color: Paper,
    p: Palette,
    view: &content::View,
    cx: &mut Cx,
) -> Div {
    let source = doc.excerpt.as_deref().unwrap_or_default();
    let lines: Vec<_> = source.lines().collect();
    let mut start = 0;
    let mut out = column().gap(px(3.)).w_full();
    let render = |s: &str| {
        content::Document::parse(s)
            .view(view)
            .text_size(px(13.))
            .line_height(px(21.125))
    };
    for item in items(source) {
        if item.line > start {
            out = out.child(render(&lines[start..item.line].join("\n")));
        }
        start = item.line + 1;
        let mut line = row().gap(px(7.15)).items_start();
        let mark = check_mark(item.done, color, 13.);
        if team {
            line = line.child(mark);
        } else {
            let id = format!(
                "excerpt-{}-{}",
                doc.id.as_deref().unwrap_or_default(),
                item.line
            );
            let doc = doc.clone();
            let i = item.clone();
            line = line.child(if item.follows {
                held_mark(id, mark).into_any_element()
            } else {
                button(id, "Toggle item", p, cx, move |t, _, cx| {
                    cx.stop_propagation();
                    t.edit_item(doc.clone(), i.clone(), None, false, cx)
                })
                .child(mark)
                .into_any_element()
            });
        }
        out = out.child(line.child(fill().child(render(&item.title))));
    }
    if start < lines.len() {
        out = out.child(render(&lines[start..].join("\n")))
    }
    out
}

/// The box of an item that follows its task: shown, and not to be clicked.
fn held_mark(id: impl Into<ElementId>, mark: Div) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label("Toggle item")
        .aria_description("Follows its task")
        .a11y_synthetic_children(ui::rows::disabled)
        .cursor_default()
        .tooltip(ui::tooltip::title("Follows its task"))
        // On a card the click would open the note.
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(mark)
}
#[test]
fn an_unfinished_task_holds_its_box() {
    let link = |tail: &str| {
        let line = format!("- [ ] Sweep → [@North](/workspaces/w/tasks/t{tail})");
        items(&line).remove(0).follows
    };
    for follows in ["", " \"notstarted\"", " \"ongoing\"", " \"blocked\""] {
        assert!(link(follows), "{follows}");
    }
    for free in [
        " \"completed\"",
        " \"done\"",
        " \"ongoing manual\"",
        " \"completed unticked\"",
    ] {
        assert!(!link(free), "{free}");
    }
    assert!(!items("- [ ] Not assigned").remove(0).follows);
}
fn check_mark(done: bool, color: Paper, em: f32) -> Div {
    row()
        .flex_none()
        .size(px(1.05 * em))
        .mt(px(4.))
        .rounded_full()
        .border_1()
        .border_color(rgb(if done { color.accent } else { color.body }))
        .justify_center()
        .when(!done, |s| s.opacity(0.55))
        .when(done, |s| {
            s.bg(rgb(color.accent)).child(icon(
                r#"<path stroke-width="3.5" d="m5 12.5 4.5 4.5L19 7.5"/>"#,
                em * 0.735,
                0xffffff,
            ))
        })
}

fn related_status(s: &str) -> &'static str {
    match s {
        "notstarted" => "Not started",
        "ongoing" => "Ongoing",
        "blocked" => "Blocked",
        "completed" | "done" => "Completed",
        "rejected" => "Rejected",
        _ => "",
    }
}
#[test]
fn related_task_labels() {
    for (status, label) in [
        ("notstarted", "Not started"),
        ("ongoing", "Ongoing"),
        ("blocked", "Blocked"),
        ("done", "Completed"),
        ("completed", "Completed"),
        ("rejected", "Rejected"),
        ("", ""),
    ] {
        assert_eq!(related_status(status), label)
    }
}

#[tokio::test]
async fn personal_note_round_trip_and_refusals() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        let (status, body) = match (req.method.as_str(), req.target.as_str()) {
            ("GET", "/api/v1/pano") => ("200 OK", r#"{"docs":[{"id":"d"}]}"#),
            ("POST", "/api/v1/pano") | ("GET", "/api/v1/pano/d") => (
                "200 OK",
                r#"{"doc":{"id":"d","title":"Plan","markdown":"- [ ] Review","version":7}}"#,
            ),
            ("PUT", "/api/v1/pano/d") => {
                let data: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                if data["version"] == 7 && data["markdown"] == "- [x] Review" {
                    ("200 OK", r#"{"doc":{"id":"d","version":8}}"#)
                } else {
                    ("409 Conflict", "{}")
                }
            }
            ("POST", "/api/v1/pano/d/comments") => ("200 OK", r#"{"comment":{"body":"Ready"}}"#),
            ("GET", "/api/v1/pano/d/files/f") => ("200 OK", "contents"),
            ("GET", "/api/v1/pano/d/shares") => ("200 OK", r#"{"shares":[{"teamId":"t"}]}"#),
            ("PUT", "/api/v1/pano/d/shares/t") => ("200 OK", r#"{"teamId":"t"}"#),
            ("DELETE", "/api/v1/pano/d/shares/t?version=4") => ("200 OK", "{}"),
            ("DELETE", "/api/v1/pano/d") => ("204 No Content", ""),
            _ => ("403 Forbidden", r#"{"error":{"message":"Access denied"}}"#),
        };
        reply(status, &[], body)
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let draft = r::SavePanoDocRequest {
        title: Some("Plan".into()),
        markdown: Some("- [ ] Review".into()),
        ..Default::default()
    };
    assert_eq!(
        save(&api, "new", draft).await.unwrap().id.as_deref(),
        Some("d")
    );
    let list = r::get_pano().send(&api).await.unwrap().docs.unwrap();
    let id = list[0].id.as_deref().unwrap();
    let d = read(&api, id).await.unwrap();
    let item = items(d.markdown.as_deref().unwrap()).remove(0);
    apply_item(&api, id, d.clone(), item, ItemEdit::Toggle, None, true)
        .await
        .unwrap();
    assert!(classify(&save(&api, id, body(&d)).await.unwrap_err()).0);
    comment(&api, id, "Ready".into()).await.unwrap();
    assert_eq!(
        r::get_pano_id_files_file_id(id, "f")
            .send(&api)
            .await
            .unwrap(),
        b"contents"
    );
    share(&api, id, "t", 3, false).await.unwrap();
    let shares = r::get_pano_id_shares(id)
        .send(&api)
        .await
        .unwrap()
        .shares
        .unwrap();
    assert_eq!(shares[0].team_id.as_deref(), Some("t"));
    share(&api, id, "t", 4, true).await.unwrap();
    for err in [
        comment(&api, "private", "Draft".into()).await.unwrap_err(),
        r::delete_pano_id("private").send(&api).await.unwrap_err(),
    ] {
        assert_eq!(failure(&err), "Access denied");
    }
    r::delete_pano_id(id).send(&api).await.unwrap();
    let seen = server.requests();
    assert_eq!(seen.len(), 14);
    let payload = |i: usize| serde_json::from_slice::<serde_json::Value>(&seen[i].body).unwrap();
    assert_eq!(payload(0)["title"], "Plan");
    assert_eq!(payload(6)["body"], "Ready");
    assert_eq!(payload(8)["version"], 3);
}

#[tokio::test]
async fn failed_conflict_reload_preserves_draft_until_success() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| match req.target.as_str() {
        "/api/v1/pano/d" => reply("200 OK", &[], r#"{"doc":{"id":"d","version":9}}"#),
        _ => reply(
            "500 Internal Server Error",
            &[],
            r#"{"error":{"message":"Try again"}}"#,
        ),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let mut a = Article {
        editing: true,
        conflict: true,
        busy: true,
        draft_version: Some(7),
        files: vec![r::PanoUpload::default()],
        ..Default::default()
    };
    assert!(a.finish_reload(read(&api, "unavailable").await).is_none());
    assert_eq!(a.error.as_deref(), Some("Try again"));
    assert!(a.editing && a.conflict && !a.busy);
    assert_eq!(a.draft_version, Some(7));
    assert_eq!(a.files.len(), 1);
    assert_eq!(
        a.finish_reload(read(&api, "d").await).unwrap().version,
        Some(9)
    );
    assert_eq!(a.doc.unwrap().version, Some(9));
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn note_upload_checks_limits_before_sending_and_preserves_the_file_on_refusal() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/api/v1/auth/user") => {
            reply("200 OK", &[], r#"{"attachmentLimits":{"fileBytes":3}}"#)
        }
        ("POST", "/api/v1/pano/d/attachments") => reply("200 OK", &[], r#"{"attachments":[]}"#),
        _ => reply(
            "403 Forbidden",
            &[],
            r#"{"error":{"message":"Not shared"}}"#,
        ),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let mut files = [r::PanoUpload {
        filename: Some("a.txt".into()),
        mime_type: Some("text/plain".into()),
        data: Some("YWJjZA==".into()),
        ..Default::default()
    }];
    assert!(matches!(
        attach(&api, "d", &files).await,
        Err(Error::TooLarge)
    ));
    assert_eq!(server.requests().len(), 1);
    files[0].data = Some("YWJj".into());
    assert_eq!(
        failure(&attach(&api, "private", &files).await.unwrap_err()),
        "Not shared"
    );
    attach(&api, "d", &files).await.unwrap();
    let seen = server.requests();
    assert_eq!(seen.len(), 5);
    assert_eq!(seen[2].body, seen[4].body);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&seen[4].body).unwrap()["files"][0]["data"],
        "YWJj"
    );
}

#[gpui::test]
fn pano_diagram_controls_survive_redraws(cx: &mut gpui::TestAppContext) {
    fn tree(cx: &mut gpui::VisualTestContext) -> serde_json::Value {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap()
        })
    }
    fn activate(cx: &mut gpui::VisualTestContext, name: &str) {
        for _ in 0..tree(cx)["frame"]["tab_stop_count"].as_u64().unwrap() {
            cx.simulate_keystrokes("tab");
            let frame = tree(cx);
            if let Some(key) = frame["gpui_focus"].as_str()
                && frame["nodes"][key]["aria"]["label"] == name
            {
                let keystroke = gpui::Keystroke::parse("enter").unwrap();
                cx.simulate_event(gpui::KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                });
                cx.simulate_event(gpui::KeyUpEvent { keystroke });
                return;
            }
        }
        panic!("missing diagram action {name}");
    }
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/pano/example".into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |t, cx| {
            t.article().doc.as_mut().unwrap().markdown = Some("```math\nx^2\n```".into());
            cx.notify()
        });
    });
    assert!(tree(cx).to_string().contains("Zoom in"));
    activate(cx, "Code");
    assert!(!tree(cx).to_string().contains("Zoom in"));
    cx.simulate_keystrokes("left");
    assert!(tree(cx).to_string().contains("Zoom in"));
    activate(cx, "Expand");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(app.read(cx).panel));
}
