// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shared session and layout for pages with an optional conversation outlet.
use super::*;
use client::{
    api::{Api, Error, Result},
    routes as r,
};
use serde_json::json;
use std::future::Future;
#[path = "kanban_board.rs"]
mod kanban_board;

#[path = "kanban.rs"]
mod kanban;

#[path = "pano.rs"]
mod pano;

#[path = "pano_doc.rs"]
mod pano_doc;

#[path = "team_pano.rs"]
mod team_pano;

#[derive(Default)]
pub(super) struct Pages {
    board: kanban_board::State,
    notes: pano::Notes,
    shared: HashMap<String, pano::Notes>,
    articles: HashMap<String, pano_doc::Article>,
    revision: u64,
}
impl Pages {
    pub(super) fn refresh(&mut self) {
        self.revision += 1
    }
}
fn failure(e: &Error) -> String {
    match e {
        Error::Maintenance(_) | Error::Network(_) | Error::Timeout => {
            "Server offline. Check your connection and retry.".into()
        }
        Error::Http(_, v) => v["error"]["message"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| e.to_string()),
        _ => e.to_string(),
    }
}
fn base(path: &str) -> &str {
    path.split(['?', '#'])
        .next()
        .unwrap()
        .split("/chat/")
        .next()
        .unwrap()
        .trim_end_matches('/')
}
fn suffix(path: &str) -> &str {
    path.find(['?', '#']).map_or("", |i| &path[i..])
}
fn run<T: Send + 'static, F: Future<Output = Result<T>> + Send + 'static>(
    profile: String,
    cx: &mut Context<Desktop>,
    job: impl FnOnce(Api) -> F + Send + 'static,
    done: impl FnOnce(&mut Desktop, Result<T>, &mut Context<Desktop>) + 'static,
) {
    let Some(session) = cx.try_global::<terminal::SessionClient>() else {
        return;
    };
    let api = session.0.clone();

    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?
                    .block_on(job(api))
            })
            .await;
        let _ = this.update(cx, |t, cx| {
            if t.connection.signed && t.profile == profile {
                done(t, result, cx);
                cx.notify()
            }
        });
    })
    .detach()
}
impl Desktop {
    pub(super) fn board_page(
        &mut self,
        id: &str,
        p: Palette,
        compact: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.launch_picker(p, w, cx);
        match id {
            "V013" => self.kanban_page(p, compact, cx),
            "V014" => self.global_board(p, compact, cx),
            "V021" => self.notes_page(p, w, cx),
            "V020" => self.personal_doc(p, w, cx),
            "AV015" => self.team_notes(p, w, cx),
            _ => unreachable!(),
        }
    }
}
impl Desktop {
    fn choose(
        &mut self,
        title: &str,
        actions: Vec<String>,
        content: Option<gpui::AnyView>,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) {
        use ui::overlay::{Kind, Options, Outcome, Overlay};
        let options = Options {
            kind: if content.is_none() && actions.len() > 4 {
                Kind::Palette
            } else {
                Kind::Dialog
            },
            title: title.into(),
            description: String::new(),
            content,
            actions,
        };
        let overlay = cx.new(|cx| Overlay::open(options, p, w, cx));
        cx.subscribe_in(&overlay, w, move |t, _, evt, w, cx| {
            t.commands = None;
            if let Outcome::Chosen(i) = evt {
                pick(t, *i, w, cx)
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
        cx.notify()
    }
}
