// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The new task's files: picking them, and refusing what the server would.
use super::*;

pub(super) fn attach(t: &mut Desktop, _: &mut Window, cx: &mut Cx) {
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
pub(super) const MB: u64 = 1 << 20;
/// What a server that says no limits takes: one file, and one request.
pub(super) const OLDER_LIMITS: (u64, u64) = (3 * MB, 4 * MB);
pub(super) fn upload_size(file: &Upload) -> u64 {
    match file {
        Upload::File(path) => path.metadata().map_or(0, |m| m.len()),
        Upload::Pasted(image) => image.bytes.len() as u64,
        Upload::Stored { data, .. } => data.len() as u64 / 4 * 3,
    }
}
/// The picked files the server takes, in their order, and why not the others,
/// in the web's words.
pub(super) fn fitting(
    picked: Vec<Upload>,
    held: &[Upload],
    limits: (u64, u64),
) -> (Vec<Upload>, Vec<String>) {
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
pub(super) fn hold(
    t: &mut Desktop,
    form: String,
    picked: Vec<Upload>,
    limits: (u64, u64),
    cx: &mut Cx,
) {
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
pub(crate) fn take_files(t: &mut Desktop, form: String, picked: Vec<Upload>, cx: &mut Cx) {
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
