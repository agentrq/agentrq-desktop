// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One process per profile directory. The lock fences stale socket cleanup.
use super::Events;
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, prelude::*};
use std::{
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    path::Path,
    thread,
    time::Duration,
};

pub fn primary(dir: &Path, url: Option<&str>, events: Events) -> io::Result<bool> {
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("instance.lock"))?;
    let mut hash = DefaultHasher::new();
    dir.hash(&mut hash);
    let address = format!("agentrq-native-{:x}.sock", hash.finish());
    let name = address.as_str().to_ns_name::<GenericNamespaced>()?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            for _ in 0..50 {
                if let Ok(mut socket) = LocalSocketStream::connect(name.clone()) {
                    socket.write_all(url.unwrap_or("").as_bytes())?;
                    return Ok(false);
                }
                thread::sleep(Duration::from_millis(20));
            }
            return Err(io::ErrorKind::TimedOut.into());
        }
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    let listener = ListenerOptions::new()
        .name(name)
        .try_overwrite(true)
        .create_sync()?;
    if let Some(link) = url {
        events.open(link)
    }
    thread::spawn(move || {
        let _lock = lock;
        for stream in listener.incoming().flatten() {
            let events = events.clone();
            thread::spawn(move || {
                let mut data = String::new();
                if stream.take(8193).read_to_string(&mut data).is_ok() && data.len() <= 8192 {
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
