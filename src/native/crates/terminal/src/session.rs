// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The socket and parser share one worker. A slow renderer can skip frames,
//! but never drops bytes or queues a redraw for every packet.
use std::{
    io::ErrorKind,
    net::TcpStream,
    num::NonZeroU16,
    sync::mpsc,
    time::{Duration, Instant},
};
use tungstenite::{Error, Message, stream::MaybeTlsStream};

/// Connection state of the last published frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// No socket or local demo.
    Offline,
    /// Waiting for the first ticket and handshake.
    Connecting,
    /// Accepting input.
    Live,
    /// Retrying with a fresh ticket.
    Reconnecting,
    /// The session ended and will not reconnect.
    Ended,
}

pub(crate) enum Command {
    End,
    Input(String),
    Size(u16, u16),
    Scroll(i32),
    Offset(usize),
    Feed(Vec<u8>),
}
pub(crate) struct Snapshot {
    pub cells: Vec<Vec<vt100::Cell>>,
    pub wrapped: Vec<bool>,
    pub cursor: Option<(u16, u16)>,
    pub viewers: String,
    pub auth: bool,
    pub history: usize,
    pub offset: usize,
    pub paste: bool,
    pub application: bool,
    pub status: Status,
}
impl Snapshot {
    pub fn capture(parser: &vt100::Parser, status: Status) -> Self {
        let s = parser.screen();
        let (rows, cols) = s.size();
        Self {
            cells: (0..rows.get())
                .map(|r| {
                    (0..cols.get())
                        .map(|c| {
                            s.cell(r, c)
                                .expect("cell within visible screen dimensions")
                                .clone()
                        })
                        .collect()
                })
                .collect(),
            wrapped: (0..rows.get()).map(|r| s.row_wrapped(r)).collect(),
            cursor: (!s.hide_cursor() && s.scrollback() == 0).then(|| s.cursor_position()),
            viewers: String::new(),
            auth: false,
            history: s.scrollback_len(),
            offset: s.scrollback(),
            paste: s.bracketed_paste(),
            application: s.application_cursor(),
            status,
        }
    }
}
pub(crate) fn parser() -> vt100::Parser {
    const ROWS: NonZeroU16 = NonZeroU16::new(24).expect("nonzero default rows");
    const COLS: NonZeroU16 = NonZeroU16::new(80).expect("nonzero default columns");
    vt100::Parser::new(ROWS, COLS, 5000)
}
fn packet(kind: u8, data: &[u8]) -> Message {
    let mut bytes = Vec::with_capacity(9 + data.len());
    bytes.resize(9, 0);
    bytes[0] = kind;
    bytes.extend_from_slice(data);
    Message::Binary(bytes.into())
}
fn resize(p: &vt100::Parser) -> Message {
    let (rows, cols) = p.screen().size();
    packet(3, format!(r#"{{"cols":{cols},"rows":{rows}}}"#).as_bytes())
}
fn receive(p: &mut vt100::Parser, data: &[u8]) -> bool {
    if let Some(payload) = data.get(9..) {
        match data[0] {
            5 => {
                let (r, c) = p.screen().size();
                *p = vt100::Parser::new(r, c, 5000);
                p.process(payload)
            }
            2 => p.process(payload),
            4 => return true,
            _ => {}
        }
    }
    false
}
fn backoff(n: u32) -> Duration {
    Duration::from_millis((500 << n.min(5)).min(15000))
}
#[derive(Default)]
struct Notices {
    viewers: String,
    tail: Vec<u8>,
    auth: bool,
}
impl Notices {
    fn receive(&mut self, data: &[u8]) {
        let Some(payload) = data.get(9..) else { return };
        match data[0] {
            0 => {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(payload)
                    && v["op"] == "presence"
                {
                    let body = &v["body"];
                    let me = body["you"].as_u64().unwrap_or(0) as usize;
                    self.viewers = body["viewers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .filter(|(i, _)| *i != me)
                        .filter_map(|(_, v)| v.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                }
            }
            2 | 5 if !self.auth => {
                self.tail.extend_from_slice(payload);
                let text = String::from_utf8_lossy(&self.tail);
                self.auth = text.contains("[auth] Authentication failed")
                    || text.contains("[auth] The agent requires authentication");
                self.tail.drain(..self.tail.len().saturating_sub(64));
            }
            _ => {}
        }
    }
}
#[test]
fn presence_and_split_notices() {
    let mut n = Notices::default();
    n.receive(
        &packet(
            0,
            br#"{"op":"presence","body":{"you":1,"viewers":["Alex","Me","Jo"]}}"#,
        )
        .into_data(),
    );
    assert_eq!(n.viewers, "Alex, Jo");
    n.receive(&packet(2, b"[auth] The agent requires ").into_data());
    assert!(!n.auth);
    n.receive(&packet(2, b"authentication").into_data());
    assert!(n.auth);
}
/// How long a server may take over a connection and each step of its
/// handshake. Without it one that never answers holds the worker for good.
const HANDSHAKE: Duration = if cfg!(test) {
    Duration::from_millis(500)
} else {
    Duration::from_secs(15)
};
type Socket = tungstenite::WebSocket<MaybeTlsStream<TcpStream>>;
// Every handshake failure takes the same retry path. Never log the URL
// or HTTP error body here, as they may include a one-use ticket.
fn connect(url: &str) -> Option<Socket> {
    let addresses = url::Url::parse(url).ok()?.socket_addrs(|| None).ok()?;
    let tcp = addresses
        .iter()
        .find_map(|address| TcpStream::connect_timeout(address, HANDSHAKE).ok())?;
    tcp.set_nodelay(true).ok()?;
    tcp.set_read_timeout(Some(HANDSHAKE)).ok()?;
    tcp.set_write_timeout(Some(HANDSHAKE)).ok()?;
    let (ws, _) = tungstenite::client_tls(url, tcp).ok()?;
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::NativeTls(s) => s.get_ref(),
        _ => return None,
    };
    tcp.set_read_timeout(Some(Duration::from_millis(10))).ok()?;
    tcp.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    Some(ws)
}
pub(crate) type Ticket = Box<dyn FnMut() -> Option<String> + Send>;
pub(crate) fn start(
    mut p: vt100::Parser,
    mut status: Status,
    mut url: Option<Ticket>,
) -> (mpsc::Sender<Command>, tokio::sync::mpsc::Receiver<Snapshot>) {
    let (tx, rx) = mpsc::channel();
    let (frames, view) = tokio::sync::mpsc::channel(1);
    std::thread::spawn(move || {
        let mut next = Instant::now();
        let mut publish = next;
        let mut dirty = true;
        let mut notices = Notices::default();
        let mut attempt = 0;
        let mut pending = None;
        let mut socket: Option<Socket> = None;
        // A pending resize or stop callback may still own a command sender
        // after the window has dropped its only frame receiver.
        while !frames.is_closed() {
            if dirty && Instant::now() >= publish {
                // A full queue means the previous grid is still waiting. Keep
                // parsing bytes and capture only when the renderer has room.
                if let Ok(slot) = frames.try_reserve() {
                    let mut frame = Snapshot::capture(&p, status);
                    frame.viewers = notices.viewers.clone();
                    frame.auth = notices.auth;
                    slot.send(frame);
                    dirty = false;
                }
                publish = Instant::now() + Duration::from_millis(16);
            }
            let wait = if socket.is_some() {
                Duration::ZERO
            } else {
                Duration::from_millis(if dirty { 8 } else { 100 })
            };
            match rx.recv_timeout(wait) {
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
                Ok(command) => {
                    dirty = true;
                    match command {
                        Command::Size(r, c) => {
                            if let (Some(r), Some(c)) = (NonZeroU16::new(r), NonZeroU16::new(c)) {
                                p.set_size(r, c);
                                pending = Some(Instant::now() + Duration::from_millis(150));
                            }
                        }
                        Command::Offset(y) => p.screen_mut().set_scrollback(y),
                        Command::Scroll(n) => {
                            let y = p.screen().scrollback().saturating_add_signed(n as isize);
                            p.screen_mut().set_scrollback(y)
                        }
                        Command::End => {
                            socket = None;
                            url = None;
                            status = Status::Ended;
                        }
                        Command::Feed(data) => p.process(&data),
                        Command::Input(s) => {
                            p.screen_mut().set_scrollback(0);
                            if let Some(ws) = socket.as_mut() {
                                if ws.send(packet(1, s.as_bytes())).is_err() {
                                    socket = None;
                                    status = Status::Reconnecting
                                }
                            } else if url.is_none() && status == Status::Live {
                                p.process(s.replace('\r', "\r\n").as_bytes())
                            }
                        }
                    }
                }
            }
            if let Some(ws) = socket.as_mut() {
                let send_size = pending.is_some_and(|when| Instant::now() >= when);
                if send_size {
                    pending = None;
                }
                match (if send_size {
                    ws.send(resize(&p))
                } else {
                    Ok(())
                })
                .and_then(|_| ws.read())
                {
                    Ok(Message::Binary(data)) => {
                        dirty = true;
                        notices.receive(&data);
                        if receive(&mut p, &data) {
                            status = Status::Ended;
                            socket = None;
                            url = None;
                        }
                    }
                    Err(Error::Io(e))
                        if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {}
                    Ok(Message::Close(_)) | Err(_) => {
                        socket = None;
                        status = Status::Reconnecting;
                        dirty = true;
                        next = Instant::now() + backoff(attempt);
                        attempt += 1;
                    }
                    _ => {}
                }
            } else if let Some(ticket) = url.as_mut().filter(|_| Instant::now() >= next) {
                socket = ticket().and_then(|u| {
                    let mut ws = connect(&u)?;
                    ws.send(resize(&p)).ok()?;
                    Some(ws)
                });
                dirty = true;
                if socket.is_some() {
                    notices.viewers.clear();
                    status = Status::Live;
                    attempt = 0;
                    pending = None
                } else {
                    status = Status::Reconnecting;
                    next = Instant::now() + backoff(attempt);
                    attempt += 1;
                }
            }
        }
    });
    (tx, view)
}

#[test]
fn wire() {
    let mut p = parser();
    assert_eq!(resize(&p).into_data()[9..], *br#"{"cols":80,"rows":24}"#);
    assert_eq!(&packet(1, b"x").into_data()[..], b"\x01\0\0\0\0\0\0\0\0x");
    for (kind, value) in [(2, "old"), (5, "new"), (2, "!"), (90, "ignored")] {
        assert!(!receive(
            &mut p,
            &packet(kind, value.as_bytes()).into_data()
        ));
    }
    assert_eq!(p.screen().contents(), "new!");
    assert!(!receive(&mut p, &[4]));
    assert!(receive(&mut p, &packet(4, b"").into_data()));
    assert_eq!(backoff(22).as_secs(), 15);
}
#[tokio::test]
async fn dropping_the_view_releases_the_worker_with_a_sender_still_alive() {
    let (commands, frames) = start(parser(), Status::Offline, None);
    drop(frames);
    tokio::time::timeout(Duration::from_secs(2), async {
        while commands.send(Command::Scroll(0)).is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("worker still owns the command receiver");
}

#[tokio::test]
async fn socket_reconnect() {
    use std::net::TcpListener;
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        for n in 0..2 {
            let mut ws = tungstenite::accept(server.accept().unwrap().0).unwrap();
            assert_eq!(ws.read().unwrap(), resize(&parser()));
            if n == 0 {
                ws.close(None).unwrap();
                continue;
            }
            ws.send(packet(5, b"ready")).unwrap();
            assert_eq!(ws.read().unwrap(), packet(1, b"x"));
            ws.send(packet(4, b"")).unwrap();
        }
    });
    let (tx, mut rx) = start(
        parser(),
        Status::Connecting,
        Some(Box::new(move || Some(format!("ws://{addr}")))),
    );
    loop {
        let f = tokio::time::timeout(Duration::from_secs(4), rx.recv())
            .await
            .unwrap()
            .unwrap();
        if f.status == Status::Ended {
            break;
        }
        if f.cells[0][0].contents() == "r" {
            tx.send(Command::Input("x".into())).unwrap();
        }
    }
    handle.join().unwrap();
}
#[tokio::test]
async fn a_server_that_never_answers_is_given_up_on() {
    // The kernel accepts the connection and nothing ever reads it.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let (_tx, mut rx) = start(
        parser(),
        Status::Connecting,
        Some(Box::new(move || Some(format!("ws://{addr}")))),
    );
    let until = Instant::now() + Duration::from_secs(5);
    while tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap()
        .status
        != Status::Reconnecting
    {
        assert!(Instant::now() < until);
    }
}
