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

// Poll, so an idle second instance cannot park this thread forever. A receive
// timeout will not do: named pipes have none, and macOS refuses to set one once
// the sender has hung up, with its link still unread.
fn read_launch(stream: LocalSocketStream, timeout: Duration) -> io::Result<String> {
    stream.set_nonblocking(true)?;
    let until = Instant::now() + timeout;
    let mut input = stream.take(8193);
    let mut data = Vec::new();
    loop {
        match input.read_to_end(&mut data) {
            Ok(_) if data.len() > 8192 => return Err(io::ErrorKind::InvalidData.into()),
            // An empty named pipe looks like a closed one, so there only the
            // line's end says that the launch is complete.
            Ok(_) if !cfg!(windows) || data.ends_with(b"\n") => {
                if data.ends_with(b"\n") {
                    data.pop();
                }
                return String::from_utf8(data).map_err(|_| io::ErrorKind::InvalidData.into());
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }
        if Instant::now() >= until {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(10));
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
    thread::sleep(Duration::from_millis(50));
    peer.write_all(b"agentrq://tasks/b\n").unwrap();
    drop(peer);
    assert_eq!(worker.join().unwrap().unwrap(), "agentrq://tasks/b");
}

#[test]
fn an_idle_forwarder_times_out_without_reopening_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let name = address(dir.path()).unwrap();
    let listener = ListenerOptions::new()
        .name(name.clone())
        .create_sync()
        .unwrap();
    let peer = LocalSocketStream::connect(name).unwrap();
    let stream = listener.accept().unwrap();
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
    assert!(!primary(&root, Some("agentrq://tasks/b"), tx).unwrap());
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
