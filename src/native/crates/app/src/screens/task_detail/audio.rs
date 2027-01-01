// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The attachment is resolved by the signed-in client. Neither the decoder
//! nor the device is opened until the user requests playback.
use super::*;
use gpui::*;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::{io::Cursor, rc::Rc, time::Duration};
use ui::{rows::button, scale::px};

pub(super) fn attach(view: &mut content::View, key: &Key, m: &Message, cx: &Context<Desktop>) {
    let files: Vec<_> = m
        .files
        .iter()
        .map(|f| (f.filename.clone(), f.id.clone()))
        .collect();
    let posters = files.clone();
    let owner = key.clone();
    let desktop = cx.weak_entity();
    view.poster = Some(Rc::new(move |name| {
        let id = &posters.iter().find(|(filename, _)| filename == name)?.1;
        Some(
            Poster {
                key: owner.clone(),
                id: id.clone(),
                desktop: desktop.clone(),
            }
            .into_any_element(),
        )
    }));
    let send = view.send.clone();
    let weak = cx.weak_entity();
    let key = key.clone();
    view.audio = Some(Rc::new(move |name, p| {
        let id = &files.iter().find(|(filename, _)| filename == name)?.1;
        Some(
            Clip {
                key: key.clone(),
                id: id.clone(),
                desktop: weak.clone(),
                send: send.clone(),
                filename: name.to_owned(),
                p,
            }
            .into_any_element(),
        )
    }));
}
#[derive(IntoElement)]
struct Poster {
    key: Key,
    id: String,
    desktop: WeakEntity<Desktop>,
}
struct Frame(Option<std::sync::Arc<RenderImage>>);
impl Render for Frame {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .children(self.0.clone().map(|image| img(image).max_w_full()))
    }
}
impl RenderOnce for Poster {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        w.use_keyed_state(
            format!("poster-{}-{}-{}", self.key.space, self.key.id, self.id),
            cx,
            |_, cx: &mut Context<Frame>| {
                cx.spawn(async move |this, cx| {
                    let (send, rx) = async_channel::bounded(1);
                    let _ = self.desktop.update(cx, |d, _| {
                        d.dispatch(Command::CardMedia(self.key, self.id, send))
                    });
                    let Ok(bytes) = rx.recv().await else { return };
                    let image = cx
                        .background_executor()
                        .spawn(async move { ui::rows::poster(&bytes) })
                        .await;
                    let _ = this.update(cx, |frame, cx| {
                        frame.0 = image;
                        cx.notify();
                    });
                })
                .detach();
                Frame(None)
            },
        )
    }
}
#[derive(IntoElement)]
struct Clip {
    send: content::SendAction,
    filename: String,
    key: Key,
    id: String,
    desktop: WeakEntity<Desktop>,
    p: Palette,
}
impl RenderOnce for Clip {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let id = format!("audio-{}-{}-{}", self.key.space, self.key.id, self.id);
        let entity = w.use_keyed_state(id, cx, |_, _| Audio {
            clip: self,
            playing: None,
            loading: false,
            failed: false,
            muted: false,
            volume: 1.,
            duration: Duration::ZERO,
        });
        entity.update(cx, |a, _| a.clip.p = p);
        entity
    }
}
struct Playback {
    player: Player,
    _device: MixerDeviceSink,
    duration: Duration,
}
fn start(bytes: Vec<u8>) -> Option<Playback> {
    let source = Decoder::try_from(Cursor::new(bytes)).ok()?;
    let duration = source.total_duration().unwrap_or_default();
    let device = DeviceSinkBuilder::open_default_sink().ok()?;
    let player = Player::connect_new(device.mixer());
    player.append(source);
    Some(Playback {
        player,
        _device: device,
        duration,
    })
}
struct Audio {
    clip: Clip,
    playing: Option<Playback>,
    duration: Duration,
    muted: bool,
    volume: f32,
    loading: bool,
    failed: bool,
}
fn elapsed(d: Duration) -> String {
    format!("{}:{:02}", d.as_secs() / 60, d.as_secs() % 60)
}
/// Where a key takes the volume, a tenth at a time.
fn volume_key(volume: f32, key: &str) -> Option<f32> {
    Some(
        match key {
            "left" | "down" => volume - 0.1,
            "right" | "up" => volume + 0.1,
            "home" => 0.,
            "end" => 1.,
            _ => return None,
        }
        .clamp(0., 1.),
    )
}
/// A thin bar clicked or dragged along, which says where as a fraction.
fn slider(
    id: &'static str,
    label: &'static str,
    value: String,
    fraction: f32,
    p: Palette,
    set: impl Fn(f32, &mut App) + 'static,
) -> Stateful<Div> {
    let bounds = Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
    let region = bounds.clone();
    let set = Rc::new(move |x: Pixels, cx: &mut App| {
        let b = bounds.get();
        if b.size.width > px(0.) {
            set(((x - b.left()) / b.size.width).clamp(0., 1.), cx)
        }
    });
    let drag = set.clone();
    div()
        .on_children_prepainted(move |children, _, _| {
            if let Some(b) = children.first() {
                region.set(*b)
            }
        })
        .id(id)
        .h(px(28.))
        .min_w_0()
        .flex()
        .items_center()
        .cursor_pointer()
        .role(Role::Slider)
        .aria_label(label)
        .aria_value(value)
        .focusable()
        .tab_stop(true)
        .focus_visible(ui::rows::focus_ring)
        .on_mouse_down(MouseButton::Left, move |e, _, cx| set(e.position.x, cx))
        .on_mouse_move(move |e, _, cx| {
            if e.pressed_button == Some(MouseButton::Left) {
                drag(e.position.x, cx)
            }
        })
        .child(
            div()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(rgb(p.rail))
                .child(
                    div()
                        .w(relative(fraction))
                        .h_full()
                        .rounded_full()
                        .bg(rgb(p.ink)),
                ),
        )
}
fn target(duration: Duration, fraction: f32) -> Duration {
    if !fraction.is_finite() {
        return Duration::ZERO;
    }
    duration.mul_f32(fraction.clamp(0., 1.))
}
impl Audio {
    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        if let Some(ref playback) = self.playing
            && !playback.player.empty()
        {
            if playback.player.is_paused() {
                playback.player.play();
            } else {
                playback.player.pause();
            }
            cx.notify();
            return;
        }
        self.playing = None;
        let key = self.clip.key.clone();
        let id = self.clip.id.clone();
        let (send, rx) = async_channel::bounded(1);
        let _ = self
            .clip
            .desktop
            .update(cx, |d, _| d.dispatch(Command::CardMedia(key, id, send)));
        self.failed = false;
        self.loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let playback = if let Ok(bytes) = rx.recv().await {
                if this.upgrade().is_none() {
                    return;
                }
                cx.background_executor()
                    .spawn(async move { start(bytes) })
                    .await
            } else {
                None
            };
            let active = this
                .update(cx, |a, cx| {
                    a.loading = false;
                    a.failed = playback.is_none();
                    if let Some(ref pb) = playback {
                        pb.player.set_volume(a.level());
                        a.duration = pb.duration;
                    }
                    a.playing = playback;
                    cx.notify();
                    !a.failed
                })
                .unwrap_or(false);
            if !active {
                return;
            }
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if !this
                    .update(cx, |a, cx| {
                        let Some(pb) = &a.playing else { return false };
                        if pb.player.empty() {
                            a.playing = None;
                            cx.notify();
                            return false;
                        }
                        if !pb.player.is_paused() {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn level(&self) -> f32 {
        if self.muted { 0. } else { self.volume }
    }
    /// A new volume is heard at once, so it also ends a mute.
    fn set_volume(&mut self, volume: f32, muted: bool, cx: &mut Context<Self>) {
        self.volume = volume;
        self.muted = muted;
        if let Some(playback) = &self.playing {
            playback.player.set_volume(self.level())
        }
        cx.notify()
    }
    fn seek(&mut self, pos: Duration, cx: &mut Context<Self>) {
        if let Some(playback) = &self.playing {
            let _ = playback.player.try_seek(pos.min(self.duration));
            cx.notify();
        }
    }
}
impl Render for Audio {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.clip.p;
        let player = self.playing.as_ref().map(|pb| &pb.player);
        let at = player.map_or(Duration::ZERO, Player::get_pos);
        let playing = player.is_some_and(|v| !v.is_paused() && !v.empty());
        let progress = if self.duration.is_zero() {
            0.
        } else {
            (at.as_secs_f32() / self.duration.as_secs_f32()).min(1.)
        };
        let clock = format!("{} / {}", elapsed(at), elapsed(self.duration));
        let bar = row()
            .w_full()
            .min_w_0()
            .gap(px(10.))
            .rounded_full()
            .bg(rgb(p.hover))
            .p(px(6.))
            .child(
                button(
                    "toggle",
                    if playing { "Pause" } else { "Play" },
                    p,
                    cx.listener(|a, _, _, cx| a.toggle(cx)),
                )
                .justify_center()
                .size(px(32.))
                .rounded_full()
                .child(icon(
                    if playing {
                        r#"<path stroke-width="4" d="M8 5v14M16 5v14"/>"#
                    } else {
                        r#"<path fill="currentColor" d="M7 4l13 8-13 8z"/>"#
                    },
                    16.,
                    p.ink,
                )),
            )
            .child(text(
                if self.loading {
                    "Loading…".into()
                } else {
                    clock.clone()
                },
                11.,
                16.,
                p.ink,
            ));
        if self.failed {
            let send = self.clip.send.clone();
            let url = format!("attachment:{}", self.clip.filename);
            return bar.child(
                button(
                    "preview",
                    "Open in attachment preview",
                    p,
                    move |_, w, cx| send(content::Action::Media(url.clone()), w, cx),
                )
                .child(text("Open in attachment preview", 11., 16., p.quiet)),
            );
        }
        let seek = cx.weak_entity();
        let position = slider(
            "position",
            "Position",
            clock,
            progress,
            p,
            move |fraction, cx| {
                let _ = seek.update(cx, |a, cx| a.seek(target(a.duration, fraction), cx));
            },
        )
        .flex_1()
        .on_key_down(cx.listener(move |a, e: &KeyDownEvent, _, cx| {
            let pos = match e.keystroke.key.as_str() {
                "left" => at.saturating_sub(Duration::from_secs(5)),
                "right" => at.saturating_add(Duration::from_secs(5)),
                "home" => Duration::ZERO,
                "end" => a.duration,
                _ => return,
            };
            a.seek(pos, cx);
            cx.stop_propagation()
        }));
        let level = self.level();
        let volume = cx.weak_entity();
        let volume = slider(
            "level",
            "Volume",
            format!("{}%", (level * 100.).round()),
            level,
            p,
            move |fraction, cx| {
                let _ = volume.update(cx, |a, cx| a.set_volume(fraction, false, cx));
            },
        )
        .w(px(48.))
        .flex_none()
        .on_key_down(cx.listener(|a, e: &KeyDownEvent, _, cx| {
            let Some(volume) = volume_key(a.level(), &e.keystroke.key) else {
                return;
            };
            a.set_volume(volume, false, cx);
            cx.stop_propagation()
        }));
        bar.child(position)
            .child(
                button(
                    "volume",
                    if self.muted { "Unmute" } else { "Mute" },
                    p,
                    cx.listener(|a, _, _, cx| a.set_volume(a.volume, !a.muted, cx)),
                )
                .size(px(28.))
                .justify_center()
                .child(icon(
                    if self.muted {
                        r#"<path d="M3 9h4l5-5v16l-5-5H3zM16 9l6 6m0-6l-6 6"/>"#
                    } else {
                        r#"<path d="M3 9h4l5-5v16l-5-5H3zM16 8a6 6 0 0 1 0 8M19 5a10 10 0 0 1 0 14"/>"#
                    },
                    16.,
                    p.ink,
                )),
            )
            .child(volume)
    }
}
#[std::prelude::v1::test]
fn playing_time_and_invalid_attachments() {
    let minute = Duration::from_secs(60);
    assert_eq!(elapsed(Duration::from_secs(3725)), "62:05");
    assert_eq!(target(minute, 0.5), Duration::from_secs(30));
    assert_eq!(target(minute, -2.), Duration::ZERO);
    assert_eq!(target(minute, 1.25), minute);
    assert_eq!(target(minute, f32::NAN), Duration::ZERO);
    assert!(start(b"not audio".to_vec()).is_none());
    assert_eq!(volume_key(0.5, "left"), Some(0.4));
    assert_eq!(volume_key(0.95, "up"), Some(1.));
    assert_eq!(volume_key(0.5, "home"), Some(0.));
    assert_eq!(volume_key(0.5, "end"), Some(1.));
    assert_eq!(volume_key(0.5, "a"), None);
}
