// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The only network operation in the voice path. No audio enters this module.
use crate::{Event, Events, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    time::Duration,
};

const URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin";
const SIZE: usize = 147_951_465;
const HASH: &str = "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe";
/// Rounded-up download size shown before consent.
pub const SIZE_MB: usize = SIZE.div_ceil(1_000_000);

/// Location of the shared on-device speech model.
#[derive(Clone)]
pub struct Model(PathBuf);

impl Model {
    /// Locate the model without downloading or creating files.
    ///
    /// # Errors
    /// Fails if the OS provides no cache directory.
    pub fn cached(app: &str) -> Result<Self> {
        Ok(Self(
            dirs::cache_dir()
                .ok_or("No local cache directory available.")?
                .join(app)
                .join("voice")
                .join("ggml-base.bin"),
        ))
    }

    /// Check for a cache file. Its contents are verified before use.
    pub fn installed(&self) -> bool {
        self.0.is_file()
    }

    /// Remove the cached model if present.
    ///
    /// # Errors
    /// Returns filesystem errors other than a missing file.
    pub fn delete(&self) -> Result<()> {
        match fs::remove_file(&self.0) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    // Pass the exact bytes we checked to the decoder, even if the cache changes.
    pub(crate) fn read(&self) -> Result<Vec<u8>> {
        let mut data = Vec::with_capacity(SIZE);
        fs::File::open(&self.0)?
            .take(SIZE as u64 + 1)
            .read_to_end(&mut data)?;
        verify(&data)?;
        Ok(data)
    }

    pub(crate) fn download(&self, tx: &Events) -> Result<Vec<u8>> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                tokio::select! {
                    biased;
                    _ = tx.closed() => Err("Cancelled".into()),
                    result = self.fetch(tx) => result,
                }
            })
    }

    async fn fetch(&self, tx: &Events) -> Result<Vec<u8>> {
        let client = reqwest::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(45))
            .build()?;
        let mut response = client.get(URL).send().await?.error_for_status()?;
        let mut data = Vec::with_capacity(SIZE);
        let mut percent = 0;
        while let Some(chunk) = response.chunk().await? {
            if data.len() + chunk.len() > SIZE {
                return Err("Unexpected voice model size.".into());
            }
            data.extend_from_slice(&chunk);
            let progress = (data.len() * 100 / SIZE) as u8;
            if progress > percent {
                percent = progress;
                tx.try_send(Event::Downloading(percent))?;
            }
        }
        self.install(&data, tx)?;
        Ok(data)
    }

    fn install(&self, data: &[u8], tx: &Events) -> Result<()> {
        verify(data)?;
        let parent = self
            .0
            .parent()
            .ok_or("No local cache directory available.")?;
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(data)?;
        if tx.is_closed() {
            return Err("Cancelled".into());
        }
        file.persist(&self.0)?;
        Ok(())
    }
}

pub(crate) fn digest(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(HASH.len());
    for byte in Sha256::digest(data) {
        write!(hex, "{byte:02x}").expect("writing to a String cannot fail");
    }
    hex
}

pub(crate) fn verify(data: &[u8]) -> Result<()> {
    if data.len() != SIZE || digest(data) != HASH {
        return Err(
            "Voice model verification failed. Delete the model in Input settings and try again."
                .into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digest_preserves_leading_zeroes() {
        assert_eq!(
            digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn missing_corrupt_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model(dir.path().join("base"));
        assert!(!model.installed());
        assert!(model.read().is_err());
        let (tx, rx) = async_channel::unbounded();
        assert!(model.install(b"incomplete", &tx).is_err());
        assert!(!model.installed());
        fs::write(&model.0, b"bad").unwrap();
        assert!(model.installed());
        assert!(model.read().is_err());
        model.delete().unwrap();
        model.delete().unwrap();
        drop(rx);
        assert_eq!(model.download(&tx).unwrap_err().to_string(), "Cancelled");
        assert!(!model.installed());
    }

    #[test]
    #[ignore = "explicitly download the model for recorded speech CI"]
    fn download_model() {
        let model = Model(std::env::var_os("VOICE_MODEL").unwrap().into());
        let (tx, rx) = async_channel::unbounded();
        model.download(&tx).unwrap();
        let mut previous = 0;
        while let Ok(Event::Downloading(percent)) = rx.try_recv() {
            assert!(percent > previous);
            previous = percent;
        }
        assert_eq!(previous, 100);
    }

    #[test]
    #[ignore = "CI supplies a pinned test model"]
    fn verified_install_is_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model(dir.path().join("base"));
        let mut data = fs::read(std::env::var_os("VOICE_MODEL").unwrap()).unwrap();
        let (tx, rx) = async_channel::unbounded();
        model.install(&data, &tx).unwrap();
        assert_eq!(model.read().unwrap(), data);
        data[0] ^= 1;
        assert!(model.install(&data, &tx).is_err());
        model.delete().unwrap();
        data[0] ^= 1;
        drop(rx);
        assert!(model.install(&data, &tx).is_err());
        assert!(!model.installed());
    }
}
