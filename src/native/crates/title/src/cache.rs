// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Only fixed public artifact URLs are fetched. No task content reaches this module.
use super::{Event, Sender};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const REV: &str = "16f26547cf5632c44b71d32408c05424b9232bf1"; // v3
const FILES: [(&str, u64, &str); 3] = [
    (
        "tokenizer.json",
        1695816,
        "8e43849dafae87f20da0df1532fe27592353fed4f5350ff754b4f61c0881bc70",
    ),
    (
        "onnx/model_q4.onnx",
        245384,
        "113010c0640e84df1805f5149f27120ca19ee081f86b37664924298970a636d5",
    ),
    (
        "onnx/model_q4.onnx_data",
        201259104,
        "de6758b5135e9bdad247a6f9160b786fec8b2cd2cf399d17958ccc8961668a0c",
    ),
];

pub fn prepare(app: &str, events: &Sender<Event>) -> Result<PathBuf> {
    let dir = dirs::cache_dir()
        .ok_or("No cache directory available.")?
        .join(app)
        .join("titles")
        .join(REV);
    fs::create_dir_all(dir.join("onnx"))?;
    let lock = File::create(dir.join("download.lock"))?;
    lock.lock()?;
    let mut done = 0;
    let total: u64 = FILES.iter().map(|f| f.1).sum();
    let mut last = None;
    for (name, len, hash) in FILES {
        let path = dir.join(name);
        if !valid(&path, len, hash) {
            let _ = events.try_send(Event::Downloading((done * 100 / total) as u8));
            let response = reqwest::blocking::Client::builder()
                .https_only(true)
                .connect_timeout(Duration::from_secs(20))
                .timeout(Duration::from_secs(600))
                .build()?
                .get(format!(
                    "https://huggingface.co/agentrq/task-title-350m-ONNX/resolve/{REV}/{name}"
                ))
                .send()?
                .error_for_status()?;
            install(&path, response, len, hash, |n| {
                let percent = ((done + n) * 100 / total) as u8;
                if last != Some(percent) {
                    last = Some(percent);
                    let _ = events.try_send(Event::Downloading(percent));
                }
            })?;
        }
        done += len;
    }
    Ok(dir)
}

fn valid(path: &Path, len: u64, hash: &str) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    file.metadata().is_ok_and(|m| m.len() == len)
        && copy_verified(file, io::sink(), len, hash, |_| {}).is_ok()
}

fn install(
    path: &Path,
    reader: impl Read,
    len: u64,
    hash: &str,
    progress: impl FnMut(u64),
) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    copy_verified(reader, &mut tmp, len, hash, progress)?;
    tmp.persist(path)?;
    Ok(())
}

fn copy_verified(
    mut reader: impl Read,
    mut writer: impl Write,
    len: u64,
    hash: &str,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let mut data = [0u8; 65536];
    let mut size = 0;
    let mut digest = Sha256::new();
    loop {
        let n = reader.read(&mut data)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > len {
            return Err("Unexpected title model size.".into());
        }
        digest.update(&data[..n]);
        writer.write_all(&data[..n])?;
        progress(size);
    }
    use std::fmt::Write as _;
    let mut hex = String::new();
    for byte in digest.finalize() {
        write!(hex, "{byte:02x}")?;
    }
    if size != len || hex != hash {
        return Err("Incomplete or damaged title model. Please try again.".into());
    }

    Ok(())
}

/// ORT 1.22 accepts only eleven GroupQueryAttention inputs. The v3 export
/// has an empty twelfth one. Re-tag only that final empty protobuf string
/// as NodeProto.doc_string (field 6) so message lengths and weights stay
/// unchanged. Require a known digest on the result as well as the download.
#[cfg(any(test, all(target_os = "macos", target_arch = "x86_64")))]
pub fn intel_graph(path: &Path) -> Result<tempfile::NamedTempFile> {
    let mut graph = fs::read(path)?;
    omit_unused_input(&mut graph);
    let mut tmp = tempfile::Builder::new()
        .suffix(".onnx")
        .tempfile_in(path.parent().unwrap())?;
    copy_verified(
        &graph[..],
        &mut tmp,
        FILES[1].1,
        "dc48f0fb401da32d6ad177396de1b65ef4f26610a4899df39e65bae4a6c3a78d",
        |_| {},
    )?;
    Ok(tmp)
}

#[cfg(any(test, all(target_os = "macos", target_arch = "x86_64")))]
fn omit_unused_input(mut graph: &mut [u8]) {
    const LAST_INPUTS: &[u8] = b"sin_cache\x0a\0\x0a\0\x0a\0\x12";
    while let Some(i) = graph
        .windows(LAST_INPUTS.len())
        .position(|s| s == LAST_INPUTS)
    {
        let end = i + LAST_INPUTS.len();
        graph[end - 3] = 0x32;
        graph = &mut graph[end..];
    }
}

#[test]
fn only_the_trailing_empty_attention_input_changes() {
    let mut graph = *b"sin_cache\n\0\n\0\n\0\x12sin_cache\n\0\n\0\x12";
    omit_unused_input(&mut graph);
    assert_eq!(&graph, b"sin_cache\n\0\n\0\x32\0\x12sin_cache\n\0\n\0\x12");
}

#[test]
fn failed_or_corrupt_download_never_installed_and_retry_replaces_bad_cache() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model");
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    struct Interrupted;
    impl Read for Interrupted {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("connection lost"))
        }
    }
    assert!(install(&path, Interrupted, 3, hash, |_| {}).is_err());
    for bytes in ["ab", "bad", "abcd"] {
        assert!(install(&path, bytes.as_bytes(), 3, hash, |_| {}).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
    fs::write(&path, b"bad").unwrap();
    assert!(!valid(&path, 3, hash));
    let mut seen = 0;
    install(&path, &b"abc"[..], 3, hash, |n| seen = n).unwrap();
    assert_eq!(seen, 3);
    assert!(valid(&path, 3, hash));
}
