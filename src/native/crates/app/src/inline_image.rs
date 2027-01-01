// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Request only images actually present in rendered markdown. Never pass
//! untrusted markdown paths to the filesystem or the session's request builder.
use super::{Desktop, Key};
use base64::{Engine, engine::general_purpose::STANDARD};
use client::{api::Api, routes as r};
use gpui::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::Arc,
};
use ui::theme::Palette;

const LIMIT: usize = 4 << 20;

#[derive(Clone, Hash)]
pub(super) enum Source {
    Note(String, String),
    Task(Key, String),
    Draft(String),
    Url(String),
}

impl Source {
    async fn load(self, api: &Api, team: &str) -> Option<Photo> {
        let bytes = match self {
            Self::Note(id, file) => {
                let req = if team.is_empty() {
                    r::get_pano_id_files_file_id(&id, &file)
                } else {
                    r::get_teams_team_id_pano_doc_id_files_file_id(team, &id, &file)
                };
                req.limits(0, LIMIT as u64).send(api).await.ok()?
            }
            Self::Task(key, file) => {
                let req = if team.is_empty() {
                    r::get_workspaces_id_tasks_task_id_attachments_attachment_id(
                        &key.space, &key.id, &file,
                    )
                } else {
                    r::get_teams_team_id_tasks_task_id_attachments_attachment_id(
                        team, &key.id, &file,
                    )
                };
                req.limits(0, LIMIT as u64).send(api).await.ok()?
            }
            Self::Draft(data) => {
                if data.len() > LIMIT.div_ceil(3) * 4 {
                    return None;
                }
                STANDARD.decode(data).ok()?
            }
            Self::Url(url) => api.picture(&url).await?,
        };
        Photo::decode(bytes)
    }
}
struct Photo {
    pixels: Arc<RenderImage>,
    bytes: Vec<u8>,
    mime: &'static str,
}
impl Photo {
    fn decode(bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() > LIMIT {
            return None;
        }
        let pixels = ui::rows::poster(&bytes)?;
        let mime = if bytes.starts_with(b"GIF") {
            "image/gif"
        } else if bytes.starts_with(b"RIFF") {
            "image/webp"
        } else if bytes.starts_with(&[0xff, 0xd8]) {
            "image/jpeg"
        } else {
            "image/png"
        };
        Some(Self {
            pixels,
            bytes,
            mime,
        })
    }
}

pub(super) fn install(
    view: &mut content::View,
    cx: &Context<Desktop>,
    files: Vec<(String, Option<String>, Source)>,
) {
    let desktop = cx.weak_entity();
    let palette = view.palette;
    view.inline_image = Some(Rc::new(move |url, alt| {
        let local = url.strip_prefix("attachment:").unwrap_or(url);
        let decoded = percent_encoding::percent_decode_str(local).decode_utf8_lossy();
        let (name, source) = if let Some((name, _, file)) = files.iter().find(|(name, link, _)| {
            name == local || name == &*decoded || link.as_deref() == Some(url)
        }) {
            (name.clone(), Some(file.clone()))
        } else if url.starts_with("https://")
            || url.starts_with("http://")
            || url.starts_with("/api/v1/")
        {
            (
                url.split(['?', '#'])
                    .next()
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    .unwrap_or("Image")
                    .to_owned(),
                Some(Source::Url(url.into())),
            )
        } else if let Some((mime, data)) = url
            .strip_prefix("data:image/")
            .and_then(|v| v.split_once(";base64,"))
        {
            (
                "Image".into(),
                matches!(mime, "png" | "jpeg" | "gif" | "webp").then(|| Source::Draft(data.into())),
            )
        } else {
            ("Image".into(), None)
        };
        let alt = if alt.trim().is_empty() {
            name.clone()
        } else {
            alt.to_owned()
        };
        Picture {
            desktop: desktop.clone(),
            source,
            name,
            alt,
            palette,
        }
        .into_any_element()
    }));
}

#[derive(IntoElement)]
struct Picture {
    desktop: WeakEntity<Desktop>,
    source: Option<Source>,
    name: String,
    alt: String,
    palette: Palette,
}

impl RenderOnce for Picture {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut hash = DefaultHasher::new();
        self.source.hash(&mut hash);
        self.alt.hash(&mut hash);
        let Some(owner) = self.desktop.upgrade() else {
            return div();
        };
        let desktop = owner.read(cx);
        let team = desktop.team().trim_start_matches("/teams/").to_owned();
        team.hash(&mut hash);
        desktop.profile.hash(&mut hash);
        desktop.path.hash(&mut hash);
        let api = cx
            .try_global::<terminal::SessionClient>()
            .filter(|_| desktop.connection.signed)
            .map(|s| s.0.clone());
        let key = format!("inline-{}", hash.finish());
        let frame = w.use_keyed_state(key, cx, |_, cx: &mut Context<Frame>| {
            let mut frame = Frame {
                picture: self,
                loading: false,
                photo: None,
            };
            if let (Some(source), Some(api)) = (frame.picture.source.take(), api) {
                frame.loading = true;
                cx.spawn(async move |weak, cx| {
                    let photo = cx
                        .background_executor()
                        .spawn(async move {
                            tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()
                                .ok()?
                                .block_on(source.load(&api, &team))
                        })
                        .await;
                    let _ = weak.update(cx, |frame, cx| {
                        frame.loading = false;
                        frame.photo = photo;
                        cx.notify();
                    });
                })
                .detach();
            }
            frame
        });
        div().w_full().child(frame)
    }
}
struct Frame {
    picture: Picture,
    loading: bool,
    photo: Option<Photo>,
}
impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pic = &self.picture;
        let Some(photo) = &self.photo else {
            let message = if self.loading {
                format!("Loading image — {}", pic.alt)
            } else {
                format!("Could not load image — {}", pic.alt)
            };
            return div().child(
                div()
                    .id("image-status")
                    .role(Role::Status)
                    .aria_label(message.clone())
                    .child(message),
            );
        };
        div().w_full().child(
            ui::rows::button(
                "preview",
                format!("Open image — {}", pic.alt),
                pic.palette,
                cx.listener(|frame, _, _, cx| {
                    let Some(photo) = frame.photo.as_ref() else {
                        return;
                    };
                    let _ = frame.picture.desktop.update(cx, |t, cx| {
                        t.present_file(crate::attachment::open(
                            frame.picture.name.clone(),
                            photo.mime,
                            photo.bytes.clone(),
                        ));
                        cx.notify();
                    });
                    cx.stop_propagation();
                }),
            )
            .debug_selector(|| format!("image:{}", pic.alt))
            .max_w_full()
            .child(
                img(photo.pixels.clone())
                    .max_w_full()
                    .rounded(ui::scale::px(4.)),
            ),
        )
    }
}

#[cfg(test)]
pub(super) const PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

#[tokio::test]
async fn inline_images_use_the_right_owner_and_reject_invalid_bytes() {
    use crate::shell::actions::test_server::{Step, TestServer, reply, send};
    let server = TestServer::start(|req| {
        if req.target.ends_with("/denied") {
            return reply("403 Forbidden", &[], "");
        }
        let bytes = STANDARD.decode(PNG).unwrap();
        vec![
            send(&format!(
                "HTTP/1.1 200 OK\r\ncontent-type: image/png\r\ncontent-length: {}\r\n\r\n",
                bytes.len()
            )),
            Step::Send(bytes),
        ]
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let task = Source::Task(
        Key {
            space: "w".into(),
            id: "t".into(),
        },
        "f".into(),
    );
    let doc = Source::Note("d".into(), "f".into());
    for (source, team, path) in [
        (doc.clone(), "", "pano/d/files/f"),
        (doc, "s", "teams/s/pano/d/files/f"),
        (task.clone(), "", "workspaces/w/tasks/t/attachments/f"),
        (task, "s", "teams/s/tasks/t/attachments/f"),
        (Source::Url("/api/v1/image".into()), "", "image"),
    ] {
        let photo = source.load(&api, team).await.unwrap();
        assert_eq!(photo.mime, "image/png");
        assert_eq!(
            server.requests().last().unwrap().target,
            format!("/api/v1/{path}")
        );
    }
    assert!(
        Source::Note("d".into(), "denied".into())
            .load(&api, "")
            .await
            .is_none()
    );
    assert!(Source::Draft(PNG.into()).load(&api, "").await.is_some());
    assert!(Source::Draft("bad".into()).load(&api, "").await.is_none());
    assert!(Photo::decode(vec![0; LIMIT + 1]).is_none());
    assert!(Photo::decode(b"<html>not a photo</html>".to_vec()).is_none());
    assert_eq!(server.requests().len(), 6);
}
