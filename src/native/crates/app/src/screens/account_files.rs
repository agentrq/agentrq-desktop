// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The file stays local between checking and approval. Confirmation sends
//! exactly the checked bytes, even if the selected file has since changed.
use super::account::*;
use std::{
    io::{Read, Write},
    path::Path,
    sync::Arc,
};

const LIMIT: u64 = 16 << 20;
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
            move |p, _, cx| {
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
                                    let mut file = std::fs::File::create_new(path)?;
                                    file.write_all(&reply.body)?;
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
                        let mut req = $req;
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
        let limit = result["maxBytes"].as_u64().unwrap_or(LIMIT).min(LIMIT);
        let mut body = col().gap(px(12.));
        let status = s(&last["status"]);
        if !status.is_empty() {
            body = body.child(self.heading(format!("Import · {status}")));
            if let Some(counts) = last["counts"].as_object() {
                for (name, count) in counts {
                    if count != 0 && !count.is_null() {
                        body = body.child(self.help(format!("{name} · {count}")))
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
            let approval = s(&last["approval"]).to_owned();
            return body.child(
                row()
                    .child(self.button("Cancel", cx, |p, _, _| {
                        p.upload_bytes = None;
                        p.data["import"] = json!({})
                    }))
                    .child(self.button("Confirm import", cx, move |p, _, cx| {
                        if approval.is_empty() {
                            p.error = "The server did not approve this file.".into();
                            return;
                        }
                        p.upload(team, bytes.clone(), Some(approval.clone()), cx)
                    })),
            );
        }
        if matches!(status, "running" | "queued")
            || last["files"]["waiting"].as_u64().unwrap_or_default() > 0
        {
            return body
                .child(self.button("Refresh", cx, |p, _, _| {
                    p.data.as_object_mut().unwrap().remove("import");
                }))
                .when(!team, |d| {
                    d.child(self.button("Stop fetching files", cx, |p, _, cx| {
                        p.run(
                            request!(r::post_account_import_files_stop()),
                            |p, v, _| p.data["import"] = v,
                            cx,
                        )
                    }))
                });
        }
        body.child(self.button(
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
