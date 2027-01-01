// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V021. Personal notes, paper filters and supervisor chat.
use super::*;
#[path = "pano_paper.rs"]
pub(super) mod paper_card;
pub(super) const PANO_DELETE: &str = r#"<path stroke-width="1.75" d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0"/>"#;
pub(super) const PANO_TASK: &str = r#"<path stroke-width="1.75" d="M9 5H7a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2M9 5a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2M9 5a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2m-6 9 2 2 4-4"/>"#;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::rc::Rc;
use ui::editor::{Editor, EditorEvent, Mode};
/// A keyboard click opens the same menu as a pointer click.
#[derive(Clone, Default)]
pub(super) struct MenuAnchor(Rc<std::cell::Cell<ui::picker::Rect>>);
impl MenuAnchor {
    pub(super) fn measure(self) -> impl IntoElement {
        gpui::canvas(move |bounds, _, _| self.0.set(bounds), |_, (), _, _| {})
            .absolute()
            .inset_0()
    }
    pub(super) fn bounds(&self) -> ui::picker::Rect {
        self.0.get()
    }
}

pub(super) type Doc = r::PanoDoc;
pub(super) type Cx<'a> = Context<'a, Desktop>;
#[derive(Clone, Copy)]
pub(super) struct Paper {
    pub name: &'static str,
    pub label: &'static str,
    pub bg: u32,
    pub swatch: u32,
    pub ink: u32,
    pub dot: u32,
    pub body: u32,
    pub accent: u32,
    pub track: u32,
}
macro_rules! paper {
    ($name:literal,$label:literal,$bg:literal,$swatch:literal,$ink:literal,$dot:literal,$body:literal,$accent:literal,$track:literal) => {
        Paper {
            name: $name,
            label: $label,
            bg: $bg,
            swatch: $swatch,
            ink: $ink,
            dot: $dot,
            body: $body,
            accent: $accent,
            track: $track,
        }
    };
}
pub(super) const PAPERS: [Paper; 7] = [
    paper!(
        "yellow",
        "Canary yellow",
        0xfffbeb,
        0xfef08a,
        0x713f12,
        0xfacc15,
        0x542d0c,
        0xb15f00,
        0xfef9c3
    ),
    paper!(
        "pink", "Pink", 0xfdf2f8, 0xfbcfe8, 0x9d174d, 0xf472b6, 0x831843, 0xdb2777, 0xfce7f3
    ),
    paper!(
        "green",
        "Mint green",
        0xf0fdf4,
        0xbbf7d0,
        0x166534,
        0x86efac,
        0x14532d,
        0x16a34a,
        0xdcfce7
    ),
    paper!(
        "blue", "Sky blue", 0xeff6ff, 0xbfdbfe, 0x1e40af, 0x93c5fd, 0x1e3a8a, 0x2563eb, 0xdbeafe
    ),
    paper!(
        "orange", "Coral", 0xfff1f2, 0xfecdd3, 0x881337, 0xfda4af, 0x4c0519, 0xe11d48, 0xffe4e6
    ),
    paper!(
        "purple", "Lavender", 0xfaf5ff, 0xe9d5ff, 0x6b21a8, 0xd8b4fe, 0x581c87, 0x9333ea, 0xf3e8ff
    ),
    paper!(
        "amber",
        "Golden amber",
        0xfef3c7,
        0xfde68a,
        0x92400e,
        0xfbbf24,
        0x451a03,
        0xb45309,
        0xfde68a
    ),
];
pub(super) fn paper(color: &str) -> Paper {
    PAPERS
        .into_iter()
        .find(|p| p.name == color)
        .unwrap_or(PAPERS[0])
}
pub(super) fn demo() -> Vec<Doc> {
    [("Field notes","Compare **north** and south\nacross two nights.\n\n- [x] Check the gain\n- [ ] Review drift.csv"),("Review the catalogue","## Observations\n\nVerify timestamps before publishing the corrected measurements."),("Nightly observations","The eastern field is ready for review.\n\n[Open the readings](readings.md)")].into_iter().enumerate().map(|(i,(title,md))|Doc{
 id:Some(format!("d{i}")),title:Some(title.into()),markdown:Some(md.into()),excerpt:Some(md.into()),color:Some(PAPERS[i].name.into()),version:Some(1),ttl_days:Some(90),
 checklist_done:Some(if i==0{1}else{0}),checklist_total:Some(if i==0{2}else{0}),
 updated_by_workspace_id:Some(format!("w{i}")),tasks:Some(vec![r::PanoDocTask{task_id:Some("t0".into()),workspace_id:Some("w0".into()),status:Some("ongoing".into()),..Default::default()}]),
 comments:Some(vec![r::PanoComment{workspace_id:Some("w1".into()),body:Some("I checked the first exposure.".into()),..Default::default()}]),
 files:Some(vec![r::PanoFile{id:Some("f0".into()),filename:Some("readings.md".into()),size:Some(36),..Default::default()}]),..Default::default()
 }).collect()
}
fn needs_supervisor(board: &Board, attempt: Option<u64>, visit: u64) -> bool {
    attempt != Some(visit)
        && !board
            .spaces
            .iter()
            .any(|s| s.name == "supervisor" && s.parent.is_empty())
}
#[std::prelude::v1::test]
fn supervisor_is_ensured_once_per_visit_even_if_a_fork_has_that_name() {
    let mut board = Board::demo();
    board.spaces[1].name = "supervisor".into();
    assert!(needs_supervisor(&board, None, 5));
    assert!(!needs_supervisor(&board, Some(5), 5));
    assert!(needs_supervisor(&board, Some(5), 6));
    board.spaces[1].parent.clear();
    board.spaces[1].connected = false;
    assert!(!needs_supervisor(&board, None, 6));
}
#[derive(Default)]
pub(super) struct Notes {
    pub(super) enlarged: bool,
    supervisor_attempt: Option<u64>,
    deleting: HashSet<String>,
    pub docs: Vec<Doc>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub revision: u64,
    pub fields: HashMap<(String, String), Entity<Editor>>,
    color: String,
    tag: Option<String>,
    busy: bool,
    pub(super) making_task: bool,
    menu: Option<(String, &'static str)>,
    uploads: Vec<r::PanoUpload>,
}
impl Pages {
    pub(crate) fn editing(&self, w: &Window, cx: &Cx) -> bool {
        self.notes
            .fields
            .values()
            .any(|e| e.focus_handle(cx).is_focused(w))
    }
}
impl Notes {
    pub fn write(&mut self, doc: Doc) {
        self.docs.retain(|d| d.id != doc.id);
        self.docs.insert(0, doc)
    }
    pub fn field(
        &mut self,
        key: &str,
        label: &str,
        initial: &str,
        mode: Mode,
        p: Palette,
        cx: &mut Cx,
    ) -> Entity<Editor> {
        let e = self
            .fields
            .entry((key.into(), label.into()))
            .or_insert_with(|| {
                let e = cx.new(|cx| {
                    let mut e = Editor::new(mode, label, p, cx);
                    if key == "board" {
                        e.inline = Some(ui::editor::Inline {
                            size: 12.,
                            weight: FontWeight::NORMAL,
                            line: 16.,
                            height: 32.,
                        });
                    }
                    e.set_value(initial, cx);
                    e
                });
                let chat = label == "Message supervisor";
                cx.subscribe(&e, move |t, _, evt, cx| {
                    if chat {
                        match evt {
                            EditorEvent::Submit(_) => t.send_note_chat(cx),
                            EditorEvent::Suggest(id) => t.pages.notes.tag = Some(id.clone()),
                            EditorEvent::Attach(entries) if !t.pages.notes.busy => {
                                t.pages.notes.busy = true;
                                let files = Upload::from_clipboard(entries);
                                prepare_uploads(
                                    t,
                                    cx,
                                    std::future::ready(Ok(files)),
                                    finish_attachments,
                                )
                            }
                            _ => {}
                        }
                    }
                    cx.notify()
                })
                .detach();
                e
            });
        if e.read(cx).palette.stage != p.stage {
            e.update(cx, |e, _| e.palette = p)
        }
        e.clone()
    }
    pub fn value(&self, key: &str, label: &str, cx: &Cx) -> String {
        self.fields
            .get(&(key.into(), label.into()))
            .map(|e| e.read(cx).value().into())
            .unwrap_or_default()
    }
    pub fn set(&self, key: &str, label: &str, value: &str, cx: &mut Cx) {
        if let Some(e) = self.fields.get(&(key.into(), label.into())) {
            e.update(cx, |e, cx| e.set_value(value, cx))
        }
    }
}
pub(super) fn columns(w: f32) -> usize {
    [528., 912., 1168., 1424.]
        .into_iter()
        .filter(|x| w >= *x)
        .count()
        + 1
}
pub(super) fn width(t: &Desktop, w: &Window) -> f32 {
    let full = ui::scale::units(w.viewport_size().width);
    if full < 1024. {
        return full - 16.;
    }
    full - if t.collapsed { 82. } else { 274. }
        - if t.path.contains("/chat/") {
            t.chat_width(full)
        } else {
            0.
        }
}
pub(super) fn chip(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    p: Palette,
    cx: &Cx,
    act: impl Fn(&mut Desktop, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    button(id, label.clone(), p, cx, act)
        .gap(px(6.))
        .px(px(10.))
        .h(px(30.))
        .justify_center()
        .border_1()
        .border_color(rgb(p.line))
        .child(text(label, 11., 16., p.button).font_weight(FontWeight::SEMIBOLD))
}
fn matching_notes<'a>(query: &str, color: &'a str) -> impl Fn(&Doc) -> bool + 'a {
    let query = query.trim().to_lowercase();
    move |doc| {
        (color.is_empty() || doc.color.as_deref() == Some(color))
            && (query.is_empty()
                || doc
                    .title
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&query))
    }
}
pub(super) fn swatch(color: u32, size: f32) -> Div {
    div().size(px(size)).rounded_full().bg(rgb(color))
}
pub(super) fn paper_body(doc: &Doc, team: bool, p: Palette, cx: &mut Cx) -> Div {
    let paper = paper(doc.color.as_deref().unwrap_or_default());
    let view = content::View::new(paper.markdown_palette(p), Rc::new(|_, _, _| {}), cx);
    let mut d = column()
        .flex_1()
        .min_h_0()
        .w_full()
        .px(px(20.))
        .pt(px(24.))
        .pb(px(8.))
        .gap(px(8.))
        .child(
            text(doc.title.clone().unwrap_or_default(), 18., 24.75, paper.ink)
                .font_weight(FontWeight::BLACK)
                .line_clamp(2),
        )
        .child(
            fill()
                .min_h_0()
                .overflow_hidden()
                .child(pano_doc::excerpt(doc, team, paper, p, &view, cx)),
        );
    if doc.checklist_total.unwrap_or_default() > 0 {
        d = d.child(progress(doc, paper).mt(px(4.)))
    }
    d
}
impl Paper {
    // Paper stays light in both themes. Comments use the surrounding surface.
    pub(super) fn markdown_palette(self, shell: Palette) -> Palette {
        let base = if self.bg == shell.stage {
            shell
        } else {
            theme::palette(false)
        };
        Palette {
            stage: self.bg,
            ink: self.body,
            quiet: if shell.stage == theme::DARK.stage {
                0xa1a1aa
            } else {
                0x71717a
            },
            // Page theme still controls the table rules on light paper.
            line: if shell.stage == ui::theme::DARK.stage {
                self.bg
            } else {
                ui::motion::tint(self.bg, 0x18181b, 0.08)
            },
            hover: if shell.stage == ui::theme::DARK.stage {
                self.bg
            } else {
                ui::motion::tint(self.bg, 0x18181b, 0.03)
            },
            ..base
        }
    }
    pub fn muted(self) -> u32 {
        match self.name {
            "yellow" => 0x854d0e,
            "pink" => 0xbe185d,
            "green" => 0x15803d,
            "orange" => 0x9f1239,
            "purple" => 0x7e22ce,
            _ => self.ink,
        }
    }
    fn tag_ink(self) -> u32 {
        match self.name {
            "yellow" => self.ink,
            "orange" => 0xbe123c,
            _ => self.muted(),
        }
    }
}
pub(super) fn progress(doc: &Doc, paper: Paper) -> Div {
    let total = doc.checklist_total.unwrap_or_default().max(1);
    let done = doc.checklist_done.unwrap_or_default();
    let percent = (100. * done as f32 / total as f32).round().clamp(0., 100.);
    column()
        .items_start()
        .flex_none()
        .gap(px(8.))
        .child(
            div()
                .w_full()
                .rounded_full()
                .h(px(6.))
                .bg(rgb(paper.track))
                .child(ui::motion::Progress(
                    format!("pano-progress-{}", doc.id.as_deref().unwrap_or_default()).into(),
                    percent / 100.,
                    paper.accent,
                )),
        )
        .child(
            row()
                .gap(px(6.))
                .px(px(8.))
                .py(px(2.))
                .rounded_full()
                .bg(rgb(if paper.name == "yellow" {
                    paper.swatch
                } else {
                    paper.track
                }))
                .child(swatch(paper.accent, 6.))
                .child(ui::rows::tracked(
                    &format!("{done} OF {total} DONE"),
                    10.,
                    1.,
                    paper.tag_ink(),
                    FontWeight::BLACK,
                )),
        )
}
pub(super) fn owner(board: &Board, d: &Doc) -> String {
    if let Some(name) = d.additional.get("ownerName").and_then(|v| v.as_str()) {
        return name.to_owned();
    }
    d.additional
        .get("owner")
        .and_then(|v| v["name"].as_str())
        .map(str::to_string)
        .or_else(|| {
            board
                .space(d.updated_by_workspace_id.as_deref()?)
                .map(|s| s.name.clone())
        })
        .unwrap_or_else(|| "You".into())
}
pub(super) fn stamp(d: &Doc) -> String {
    let secs = d
        .updated_at
        .as_deref()
        .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
        .map(|v| chrono::Utc::now().timestamp() - v.timestamp())
        .unwrap_or(3600);
    match secs {
        ..=59 => "just now".into(),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86399 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86400),
    }
}
pub(super) fn sheet(paper: Paper, dark: bool) -> Div {
    let layer = |y, blur, spread, opacity| {
        gpui::BoxShadow::new(px(0.), px(y), rgb(0).alpha(opacity).into())
            .blur_radius(px(blur))
            .spread_radius(px(spread))
    };
    let shadows = if dark {
        vec![layer(2., 2., 0., 0.3), layer(20., 20., -16., 0.45)]
    } else {
        vec![layer(1., 1., 0., 0.06), layer(16., 16., -16., 0.3)]
    };
    column()
        .relative()
        .flex_1()
        .min_w_0()
        .rounded(px(6.))
        .bg(rgb(paper.bg))
        .border_1()
        .border_color(rgba(0x0000000f))
        .shadow(shadows)
        .child(
            div()
                .absolute()
                .top(px(-12.))
                .left(gpui::relative(0.5))
                .ml(px(-48.))
                .w(px(96.))
                .h(px(24.))
                .opacity(0.8)
                .child(paper_card::paper_shape(paper_card::tape(paper), -2., 2.)),
        )
}
pub(super) fn missing() -> Error {
    Error::Invalid("Missing Pano response")
}
pub(super) async fn read(api: &Api, id: &str) -> Result<Doc> {
    r::get_pano_id(id).send(api).await?.doc.ok_or_else(missing)
}
pub(super) fn body(d: &Doc) -> r::SavePanoDocRequest {
    r::SavePanoDocRequest {
        version: d.version,
        title: d.title.clone(),
        markdown: d.markdown.clone(),
        ttl_days: Some(0),
        color: Some(String::new()),
        files: Some(vec![]),
        ..Default::default()
    }
}
pub(super) async fn save(api: &Api, id: &str, body: r::SavePanoDocRequest) -> Result<Doc> {
    let request = if id == "new" {
        r::post_pano(&body)
    } else {
        r::put_pano_id(id, &body)
    };
    limited(api, request, body.files.as_deref().unwrap_or_default())
        .await?
        .send(api)
        .await?
        .doc
        .ok_or_else(missing)
}
pub(super) async fn limited<T>(
    api: &Api,
    req: client::api::Request<T>,
    files: &[r::PanoUpload],
) -> Result<client::api::Request<T>> {
    if files.is_empty() {
        return Ok(req);
    }
    let sizes = files
        .iter()
        .map(|f| {
            let data = f.data.as_deref().unwrap_or_default();
            (data.len() / 4 * 3
                - (data.len() - data.trim_end_matches('=').len()).min(data.len() / 4 * 3))
                as u64
        })
        .collect::<Vec<_>>();
    r::get_auth_user().send(api).await?.attachments(req, &sizes)
}
pub(super) async fn task(
    api: &Api,
    workspace: &str,
    title: &str,
    body: &str,
    opts: serde_json::Value,
    files: &[r::PanoUpload],
    doc: Option<String>,
) -> Result<Key> {
    let mut task = json!({"title":title,"body":body,"createdBy":"human","assignee":"agent","status":"notstarted","attachments":files});
    if let Some(opts) = opts.as_object() {
        task.as_object_mut().unwrap().extend(opts.clone())
    }
    let mut payload = json!({"task":task});
    if let Some(id) = doc {
        payload["panoDocId"] = json!(id)
    }
    send_payload(api, workspace, payload, files)
        .await
        .map(|(key, _)| key)
}
async fn send_payload(
    api: &Api,
    workspace: &str,
    payload: serde_json::Value,
    files: &[r::PanoUpload],
) -> Result<(Key, bool)> {
    let req = r::post_workspaces_id_tasks(workspace, &Default::default()).json(&payload);
    let t = limited(api, req, files)
        .await?
        .send(api)
        .await?
        .task
        .ok_or_else(missing)?;
    Ok((
        Key {
            space: workspace.into(),
            id: t.id.ok_or_else(missing)?,
        },
        t.status.as_deref() == Some("cron"),
    ))
}
fn upload_files(paths: Vec<Upload>, max: u64, total: u64) -> Result<Vec<r::PanoUpload>> {
    use std::io::Read;
    let mut left = total;
    let mut out = vec![];
    for entry in paths {
        let filename = entry.name();
        let path = match entry {
            Upload::File(path) => path,
            Upload::Stored { mime, data, .. } => {
                left = left.checked_sub(data.len() as u64).ok_or(Error::TooLarge)?;
                out.push(r::PanoUpload {
                    filename: Some(filename),
                    data: Some(data.to_string()),
                    mime_type: Some(mime),
                    ..Default::default()
                });
                continue;
            }
            Upload::Pasted(image) => {
                if image.bytes.len() as u64 > max.min(left) {
                    return Err(Error::TooLarge);
                }
                let data = STANDARD.encode(&image.bytes);
                left = left.checked_sub(data.len() as u64).ok_or(Error::TooLarge)?;
                out.push(r::PanoUpload {
                    filename: Some(filename),
                    data: Some(data),
                    mime_type: Some(image.format.mime_type().into()),
                    ..Default::default()
                });
                continue;
            }
        };
        let mut bytes = vec![];
        let f = std::fs::File::open(&path)?;
        if !f.metadata()?.is_file() {
            return Err(Error::Invalid("Choose a regular file"));
        }
        let cap = max.min(left);
        f.take(cap.saturating_add(1)).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > cap {
            return Err(Error::TooLarge);
        }
        let data = STANDARD.encode(bytes);
        left = left.checked_sub(data.len() as u64).ok_or(Error::TooLarge)?;
        let mime = match path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .as_str()
        {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "pdf" => "application/pdf",
            "md" => "text/markdown",
            "txt" => "text/plain",
            "csv" => "text/csv",
            _ => "application/octet-stream",
        };
        out.push(r::PanoUpload {
            filename: Some(filename),
            data: Some(data),
            mime_type: Some(mime.into()),
            ..Default::default()
        })
    }
    Ok(out)
}
pub(super) fn pick(
    t: &mut Desktop,
    cx: &mut Cx,
    done: impl FnOnce(&mut Desktop, Result<Vec<r::PanoUpload>>, &mut Cx) + 'static,
) {
    let sel = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    prepare_uploads(
        t,
        cx,
        async move {
            let paths = sel
                .await
                .map_err(|_| Error::Invalid("File dialog closed unexpectedly."))?
                .map_err(|_| Error::Invalid("Could not open the file dialog. Try again."))?;
            Ok(paths
                .unwrap_or_default()
                .into_iter()
                .map(Upload::File)
                .collect())
        },
        done,
    )
}
fn finish_attachments(t: &mut Desktop, res: Result<Vec<r::PanoUpload>>, _: &mut Cx) {
    t.pages.notes.busy = false;
    match res {
        Ok(files) => t.pages.notes.uploads.extend(files),
        Err(e) => t.toast = Some(failure(&e)),
    }
}
fn prepare_uploads(
    t: &mut Desktop,
    cx: &mut Cx,
    source: impl std::future::Future<Output = Result<Vec<Upload>>> + 'static,
    done: impl FnOnce(&mut Desktop, Result<Vec<r::PanoUpload>>, &mut Cx) + 'static,
) {
    let profile = t.profile.clone();
    let demo = t.demo;
    let api = cx
        .try_global::<terminal::SessionClient>()
        .map(|s| s.0.clone());
    cx.spawn(async move |this, cx| {
        let paths = source.await;
        let res = cx
            .background_executor()
            .spawn(async move {
                let paths = paths?;
                let limits = if demo || paths.is_empty() {
                    None
                } else {
                    let api = api.ok_or(Error::Expired)?;
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?
                        .block_on(r::get_auth_user().send(&api))?
                        .attachment_limits
                };
                let file = limits
                    .as_ref()
                    .and_then(|l| l.file_bytes)
                    .unwrap_or(3 << 20)
                    .max(0) as u64;
                let total = limits
                    .and_then(|l| l.request_bytes)
                    .unwrap_or(4 << 20)
                    .max(0) as u64;
                upload_files(paths, file, total)
            })
            .await;
        let _ = this.update(cx, |t, cx| {
            if t.profile == profile && (demo || t.connection.signed) {
                done(t, res, cx);
                cx.notify()
            }
        });
    })
    .detach()
}

pub(super) fn layout(
    section: ui::virtual_list::Section,
    n: usize,
    mut card: impl FnMut(usize) -> Option<Div>,
) -> Div {
    column().pt(px(8.)).child(section.render(|i| {
        let mut line = row().items_start().w_full().gap(px(20.)).flex_none();
        for index in i * n..(i + 1) * n {
            line = line.child(fill().min_w_0().flex().children(card(index)));
        }
        line.into_any_element()
    }))
}
impl Desktop {
    pub(super) fn delete_note(&mut self, doc: Doc, p: Palette, w: &mut Window, cx: &mut Cx) {
        let id = doc.id.unwrap_or_default();
        if self.pages.notes.deleting.contains(&id) {
            return;
        }
        self.ask(
            "Delete Doc",
            format!(
                "Delete '{}' with its files and comments? Every workspace loses it. This cannot be undone.",
                doc.title.unwrap_or_default()
            ),
            "Delete",
            p,
            w,
            cx,
            move |t, cx| {
                let id = id.clone();
                let clear = |t: &mut Desktop, id: &str| {
                    t.pages
                        .notes
                        .docs
                        .retain(|doc| doc.id.as_deref() != Some(id));
                    t.pages.articles.remove(&format!("/pano/{id}"));
                    t.pages.notes.fields.retain(|(k, _), _| k != id);
                    t.pages.refresh();
                    if base(&t.path) == format!("/pano/{id}") {
                        t.visit("/pano".into())
                    }
                };
                if t.demo {
                    clear(t, &id);
                    return;
                }
                if !t.pages.notes.deleting.insert(id.clone()) {
                    return;
                }
                let req = r::delete_pano_id(&id);
                run(
                    t.profile.clone(),
                    cx,
                    move |api| async move { req.send(&api).await },
                    move |t, res, _| {
                        t.pages.notes.deleting.remove(&id);
                        match res {
                            Ok(_) => {
                                clear(t, &id);
                                t.toast = Some("Doc deleted".into());
                            }
                            Err(e) => t.toast = Some(failure(&e)),
                        }
                    },
                )
            },
        )
    }
    fn recolor(&mut self, mut doc: Doc, color: &str, cx: &mut Cx) {
        if doc.color.as_deref() == Some(color) {
            return;
        }
        doc.color = Some(color.to_owned());
        if self.demo {
            self.pages.notes.write(doc);
            return;
        }
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                let id = doc.id.ok_or_else(missing)?;
                let latest = read(&api, &id).await?;
                let mut draft = body(&latest);
                draft.color = doc.color;
                save(&api, &id, draft).await
            },
            |t, res, _| {
                t.pages.refresh();
                if let Err(e) = res {
                    t.toast = Some(failure(&e))
                }
            },
        )
    }
    fn note_menu(
        &mut self,
        overlay: Entity<ui::overlay::Overlay>,
        w: &mut Window,
        cx: &mut Cx,
        choose: impl Fn(&mut Self, usize, &mut Cx) + 'static,
    ) {
        cx.subscribe_in(&overlay, w, move |t, _, evt, _, cx| {
            t.commands = None;
            t.pages.notes.menu = None;
            if let ui::overlay::Outcome::Chosen(i) = evt {
                choose(t, *i, cx);
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
        cx.notify()
    }
    fn color_menu(
        &mut self,
        doc: Doc,
        anchor: ui::picker::Rect,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        use ui::overlay::{Kind, Options, Overlay};
        let selected = PAPERS
            .iter()
            .position(|s| Some(s.name) == doc.color.as_deref());
        let menu = cx.new(|cx| {
            Overlay::open(
                Options {
                    kind: Kind::Menu(anchor),
                    title: "Paper color".into(),
                    description: String::new(),
                    content: None,
                    actions: PAPERS.iter().map(|s| s.label.to_owned()).collect(),
                },
                p,
                w,
                cx,
            )
            .with_swatches(PAPERS.map(|s| s.swatch).into(), selected)
        });
        self.pages.notes.menu = doc.id.clone().map(|id| (id, "Color"));
        self.note_menu(menu, w, cx, move |t, i, cx| {
            t.recolor(doc.clone(), PAPERS[i].name, cx)
        });
    }
    pub(super) fn make_task(
        &mut self,
        doc: Doc,
        anchor: ui::picker::Rect,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        use ui::overlay::{Kind, Options, Overlay};
        let spaces = self.board.spaces.clone();
        if self.pages.notes.making_task || doc.created_by_workspace_id.is_some() {
            return;
        }
        let menu = cx.new(|cx| {
            Overlay::open(
                Options {
                    kind: Kind::Menu(anchor),
                    title: "Make a task in".into(),
                    description: if spaces.is_empty() {
                        "No workspaces yet.".into()
                    } else {
                        String::new()
                    },
                    content: None,
                    actions: spaces.iter().map(|s| s.name.clone()).collect(),
                },
                p,
                w,
                cx,
            )
            .with_menu_heading()
        });
        self.pages.notes.menu = doc.id.clone().map(|id| (id, "Make it a task"));
        self.note_menu(menu,w,cx,move|t,i,cx|{
            if t.pages.notes.making_task{return}
            let workspace=spaces[i].id.clone();
            let name=spaces[i].name.clone();
            let id=doc.id.clone().unwrap_or_default();
            if t.demo{t.visit("/workspaces/w0/tasks/t0".into());return}
            t.pages.notes.making_task=true;
            run(t.profile.clone(),cx,move|api|async move{
                let d=read(&api,&id).await?;
                let body=format!("{}\n\n---\nFrom the Pano doc `{id}`: read it with the pano tool for its files and comments.",d.markdown.unwrap_or_default());
                task(&api,&workspace,&d.title.unwrap_or_default(),&body,json!({}),&[],None).await
            },move|t,res,cx|{
                t.pages.notes.making_task=false;
                match res{
                    Ok(k)=>t.add_toast(ui::overlay::Toast {
                    message: format!("Task created in {name}"),
                    path: Some(format!("/workspaces/{}/tasks/{}",k.space,k.id)),
                    tone: "success",
                    ..Default::default()
                },cx),
                    Err(e)=>t.toast=Some(format!("Failed to create the task. {}",failure(&e)))
                }
            })
        })
    }
    fn note_card(&self, doc: &Doc, p: Palette, cx: &mut Cx) -> Div {
        let id = doc.id.clone().unwrap_or_default();
        let path = format!("/pano/{id}");
        let actions = Rc::new(doc.clone());
        let open = self
            .pages
            .notes
            .menu
            .as_ref()
            .filter(|(owner, _)| self.commands.is_some() && owner == &id)
            .map(|(_, action)| *action);
        let color = paper(doc.color.as_deref().unwrap_or_default());
        let author = owner(&self.board, doc);
        let by = author.clone();
        let expiry = pano_doc::expiry(doc);
        let mut foot = row()
            .flex_none()
            .gap(px(8.))
            .px(px(20.))
            .h(px(49.))
            .border_t_1()
            .border_color(rgba(0x00000019))
            .child(
                row()
                    .id(format!("author-{id}"))
                    .tooltip(ui::tooltip::title(by.clone()))
                    .flex_none()
                    .size(px(24.))
                    .rounded_full()
                    .justify_center()
                    .bg(rgb(if matches!(color.name, "yellow" | "amber") {
                        color.accent
                    } else {
                        color.tag_ink()
                    }))
                    .child(
                        text(
                            author
                                .chars()
                                .next()
                                .unwrap_or('?')
                                .to_uppercase()
                                .to_string(),
                            10.,
                            15.,
                            0xffffff,
                        )
                        .font_weight(FontWeight::BLACK),
                    ),
            )
            .child(
                text(
                    format!("{author} · {}", stamp(doc)),
                    11.,
                    16.5,
                    color.muted(),
                )
                .flex_1()
                .truncate()
                .id(format!("expiry-{id}"))
                .tooltip(ui::tooltip::title(expiry.clone())),
            );
        for (label, svg) in [
            (
                "Edit",
                r#"<path stroke-width="1.75" d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L6.832 19.82a4.5 4.5 0 0 1-1.897 1.13l-2.685.8.8-2.685a4.5 4.5 0 0 1 1.13-1.897L16.863 4.487Z"/>"#,
            ),
            (
                "Color",
                r#"<path stroke-width="1.75" d="M4.098 19.902a3.75 3.75 0 0 0 5.304 0l6.401-6.402M6.75 21A3.75 3.75 0 0 1 3 17.25V4.125C3 3.504 3.504 3 4.125 3h5.25c.621 0 1.125.504 1.125 1.125v4.072M6.75 21a3.75 3.75 0 0 0 3.75-3.75V8.197M6.75 21h13.125c.621 0 1.125-.504 1.125-1.125v-5.25c0-.621-.504-1.125-1.125-1.125h-4.072M10.5 8.197l2.88-2.88c.438-.439 1.15-.439 1.59 0l3.712 3.713c.44.44.44 1.152 0 1.59l-2.879 2.88M6.75 17.25h.008v.008H6.75v-.008Z"/>"#,
            ),
            ("Delete", PANO_DELETE),
            ("Make it a task", PANO_TASK),
        ] {
            if label == "Make it a task" && doc.created_by_workspace_id.is_some() {
                continue;
            }
            let doc = Rc::clone(&actions);
            let disabled = label == "Make it a task" && self.pages.notes.making_task;
            let anchor = MenuAnchor::default();
            let hit = anchor.clone();
            let action = paper_card::link(format!("{label}{id}"), label, cx, move |t, w, cx| {
                let doc = doc.as_ref().clone();
                match label {
                    "Edit" => t.visit(format!(
                        "/pano/{}?edit=1",
                        doc.id.as_deref().unwrap_or_default()
                    )),
                    "Delete" => t.delete_note(doc, p, w, cx),
                    "Color" => t.color_menu(doc, hit.bounds(), p, w, cx),
                    _ => t.make_task(doc, hit.bounds(), p, w, cx),
                }
            })
            .p(px(4.))
            .rounded(px(2.))
            .when(self.commands.is_none(), |d| {
                d.tooltip(ui::tooltip::title(label))
            })
            .when(matches!(label, "Color" | "Make it a task"), |d| {
                d.aria_expanded(open == Some(label))
                    .relative()
                    .child(anchor.measure())
            })
            .child(icon(svg, 16., color.muted()));
            foot = if disabled {
                foot.child(
                    action
                        .opacity(0.4)
                        .tab_stop(false)
                        .cursor_default()
                        .a11y_synthetic_children(ui::rows::disabled),
                )
            } else {
                foot.child(ui::motion::Hover(
                    format!("tool-{label}-{id}").into(),
                    move |t| action.opacity(0.6 + 0.4 * t).bg(rgb(0).alpha(0.1 * t)),
                ))
            };
        }
        paper_card::card(
            if open.is_some() {
                paper_card::Board::MenuOpen
            } else {
                paper_card::Board::Personal
            },
            &id,
            color,
            self.dark,
            column()
                .size_full()
                .child(
                    paper_card::link(format!("open-{id}"), "Open note", cx, move |t, _, _| {
                        t.visit(path.clone())
                    })
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(paper_body(doc, false, p, cx)),
                )
                .child(foot),
            self.popup.is_none() && self.commands.is_none(),
        )
    }
    fn send_note_chat(&mut self, cx: &mut Cx) {
        let notes = &mut self.pages.notes;
        let input = notes.value("board", "Message supervisor", cx);
        let msg = input.trim();
        if notes.busy || msg.is_empty() {
            return;
        }
        if self.demo {
            self.visit("/pano/chat/w0/t0".into());
            return;
        }
        let Some(ws) = self
            .board
            .spaces
            .iter()
            .find(|s| s.name == "supervisor" && s.parent.is_empty() && s.connected)
        else {
            self.toast = Some("Supervisor offline".into());
            return;
        };
        let workspace = ws.id.clone();
        let tag = notes.tag.clone();
        let doc = tag.as_deref().map(|id| {
            (
                id,
                notes
                    .docs
                    .iter()
                    .find(|d| d.id == tag)
                    .and_then(|d| d.title.as_deref())
                    .unwrap_or_default(),
            )
        });
        let (title, body) = chat_task(msg, doc);
        let files = notes.uploads.clone();
        let Some(mut payload) = self.pano_payload(&workspace, ws.allow_all, &title, &body, cx)
        else {
            return;
        };
        payload["task"]["attachments"] = json!(files);
        if let Some(id) = tag {
            payload["panoDocId"] = json!(id)
        }
        self.pages.notes.busy = true;
        run(
            self.profile.clone(),
            cx,
            move |api| async move { send_payload(&api, &workspace, payload, &files).await },
            move |t, res, cx| {
                let notes = &mut t.pages.notes;
                notes.busy = false;
                match res {
                    Ok((k, scheduled)) => {
                        if notes.value("board", "Message supervisor", cx) == input {
                            notes.set("board", "Message supervisor", "", cx);
                        }
                        notes.tag = None;
                        notes.uploads.clear();
                        t.reset_pano_options();
                        if scheduled {
                            t.toast = Some("Task scheduled".into())
                        } else if base(&t.path) == "/pano" {
                            t.visit(k.path("/pano/chat"))
                        }
                    }
                    Err(e) => t.toast = Some(failure(&e)),
                }
            },
        )
    }
    fn note_chat(&mut self, p: Palette, size: f32, cx: &mut Cx) -> Div {
        let notes = &mut self.pages.notes;
        let field = notes.field("board", "Message supervisor", "", Mode::Composer, p, cx);
        let mut area = column()
            .flex_none()
            .px(px(16.))
            .pt(px(12.))
            .pb(px(16.))
            .gap(px(8.));
        let ws = self
            .board
            .spaces
            .iter()
            .find(|s| s.name == "supervisor" && s.parent.is_empty());
        let live = self.demo || ws.is_some_and(|s| s.connected);
        let disabled = !live || notes.busy;
        if field.read(cx).disabled != disabled {
            field.update(cx, |e, cx| {
                e.disabled = disabled;
                cx.notify()
            });
        }
        if !live {
            let path = ws
                .map(|s| format!("/workspaces/{}", s.id))
                .unwrap_or_else(|| "/workspaces/new".into());
            let dark = self.dark;
            return area.child(column().relative()
                .child(field)
                .when(notes.value("board","Message supervisor",cx).is_empty(), |d| d.child(
                    text("Connect your supervisor agent to start chatting",14.,20.,p.muted)
                    .absolute().top(px(12.)).left(px(14.)))))
                .child(row().gap(px(12.)).h(px(34.)).px(px(12.)).rounded(px(6.)).border_1()
                    .border_color(rgb(if dark {0x82181a} else {0xffc9c9}))
                    .bg(rgb(if dark {0x361014} else {0xfef2f2}))
                    .child(swatch(0xfb2c36,10.))
                    .child(text("Supervisor offline. Connect your supervisor agent to start chatting.",11.,16.5,if dark {0xffa2a2}else{0xc10007}).font_weight(FontWeight::BOLD))
                    .child(fill())
                    .when(ws.is_some(),|d|d.child(button("connect","Connect",p,cx,move|t,_,_|t.visit(path.clone())).child(text("Connect",11.,16.5,if dark {0xffa2a2}else{0xc10007}).underline().font_weight(FontWeight::BOLD)))));
        }
        let input = field.read(cx).value().to_string();
        let docs = notes
            .docs
            .iter()
            .filter_map(|d| Some((d.id.clone()?, d.title.clone()?)))
            .collect::<Vec<_>>();
        if field.read(cx).documents != docs {
            field.update(cx, |e, cx| {
                e.documents = docs;
                cx.notify()
            });
        }
        if let Some(doc) = notes.docs.iter().find(|d| d.id == notes.tag) {
            let note = format!(
                "The task is linked to {}",
                doc.title.as_deref().unwrap_or_default()
            );
            area = area.child(
                chip(
                    "untag",
                    format!("#{} ×", doc.title.as_deref().unwrap_or_default()),
                    p,
                    cx,
                    |t, _, _| t.pages.notes.tag = None,
                )
                .aria_label("Untag the doc")
                .aria_description(note.clone())
                .tooltip(ui::tooltip::title(note.clone())),
            )
        }
        for (i, f) in notes.uploads.iter().enumerate() {
            area = area.child(chip(
                ("upload", i),
                format!("{} ×", f.filename.as_deref().unwrap_or_default()),
                p,
                cx,
                move |t, _, _| {
                    t.pages.notes.uploads.remove(i);
                },
            ))
        }
        let busy = notes.busy;
        let id = ws.map_or_else(|| "supervisor".to_owned(), |s| s.id.clone());
        let allow = ws.is_some_and(|s| s.allow_all);
        let controls = self.pano_options(
            id.clone(),
            allow,
            size < 672.,
            busy,
            &field,
            |t, _, cx| {
                if !t.pages.notes.busy {
                    t.pages.notes.busy = true;
                    pick(t, cx, finish_attachments)
                }
            },
            p,
            cx,
        );
        #[cfg(feature = "voice")]
        {
            area = area.children(self.voice_status(&field, &id, p, cx));
        }
        area.child(column().relative().rounded(px(4.)).shadow_sm()
            .capture_key_down(cx.listener(|t, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && t.close_pano_options() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(field)
            .when(input.is_empty(),|d|d.child(text("Ask supervisor about the Pano, # to tag a doc... (Cmd ⌘ + Enter to send)",13.,20.,p.muted).absolute().top(px(12.)).left(px(14.)).right(px(14.))))
            .child(controls.absolute().bottom(px(8.)).left(px(13.)).right(px(48.))))
    }
    pub(super) fn notes_page(&mut self, p: Palette, w: &Window, cx: &mut Cx) -> Div {
        let size = width(self, w);
        if self.path.contains("/chat/") && w.viewport_size().width < px(1024.) {
            return div();
        }
        let n = &mut self.pages.notes;
        if !self.demo
            && !self.connection.offline
            && needs_supervisor(&self.board, n.supervisor_attempt, self.request)
        {
            n.supervisor_attempt = Some(self.request);
            run(
                self.profile.clone(),
                cx,
                |api| async move { r::post_workspaces_supervisor().send(&api).await },
                |t, res, _| match res {
                    Ok(v) => {
                        if let Some(space) = v.workspace.and_then(crate::records::workspace)
                            && t.board.space(&space.id).is_none()
                        {
                            t.board.spaces.push(space);
                        }
                    }
                    Err(e) => t.toast = Some(failure(&e)),
                },
            );
        }
        if !n.loading && (!n.loaded || n.revision != self.pages.revision) {
            n.revision = self.pages.revision;
            if self.demo {
                if !n.loaded {
                    n.docs = demo();
                    n.loaded = true
                }
            } else {
                n.loading = true;
                run(
                    self.profile.clone(),
                    cx,
                    |api| async move { r::get_pano().send(&api).await },
                    |t, res, _| {
                        let n = &mut t.pages.notes;
                        n.loaded = true;
                        n.loading = false;
                        match res {
                            Ok(v) => {
                                n.docs = v.docs.unwrap_or_default();
                                n.error = None
                            }
                            Err(e) => n.error = Some(failure(&e)),
                        }
                    },
                )
            }
        }
        let field = n.field("board", "Filter by title", "", Mode::Field, p, cx);
        let query = field.read(cx).value().to_owned();
        let color = n.color.clone();
        let mut pills = row()
            .id("pano-colors")
            .role(Role::RadioGroup)
            .aria_label("Filter by color")
            .flex_wrap()
            .gap(px(6.));
        for i in 0..=PAPERS.len() {
            let (id, label, dot) = if i == 0 {
                ("", "All", None)
            } else {
                let s = PAPERS[i - 1];
                (s.name, s.label, Some(s.dot))
            };
            let selected = id == color;
            let dark = self.dark;
            let pill = paper_card::link(("filter", i), label, cx, move |t, _, _| {
                let c = &mut t.pages.notes.color;
                *c = if c == id { String::new() } else { id.into() }
            })
            .role(Role::RadioButton)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .px(px(10.))
            .h(px(26.5))
            .gap(px(6.))
            .border_1()
            .rounded_full()
            .border_color(rgba(0))
            .when(selected, |d| d.bg(rgb(0xd97706)))
            .when(!selected && i == 0, |d| {
                d.bg(rgb(if dark { 0x27272a } else { 0xe7e5e4 }))
            })
            .when(!selected && i != 0, |d| {
                d.bg(rgba(if dark { 0x27272acc } else { 0xffffffff }))
            })
            .children(dot.map(|v| swatch(v, 10.)))
            .child(
                text(
                    label,
                    11.,
                    16.,
                    if selected {
                        0xffffff
                    } else if dark {
                        0xd6d3d1
                    } else {
                        0x44403c
                    },
                )
                .font_weight(FontWeight::BOLD),
            );
            pills = if selected || i == 0 {
                pills.child(pill)
            } else {
                pills.child(ui::motion::Hover(("filter-border", i).into(), move |t| {
                    let (base, over) = if dark {
                        (0x3f3f46, 0x52525c)
                    } else {
                        (0xe7e5e4, 0xd6d3d1)
                    };
                    pill.border_color(rgb(ui::motion::tint(base, over, t)))
                }))
            };
        }
        let dark = self.dark;
        let mut grid = column()
            .relative()
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        use gpui::{Bounds, point, size};
                        let clip = window.content_mask().bounds.intersect(&bounds);
                        let ink = rgba(if dark { 0xffffff17 } else { 0x00000021 });
                        let mut y = bounds.top() + px(8.);
                        while y < clip.bottom() {
                            if y >= clip.top() {
                                let mut x = bounds.left() + px(8.);
                                while x < clip.right() {
                                    window.paint_quad(
                                        gpui::fill(
                                            Bounds::new(point(x, y), size(px(2.), px(2.))),
                                            ink,
                                        )
                                        .corner_radii(px(1.)),
                                    );
                                    x += px(18.);
                                }
                            }
                            y += px(18.);
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .gap(px(20.))
            .px(px(16.))
            .pb(px(if w.viewport_size().width < px(1024.) {
                56.
            } else {
                40.
            }))
            .flex_none()
            .child(
                (if size >= 1136. {
                    row().gap(px(16.))
                } else {
                    column().gap(px(8.))
                })
                .child(
                    div()
                        .w_full()
                        .flex_none()
                        .max_w(px(if size >= 640. { 384. } else { size }))
                        .relative()
                        .h(px(34.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(p.rail))
                        .overflow_hidden()
                        .bg(rgb(p.stage))
                        .child(div().px(px(12.)).child(field))
                        .when(query.is_empty(), |d| {
                            d.child(
                                text(
                                    "Filter by title",
                                    12.,
                                    16.,
                                    if dark { p.idle } else { p.muted },
                                )
                                .absolute()
                                .left(px(12.))
                                .top(px(9.)),
                            )
                        }),
                )
                .child(pills),
            );
        let matches = matching_notes(&query, &color);
        let shown = n
            .docs
            .iter()
            .enumerate()
            .filter_map(|(i, d)| matches(d).then_some(i))
            .collect::<Vec<_>>();
        if !n.docs.is_empty() && (!query.trim().is_empty() || !color.is_empty()) {
            grid = grid.child(
                row()
                    .gap(px(12.))
                    .child(text(
                        format!("Showing {} of {}", shown.len(), n.docs.len()),
                        11.,
                        16.,
                        p.quiet,
                    ))
                    .child(
                        button("reset", "Reset", p, cx, |t, _, cx| {
                            let n = &mut t.pages.notes;
                            n.color.clear();
                            n.set("board", "Filter by title", "", cx)
                        })
                        .child(text("Reset", 11., 16., p.button)),
                    ),
            )
        }
        if let Some(error) = &n.error {
            grid = grid.child(chip(
                "retry",
                format!("{error}   Retry"),
                p,
                cx,
                |t, _, _| t.pages.refresh(),
            ))
        } else if !n.loaded {
            grid = grid.child(text("Loading the Pano…", 11., 16.5, p.muted))
        } else {
            let mut palette = row()
                .rounded_full()
                .py(px(6.))
                .px(px(8.))
                .gap(px(6.))
                .bg(rgb(if dark { p.hover } else { 0xf3f4f6 }));
            for s in PAPERS {
                let link = paper_card::link(
                    s.name,
                    format!("New {} note", s.label),
                    cx,
                    move |t, _, _| t.visit(format!("/pano/new?color={}", s.name)),
                )
                .tooltip(ui::tooltip::title(s.label));
                palette = palette.child(ui::motion::Hover(
                    format!("paper-zoom-{}", s.name).into(),
                    move |t: f32| {
                        link.child(
                            swatch(s.swatch, 20. + 2. * t)
                                .m(px(-t))
                                .border_1()
                                .border_color(rgba(0x00000019)),
                        )
                    },
                ))
            }
            let add = paper_card::link("new-note", "New note", cx, |t, _, _| {
                t.visit("/pano/new".into())
            })
            .flex_col()
            .gap(px(12.));
            let add = ui::motion::Hover("new-note-zoom".into(), move |t: f32| {
                add.child(
                    row()
                        .size(px(48. + 2.4 * t))
                        .m(px(-1.2 * t))
                        .justify_center()
                        .rounded(px(12.))
                        .bg(rgb(0xffdcb5))
                        .child(icon(PLUS, 24., 0x7a3d06)),
                )
                .child(text("New note", 16., 24., p.button).font_weight(FontWeight::BLACK))
            });
            let new=column().bg(rgba(if dark {0x18181b99} else {0xffffff99})).flex_1().min_w_0().items_center().justify_center().gap(px(12.)).px(px(20.)).h(px(if size<640.{192.}else{288.})).relative().child(ui::rows::dashed_outline(p.rail,6.)).rounded(px(6.))
 .child(add)
 .child(text(if n.docs.is_empty(){"Nothing on the Pano yet. Agents post here with the pano tool, or write the first note."}else{"Pick its paper, or press N"},11.,16.5,p.quiet).text_center()).child(palette);
            let empty = !n.docs.is_empty() && shown.is_empty();
            let mut first = Some(new);
            let cols = columns(size);
            let count = (shown.len() + 1 + usize::from(empty)).div_ceil(cols);
            let section = self.sections.rows("pano", count, 288., 28.);
            grid = grid.child(layout(section, cols, |i| match i {
                0 => first.take(),
                1 if empty => Some(text(no_matches(&query, &color), 11., 16., p.quiet).flex_1()),
                _ => shown
                    .get(i - 1)
                    .map(|&index| self.note_card(&self.pages.notes.docs[index], p, cx)),
            }));
        }
        let list=column().flex_1().min_h_0().id("pano").when(self.path.contains("/chat/"), |d| d.pr(px(6.))).track_scroll(self.scrolls.entry("/pano".into()).or_default()).overflow_y_scroll()
 .child(heading(size,"Docs every workspace's agents share. An agent posts one and passes its id to the agents that need it.",p)).child(grid);
        column()
            .min_w_0()
            .flex_1()
            .h_full()
            .when(w.viewport_size().width < px(1024.), |d| d.p(px(8.)))
            .when(
                w.viewport_size().width >= px(1024.) && !self.path.contains("/chat/"),
                |d| d.pt(px(8.)),
            )
            .child(list)
            .when(
                w.viewport_size().width >= px(1024.) && !self.path.contains("/chat/"),
                |d| d.child(self.note_chat(p, size, cx)),
            )
    }
}
pub(super) fn heading(size: f32, subtitle: &str, p: Palette) -> Div {
    column()
        .flex_none()
        .px(px(16.))
        .pt(px(if size < 768. { 16. } else { 8. }))
        .pb(px(24.))
        .gap(px(2.))
        .child(ui::typography::page_title("Pano", size < 768., false, p))
        .child(text(subtitle.to_owned(), 12., 16., p.quiet))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_and_columns() {
        let docs = demo();
        assert!(matching_notes(" FIELD ", "yellow")(&docs[0]));
        assert!(matching_notes("  ", "")(&Doc::default()));
        assert!(!matching_notes("missing", "")(&docs[0]));
        assert!(!matching_notes("", "blue")(&docs[0]));
        assert_eq!(paper("unknown").name, "yellow");
        assert_eq!(
            [527., 528., 912., 1168., 1424.].map(columns),
            [1, 2, 3, 4, 5]
        );
    }
    #[test]
    fn file_budgets() {
        let entries = [gpui::ClipboardEntry::Image(gpui::Image {
            format: gpui::ImageFormat::Png,
            id: 17,
            bytes: vec![1, 2, 3],
        })];
        let images = Upload::from_clipboard(&entries);
        assert!(upload_files(images.clone(), 2, 4).is_err());
        assert!(upload_files(images.clone(), 3, 3).is_err());
        let result = upload_files(images, 3, 4).unwrap();
        assert_eq!(result[0].mime_type.as_deref(), Some("image/png"));
        assert_eq!(result[0].filename.as_deref(), Some("image-17.png"));
        assert_eq!(result[0].data.as_deref(), Some("AQID"));
        let path = std::path::PathBuf::from("Cargo.toml");
        assert!(upload_files(vec![Upload::File(path.clone())], 2, 4096).is_err());
        let len = path.metadata().unwrap().len();
        assert!(upload_files(vec![Upload::File(path.clone())], len, len).is_err());
        assert_eq!(
            upload_files(vec![Upload::File(path)], len, 2 * len)
                .unwrap()
                .len(),
            1
        );
    }
}

fn no_matches(query: &str, color: &str) -> String {
    if query.trim().is_empty() {
        return "No doc in this color.".into();
    }
    let suffix = if color.is_empty() {
        ""
    } else {
        " in this color"
    };
    format!("No doc's title matches “{query}”{suffix}.")
}
#[test]
fn empty_result_explains_both_filters() {
    assert_eq!(no_matches(" ", "pink"), "No doc in this color.");
    assert_eq!(no_matches("a", ""), "No doc's title matches “a”.");
    assert_eq!(
        no_matches("a", "pink"),
        "No doc's title matches “a” in this color."
    );
}

fn chat_task(msg: &str, doc: Option<(&str, &str)>) -> (String, String) {
    let msg = msg.trim();
    let first = msg.lines().next().unwrap_or_default().trim();
    let title = if first.encode_utf16().count() > 80 {
        let mut end = 0;
        let short = first
            .chars()
            .take_while(|c| {
                end += c.len_utf16();
                end <= 79
            })
            .collect::<String>();
        format!("{}…", short.trim_end())
    } else {
        first.to_owned()
    };
    let about = doc.map_or_else(String::new, |(id, title)| {
        format!("It is about the Pano doc `{id}` (\"{title}\"): read it with the pano tool first. ")
    });
    let body = format!(
        "{msg}\n\n---\nSent from the Pano chat: the person is looking at the Pano board, the account's shared docs. {about}They may want a doc posted or changed, or to talk about one: read the board with the pano tool when it helps. Reply in this task."
    );
    (title, body)
}

#[std::prelude::v1::test]
fn chat_task_keeps_the_doc_and_bounds_the_first_line() {
    let (title, body) = chat_task(" First line  \n Second ", Some(("d0", "Field notes")));
    assert_eq!(title, "First line");
    assert!(body.starts_with("First line  \n Second\n\n---\nSent from the Pano chat:"));
    assert!(body.contains("doc `d0` (\"Field notes\")"));
    assert!(body.ends_with("Reply in this task."));
    let (title, body) = chat_task(&"😀".repeat(41), None);
    assert_eq!(title, format!("{}…", "😀".repeat(39)));
    assert!(!body.contains("It is about"));
    assert_eq!(
        chat_task(&format!("{}    abc", "a".repeat(77)), None).0,
        format!("{}…", "a".repeat(77))
    );
}

#[test]
fn code_and_table_headers_follow_the_paper_surface() {
    let dark = theme::palette(true);
    let light = theme::palette(false);
    for paper in PAPERS {
        let colors = paper.markdown_palette(dark);
        assert_eq!(colors.ink, paper.body);
        assert_eq!(colors.hover, paper.bg);
        assert_eq!(colors.line, paper.bg);
        let day = paper.markdown_palette(light);
        assert_eq!(day.hover, ui::motion::tint(paper.bg, 0x18181b, 0.03));
        assert_eq!(day.line, ui::motion::tint(paper.bg, 0x18181b, 0.08));
        assert_eq!(colors.quiet, 0xa1a1aa);
        assert_eq!(day.quiet, 0x71717a);
    }
    let comment = Paper {
        bg: dark.stage,
        body: dark.button,
        ..PAPERS[0]
    };
    assert_eq!(comment.markdown_palette(dark).hover, dark.stage);
}
