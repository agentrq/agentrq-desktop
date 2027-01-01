// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One process per profile directory. The lock fences stale socket cleanup.
use super::Events;
use interprocess::local_socket::{ListenerOptions, Name, prelude::*};
use std::{
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const RELAUNCH: &str = "relaunch";

/// Have the process started next wait for this one to end, where it would
/// otherwise hand over to it and exit, leaving no app after an update.
pub(crate) fn relaunching(dir: &Path) -> io::Result<()> {
    fs::write(dir.join(RELAUNCH), [])
}

fn hashed(dir: &Path) -> String {
    let mut hash = DefaultHasher::new();
    dir.hash(&mut hash);
    format!("agentrq-native-{:x}.sock", hash.finish())
}

/// A socket file in the app's own folder, which only this user can enter. A
/// named one is Linux's abstract namespace, open to every account.
#[cfg(unix)]
fn address(dir: &Path) -> io::Result<Name<'static>> {
    use interprocess::local_socket::GenericFilePath;
    let mut path = dir.join("instance.sock");
    // A socket's path is short: about 100 bytes.
    if path.as_os_str().len() > 100 {
        path = std::env::var_os("XDG_RUNTIME_DIR")
            .map_or_else(std::env::temp_dir, Into::into)
            .join(hashed(dir));
    }
    path.to_fs_name::<GenericFilePath>()
}
/// A named pipe: by default only its owner writes to it.
#[cfg(not(unix))]
fn address(dir: &Path) -> io::Result<Name<'static>> {
    use interprocess::local_socket::GenericNamespaced;
    hashed(dir).to_ns_name::<GenericNamespaced>()
}

/// Claim the profile lock or forward this launch to the running instance.
///
/// # Errors
/// Returns directory, lock, address or forwarding errors, including timeouts.
pub fn primary(dir: &Path, url: Option<&str>, events: Events) -> io::Result<bool> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("instance.lock"))?;
    let name = address(dir)?;
    let wait = fs::remove_file(dir.join(RELAUNCH)).is_ok();
    let until = Instant::now() + Duration::from_secs(10);
    let mut locked = lock.try_lock();
    while wait && matches!(locked, Err(fs::TryLockError::WouldBlock)) && Instant::now() < until {
        thread::sleep(Duration::from_millis(20));
        locked = lock.try_lock();
    }
    match locked {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            for _ in 0..50 {
                if let Ok(mut socket) = LocalSocketStream::connect(name.clone()) {
                    socket.write_all(format!("{}\n", url.unwrap_or("")).as_bytes())?;
                    return Ok(false);
                }
                thread::sleep(Duration::from_millis(20));
            }
            return Err(io::ErrorKind::TimedOut.into());
        }
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    // Somebody else holding the address costs the forwarding, not the app.
    let listener = ListenerOptions::new()
        .name(name)
        .try_overwrite(true)
        .create_sync()
        .inspect_err(|e| eprintln!("[instance] cannot listen for later launches: {e}"));
    if let Some(link) = url {
        events.open(link)
    }
    thread::spawn(move || {
        let _lock = lock;
        let Ok(listener) = listener else {
            loop {
                thread::park()
            }
        };
        for stream in listener.incoming().flatten() {
            let events = events.clone();
            thread::spawn(move || {
                // Ignore incomplete, oversized and malformed launches. Never log a deep link.
                if let Ok(data) = read_launch(stream, Duration::from_secs(5)) {
                    if data.is_empty() {
                        events.reopen()
                    } else {
                        events.open(&data)
                    }
                }
            });
        }
    });
    Ok(true)
}

// A nonblocking pipe read can return zero while the writer is still
// connected. Peek first and only read bytes known to be queued.
#[cfg(windows)]
fn read_available(stream: &mut LocalSocketStream, buf: &mut [u8]) -> io::Result<usize> {
    use std::{
        os::windows::io::{AsHandle, AsRawHandle, RawHandle},
        ptr::null_mut,
    };

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(
            pipe: RawHandle,
            buffer: *mut std::ffi::c_void,
            size: u32,
            read: *mut u32,
            available: *mut u32,
            remaining: *mut u32,
        ) -> i32;
    }

    let LocalSocketStream::NamedPipe(pipe) = stream;
    let mut available = 0;
    // SAFETY: the pipe stays open for the call. Only the byte count is requested.
    let ok = unsafe {
        PeekNamedPipe(
            pipe.as_handle().as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut available,
            null_mut(),
        )
    };
    if ok == 0 {
        let err = io::Error::last_os_error();
        return if err.kind() == io::ErrorKind::BrokenPipe {
            Ok(0)
        } else {
            Err(err)
        };
    }
    if available == 0 {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    // This worker is the only reader, so the bytes cannot be consumed elsewhere.
    let count = buf.len().min(available as usize);
    stream.read(&mut buf[..count])
}

fn read_launch(mut stream: LocalSocketStream, timeout: Duration) -> io::Result<String> {
    // On macOS setting a receive timeout can fail after the sender closes,
    // even though the socket still holds the entire link.
    #[cfg(unix)]
    stream.set_nonblocking(true)?;
    let until = Instant::now() + timeout;
    // Current senders append a newline. Older senders just close.
    const MAX_LINK: usize = 8192;
    let mut data = [0; MAX_LINK + 2]; // optional newline plus one excess byte
    let mut len = 0;
    loop {
        #[cfg(unix)]
        let result = stream.read(&mut data[len..]);
        #[cfg(windows)]
        let result = read_available(&mut stream, &mut data[len..]);
        match result {
            Ok(n) => {
                len += n;
                let bytes = &data[..len];
                let link = bytes.strip_suffix(b"\n").unwrap_or(bytes);
                if link.len() > MAX_LINK {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                if n == 0 {
                    return String::from_utf8(link.to_vec())
                        .map_err(|_| io::ErrorKind::InvalidData.into());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                thread::sleep(left.min(Duration::from_millis(10)));
            }
            Err(e) => return Err(e),
        }
    }
}

#[test]
fn a_launch_is_read_after_its_sender_left_and_when_it_writes_late() {
    let dir = tempfile::tempdir().unwrap();
    let name = address(dir.path()).unwrap();
    let listener = ListenerOptions::new()
        .name(name.clone())
        .create_sync()
        .unwrap();
    let mut peer = LocalSocketStream::connect(name.clone()).unwrap();
    peer.write_all(b"agentrq://tasks/a\n").unwrap();
    drop(peer);
    let stream = listener.accept().unwrap();
    assert_eq!(
        read_launch(stream, Duration::from_secs(3)).unwrap(),
        "agentrq://tasks/a"
    );

    let mut peer = LocalSocketStream::connect(name).unwrap();
    let stream = listener.accept().unwrap();
    let worker = thread::spawn(move || read_launch(stream, Duration::from_secs(3)));
    thread::sleep(Duration::from_millis(200));
    peer.write_all(b"agentrq://tasks/").unwrap();
    thread::sleep(Duration::from_millis(50));
    peer.write_all(b"b\n").unwrap();
    drop(peer);
    assert_eq!(worker.join().unwrap().unwrap(), "agentrq://tasks/b");
}

#[cfg(test)]
fn launch_pair() -> (LocalSocketStream, LocalSocketStream) {
    let dir = tempfile::tempdir().unwrap();
    let name = address(dir.path()).unwrap();
    let listener = ListenerOptions::new()
        .name(name.clone())
        .create_sync()
        .unwrap();
    let peer = LocalSocketStream::connect(name).unwrap();
    let stream = listener.accept().unwrap();
    (peer, stream)
}

#[test]
fn reads_a_link_from_an_older_sender_without_a_newline() {
    let (mut peer, stream) = launch_pair();
    peer.write_all(b"agentrq://tasks/a").unwrap();
    drop(peer);
    assert_eq!(
        read_launch(stream, Duration::from_secs(3)).unwrap(),
        "agentrq://tasks/a"
    );
}

#[test]
fn closing_without_writing_forwards_an_empty_launch() {
    let (peer, stream) = launch_pair();
    drop(peer);
    assert_eq!(read_launch(stream, Duration::from_secs(3)).unwrap(), "");
}

#[test]
fn accepts_at_most_8192_bytes_of_utf8() {
    for (bytes, valid) in [
        (vec![b'a'; 8192], true),
        (format!("{}\n", "a".repeat(8192)).into_bytes(), true),
        (vec![b'a'; 8193], false),
        (format!("{}\n", "a".repeat(8193)).into_bytes(), false),
        (vec![0xff], false),
    ] {
        let (mut peer, stream) = launch_pair();
        let writer = thread::spawn(move || peer.write_all(&bytes).unwrap());
        let result = read_launch(stream, Duration::from_secs(3));
        writer.join().unwrap();
        if valid {
            assert_eq!(result.unwrap(), "a".repeat(8192));
        } else {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }
}

#[test]
fn an_empty_line_does_not_reopen_the_window_before_close() {
    let (mut peer, stream) = launch_pair();
    peer.write_all(b"\n").unwrap();
    let result = read_launch(stream, Duration::from_millis(50));
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
}

#[test]
fn an_idle_forwarder_times_out_without_reopening_the_window() {
    let (peer, stream) = launch_pair();
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        tx.send(read_launch(stream, Duration::from_millis(50)))
            .unwrap();
    });
    let result = rx.recv_timeout(Duration::from_secs(3));
    drop(peer);
    worker.join().unwrap();
    assert_eq!(result.unwrap().unwrap_err().kind(), io::ErrorKind::TimedOut);
}

#[cfg(all(test, unix))]
#[test]
fn only_this_user_reaches_the_running_app() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    // A socket left by an app that was killed is replaced.
    drop(std::os::unix::net::UnixListener::bind(root.path().join("instance.sock")).unwrap());
    let (tx, mut rx) = super::channel();
    assert!(primary(root.path(), None, tx.clone()).unwrap());
    assert!(!primary(root.path(), Some("agentrq://tasks/a"), tx).unwrap());
    let until = Instant::now() + Duration::from_secs(5);
    while rx.drain().next() != Some(super::Event::Navigate("/tasks/a".into())) {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(10));
    }
    let mode = fs::metadata(root.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert!(root.path().join("instance.sock").exists());
}

#[cfg(all(test, unix))]
#[test]
fn a_long_profile_path_and_a_taken_address_still_start() {
    let root = tempfile::tempdir().unwrap();
    // Too long for a socket's own path.
    let deep = root.path().join("x".repeat(100));
    let (tx, _rx) = super::channel();
    assert!(primary(&deep, None, tx.clone()).unwrap());
    assert!(!primary(&deep, None, tx.clone()).unwrap());
    assert!(!deep.join("instance.sock").exists());
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, Into::into);
    fs::remove_file(runtime.join(hashed(&deep))).unwrap();

    let taken = root.path().join("taken");
    fs::create_dir_all(taken.join("instance.sock/file")).unwrap();
    assert!(primary(&taken, None, tx).unwrap());
}

#[test]
fn a_relaunch_after_an_update_waits_for_the_old_app() {
    let root = tempfile::tempdir().unwrap();
    let old = File::create(root.path().join("instance.lock")).unwrap();
    old.try_lock().unwrap();
    relaunching(root.path()).unwrap();
    let quit = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        drop(old);
    });
    let (tx, _rx) = super::channel();
    assert!(primary(root.path(), None, tx).unwrap());
    quit.join().unwrap();
    assert!(!root.path().join(RELAUNCH).exists());
}

#[test]
fn forward_second_launch() {
    let root = std::env::temp_dir().join(format!("rq-launch-{}", std::process::id()));
    let (tx, mut rx) = super::channel();
    assert!(primary(&root, Some("agentrq://tasks/a"), tx.clone()).unwrap());
    assert!(!primary(&root, Some("agentrq-tauri://tasks/b"), tx).unwrap());
    let mut seen = Vec::new();
    for _ in 0..100 {
        seen.extend(rx.drain());
        if seen.len() == 2 {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        seen,
        [
            super::Event::Navigate("/tasks/a".into()),
            super::Event::Navigate("/tasks/b".into())
        ]
    );
}

#[test]
fn twenty_consecutive_launches_each_deliver_their_link_once() {
    let root = tempfile::tempdir().unwrap();
    let (tx, mut rx) = super::channel();
    assert!(primary(root.path(), None, tx.clone()).unwrap());
    let expected: Vec<_> = (0..20).map(|i| format!("/tasks/{i:02}")).collect();
    for path in &expected {
        assert!(!primary(root.path(), Some(&format!("agentrq:/{path}")), tx.clone()).unwrap());
    }
    let until = Instant::now() + Duration::from_secs(5);
    let mut seen = Vec::new();
    while seen.len() < expected.len() && Instant::now() < until {
        thread::sleep(Duration::from_millis(10));
        for event in rx.drain() {
            let super::Event::Navigate(path) = event else {
                panic!("unexpected event {event:?}")
            };
            seen.push(path);
        }
    }
    seen.sort();
    assert_eq!(seen, expected);
}
