// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V020. Drafts keep their original version until save or an explicit reload.
use super::{pano::*, *};
#[path = "pano_editor.rs"]
mod editor;
#[path = "pano_reader.rs"]
mod reader;
use reader::{MentionMenu, mention_targets};
#[cfg(test)]
#[path = "pano_doc_tests.rs"]
mod document_tests;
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
        let id = key.rsplit('/').next().unwrap_or_default().to_owned();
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
                        // "Retry" went with the error it was offered for.
                        a.pending.clear();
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
        let id = key.rsplit('/').next().unwrap_or_default().to_owned();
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
        let id = key.rsplit('/').next().unwrap_or_default().to_owned();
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
                        Err(e) => t.note_failed(&key, &e, classify(&e).1),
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
            let markdown = rewrite(d.markdown.as_deref().unwrap_or_default(), &item, op);
            d.checklist_done = Some(items(&markdown).iter().filter(|i| i.done).count() as i64);
            d.excerpt = Some(markdown.clone());
            d.markdown = Some(markdown);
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
                        Err(e) => {
                            a.pending.clear();
                            t.note_failed(&key, &e, failure(&e))
                        }
                    }
                }
            },
        )
    }
    /// Say that a change to a note was refused, wherever the person is now.
    fn note_failed(&mut self, key: &str, error: &Error, why: String) {
        if base(&self.path) != key {
            self.toast = Some(Self::save_failure(error, &why));
        } else if let Some(a) = self.pages.articles.get_mut(key) {
            a.error = Some(why)
        }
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
        let split = self.path.contains("/chat/");
        let a = self.article();
        let mut bar = row()
            .min_h(px(36.))
            .w_full()
            .flex_wrap()
            .gap(px(8.))
            .child(
                button("back-pano", "Pano", p, cx, |t, _, _| {
                    t.visit("/pano".into())
                })
                .debug_selector(|| "page-heading".into())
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
            .p(px(if width_for_page >= 768. { 16. } else { 24. }))
            .pt(crate::screens::page_top(36.))
            .when(split, |d| d.pl(px(16.)).pr(px(22.)));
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
            page = page
                .flex_1()
                .pb_0()
                .gap_0()
                .child(ui::loading::pending(&self.path, p))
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

#[gpui::test]
fn a_refused_change_to_a_note_is_told_where_the_person_is(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/pano/d0".into(), true, false));
    app.update(cx, |d, _| {
        d.article();
        let error = Error::Http(403, json!({}));
        d.note_failed("/pano/d0", &error, "no access".into());
        assert_eq!(d.article().error.as_deref(), Some("no access"));
        assert!(d.toast.is_none());
        d.article().error = None;
        d.path = "/tasks/active".into();
        d.note_failed("/pano/d0", &error, "no access".into());
        assert_eq!(d.toast.as_deref(), Some("Not saved: no access"));
        d.note_failed("/pano/d0", &Error::Timeout, "slow".into());
        assert!(d.toast.as_deref().unwrap().starts_with("Connection lost"));
    });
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
