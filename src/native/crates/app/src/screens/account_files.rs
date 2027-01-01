// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The file stays local between checking and approval. Confirmation sends
//! exactly the checked bytes, even if the selected file has since changed.
use super::account::*;
use std::{io::Read, path::Path, sync::Arc};

const DEFAULT_LIMIT: u64 = 16 << 20;
const MAX_LIMIT: u64 = 128 << 20;

// Preview agent instructions literally. Preserve line breaks and tabs, but
// make invisible formatting and direction changes visible before consent.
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
impl Page {
    pub fn export(&self, team: Option<&str>, cx: &Ctx<Page>) -> View {
        let kind = if team.is_some() { "team" } else { "account" };
        if list(&self.data["user"]["exportsOff"])
            .iter()
            .any(|v| v == kind)
        {
            return self.help("The admin of this server has switched this export off. Ask them if you need your data.");
        }
        let team = team.map(str::to_string);
        self.button(
            if team.is_some() {
                "Export the team"
            } else {
                "Export my data"
            },
            cx,
            move |_, _, cx| {
                let pick = cx
                    .prompt_for_new_path(Path::new("."), Some(&format!("agentrq-{kind}.json.gz")));
                let req = match &team {
                    Some(id) => r::get_data_kind_export("team").query("of", id),
                    None => r::get_account_export(),
                };
                cx.spawn(async move |page, cx| {
                    if let Ok(Ok(Some(path))) = pick.await {
                        let _ = page.update(cx, |p, cx| {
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
                            cx.notify()
                        });
                    }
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
        self.run(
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
                        serde_json::to_value(req.send(&api).await?)?
                    }};
                }
                let response = if team {
                    send!(r::post_data_kind_import("team", (*bytes).clone()))
                } else {
                    send!(r::post_account_import((*bytes).clone()))
                };
                Ok(response)
            },
            move |p, v, _| {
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
        let limit = result["maxBytes"]
            .as_u64()
            .unwrap_or(DEFAULT_LIMIT)
            .min(MAX_LIMIT);
        let mut body = col().gap(px(12.));
        let status = s(&last["status"]);
        if !status.is_empty() {
            body = body.child(self.heading(format!("Import · {status}")));
            if let Some(counts) = last["counts"].as_object() {
                for (name, count) in counts {
                    if name == "agentTexts" {
                        continue;
                    }
                    if count != 0
                        && !count.is_null()
                        && !count.as_array().is_some_and(Vec::is_empty)
                    {
                        body = body
                            .child(self.help(format!("{name} · {}", visible(&count.to_string()))))
                    }
                }
            }
            for note in list(&last["notes"])
                .iter()
                .chain(list(&last["reasons"]))
                .chain(list(&last["addOnNotes"]))
            {
                body = body.child(self.help(note.as_str().unwrap_or(s(&note["text"])).to_owned()))
            }
        }
        if let Some(bytes) = self.upload_bytes.clone() {
            body=body.child(self.help("Only import an archive from someone you trust. Review scheduled work, triggers and agent instructions before continuing."));

            let approval = s(&last["approval"]).to_owned();
            let texts = list(&last["counts"]["agentTexts"]);
            let shown = self
                .choices
                .get("texts")
                .and_then(|v| v.parse().ok())
                .unwrap_or(100usize);
            if !texts.is_empty() {
                body = body.child(self.heading("Review agent instructions"));
            }
            for (at, entry) in texts.iter().take(shown).enumerate() {
                let key = format!("text-{at}");
                let open = self.checked(&key, false);
                let label = visible(s(&entry["title"]));
                let file = bytes.clone();
                let token = approval.clone();
                let fetch = entry["text"].is_null();
                body = body.child(self.button(
                    &format!("{} {label}", if open { "−" } else { "+" }),
                    cx,
                    move |p, _, cx| {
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
                            let done = move |p: &mut Page, v: Value, _: &mut Ctx<Page>| {
                                p.data["import"]["import"]["counts"]["agentTexts"][at]["text"] =
                                    v["text"].clone();
                            };
                            if team {
                                let req = r::post_data_kind_import("team", (*file).clone())
                                    .limits(file.len() as u64, MAX_LIMIT)
                                    .query("text", at)
                                    .query("approval", &token);
                                p.run(request!(req), done, cx)
                            } else {
                                p.run(
                                    request!(query(r::post_account_import((*file).clone()))),
                                    done,
                                    cx,
                                )
                            }
                        }
                    },
                ));
                if open {
                    body = body.child(self.help(if let Some(text) = entry["text"].as_str() {
                        visible(text)
                    } else if self.busy {
                        "Reading from your file…".into()
                    } else {
                        "Close and reopen to retry.".into()
                    }))
                }
            }
            if texts.len() > shown {
                body = body.child(self.button("Show more", cx, move |p, _, _| {
                    p.choices.insert("texts".into(), (shown + 100).to_string());
                }))
            }
            return body.child(
                row()
                    .child(self.button("Cancel", cx, |p, _, _| {
                        if p.busy {
                            return;
                        }
                        p.choices
                            .retain(|k, _| !k.starts_with("text-") && k != "texts");
                        p.upload_bytes = None;
                        p.data.as_object_mut().unwrap().remove("import");
                    }))
                    .child(self.button("Confirm import", cx, move |p, _, cx| {
                        // A checked archive with no agent work has an empty approval.
                        if p.busy {
                            return;
                        }
                        p.upload(team, bytes.clone(), Some(approval.clone()), cx)
                    })),
            );
        }
        let waiting = last["files"]["waiting"].as_u64().unwrap_or_default();
        if waiting > 0 {
            body = body.child(self.help(format!("{waiting} files waiting to transfer.")));
        }
        for missing in list(&last["files"]["missing"]) {
            body = body.child(self.help(visible(&format!(
                    "{} · {} · {}",
                    s(&missing["host"]),
                    s(&missing["why"]),
                    list(&missing["names"])
                        .iter()
                        .map(s)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))));
        }
        if matches!(status, "running" | "queued") || waiting > 0 {
            if !self.demo && self.error.is_empty() && self.data["followingImport"] != true {
                self.data["followingImport"] = json!(true);
                cx.spawn(async move |page, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(2))
                        .await;
                    let _ = page.update(cx, |p, cx| {
                        p.data["followingImport"] = json!(false);
                        if !p.busy && p.upload_bytes.is_none() && p.error.is_empty() {
                            p.data.as_object_mut().unwrap().remove("import");
                        }
                        cx.notify()
                    });
                })
                .detach();
            }
            return body
                .child(self.button("Refresh", cx, |p, _, _| {
                    p.data.as_object_mut().unwrap().remove("import");
                }))
                .when(!team && waiting > 0, |d| {
                    d.child(self.button("Stop fetching files", cx, |p, _, cx| {
                        p.run(
                            request!(r::post_account_import_files_stop()),
                            |p, v, _| p.data["import"] = v,
                            cx,
                        )
                    }))
                });
        }
        body.items_end().child(self.action(
            ui::forms::Action::Import,
            false,
            if team {
                "Import a team"
            } else {
                "Import my data"
            },
            cx,
            move |_, _, cx| {
                let pick = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: None,
                });
                cx.spawn(async move |page, cx| {
                    if let Ok(Ok(Some(mut paths))) = pick.await
                        && let Some(path) = paths.pop()
                    {
                        let data = cx
                            .background_executor()
                            .spawn(async move { bounded(std::fs::File::open(path)?, limit) })
                            .await;
                        let _ = page.update(cx, |p, cx| {
                            match data {
                                Ok(bytes) => p.upload(team, Arc::new(bytes), None, cx),
                                Err(e) => p.error = e.to_string(),
                            }
                            cx.notify()
                        });
                    }
                })
                .detach()
            },
        ))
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
