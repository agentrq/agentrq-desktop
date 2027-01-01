// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use crate::{Event, Events, Result};
use cpal::{
    ErrorKind, FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

const DENIED: &str = "Microphone permission denied. Allow microphone access in system privacy settings and try again.";
const MISSING: &str = "No microphone found on this device.";
const RATE: usize = 16_000;
const LIMIT: usize = 10 * 60 * RATE;

#[cfg(target_os = "macos")]
fn permission(tx: &Events) -> Result<()> {
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};
    let (send, recv) = mpsc::channel();
    let handler = block2::RcBlock::new(move |granted: objc2::runtime::Bool| {
        // The user may have left the screen while the prompt was open.
        let _ = send.send(granted.as_bool());
    });
    // SAFETY: the media type is the framework's audio constant. The copied
    // completion block only owns a thread-safe channel to this worker.
    unsafe {
        AVCaptureDevice::requestAccessForMediaType_completionHandler(
            AVMediaTypeAudio.ok_or(DENIED)?,
            &handler,
        );
    }
    while !tx.is_closed() {
        match recv.recv_timeout(Duration::from_millis(100)) {
            Ok(true) => return Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            _ => return Err(DENIED.into()),
        }
    }
    Err("Cancelled".into())
}

fn explain(err: cpal::Error) -> String {
    if err.kind() == ErrorKind::PermissionDenied {
        DENIED.into()
    } else {
        format!(
            "Cannot use the microphone. Check your input device and microphone permissions. {err}"
        )
    }
}

// Average channels and integrate each output sample across the input frames
// it overlaps. Carry the fractional frame across arbitrary callback boundaries.
#[derive(Default)]
struct Mono {
    filled: usize,
    sum: f32,
    samples: Vec<f32>,
}
impl Mono {
    fn push(&mut self, frame: f32, rate: usize) {
        let mut remaining = RATE;
        while remaining > 0 {
            let n = remaining.min(rate - self.filled);
            self.sum += frame * n as f32;
            self.filled += n;
            remaining -= n;
            if self.filled == rate {
                self.samples.push(self.sum / rate as f32);
                self.filled = 0;
                self.sum = 0.;
            }
        }
    }
}

fn mix<T: SizedSample>(data: &[T], channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    data.chunks_exact(channels)
        .map(|frame| frame.iter().map(|v| v.to_sample::<f32>()).sum::<f32>() / channels as f32)
        .collect()
}

fn stream<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    send: mpsc::SyncSender<Vec<f32>>,
    error: mpsc::Sender<String>,
) -> Result<cpal::Stream>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    // Both callbacks can race shutdown. After record returns there is no
    // receiver for late errors. Never block the audio thread on it.
    let overflow = error.clone();
    Ok(device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                if let Err(mpsc::TrySendError::Full(_)) = send.try_send(mix(data, channels)) {
                    let _ = overflow.send("Audio input overrun. Please try again.".into());
                }
            },
            move |e| {
                if !matches!(e.kind(), ErrorKind::RealtimeDenied | ErrorKind::Xrun) {
                    let _ = error.send(explain(e));
                }
            },
            None,
        )
        .map_err(explain)?)
}

/// A Mac without one names device 0, which every later call refuses with a
/// bare number.
fn microphone() -> Result<cpal::Device> {
    cpal::default_host()
        .default_input_device()
        .filter(|device| cfg!(not(target_os = "macos")) || device.supports_input())
        .ok_or_else(|| MISSING.into())
}

/// On any Mac, with or without a microphone.
#[cfg(target_os = "macos")]
#[test]
fn a_mac_without_a_microphone_says_so() {
    match microphone() {
        Ok(device) => assert!(device.default_input_config().is_ok()),
        Err(missing) => assert_eq!(missing.to_string(), MISSING),
    }
}

pub(crate) fn record(tx: &Events, stop: Arc<AtomicBool>) -> Result<Vec<f32>> {
    let device = microphone()?;
    #[cfg(target_os = "macos")]
    permission(tx)?;
    let config = device.default_input_config().map_err(explain)?;
    let rate = config.sample_rate() as usize;
    if rate == 0 || config.channels() == 0 {
        return Err("Invalid microphone configuration.".into());
    }
    let (send, audio) = mpsc::sync_channel(64);
    let (error, errors) = mpsc::channel();
    let mic = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, config.into(), send, error),
        SampleFormat::I16 => stream::<i16>(&device, config.into(), send, error),
        SampleFormat::U16 => stream::<u16>(&device, config.into(), send, error),
        SampleFormat::I24 => stream::<cpal::I24>(&device, config.into(), send, error),
        SampleFormat::I32 => stream::<i32>(&device, config.into(), send, error),
        SampleFormat::F64 => stream::<f64>(&device, config.into(), send, error),
        other => return Err(format!("Unsupported microphone format {other}.").into()),
    }?;
    if tx.is_closed() {
        return Err("Cancelled".into());
    }
    mic.play().map_err(explain)?;
    tx.try_send(Event::Recording(0))?;
    let mut buffer = Mono::default();
    let mut last = Instant::now();
    let mut last_input = last;
    let mut peak = 0f32;
    while !tx.is_closed() && !stop.load(Ordering::Acquire) && buffer.samples.len() < LIMIT {
        if let Ok(e) = errors.try_recv() {
            return Err(e.into());
        }
        match audio.recv_timeout(Duration::from_millis(40)) {
            Ok(chunk) => {
                last_input = Instant::now();
                for frame in chunk {
                    peak = peak.max(frame.abs());
                    buffer.push(frame, rate);
                }
                if last.elapsed() >= Duration::from_millis(50) {
                    tx.try_send(Event::Recording((peak.sqrt().min(1.) * 100.) as u8))?;
                    peak = 0.;
                    last = Instant::now();
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) if last_input.elapsed().as_secs() < 5 => (),
            _ => {
                return Err(
                    "No microphone input. Check your device and microphone permissions.".into(),
                );
            }
        }
    }
    drop(mic);
    if !buffer.samples.iter().any(|v| v.abs() > 0.001) {
        return Err("No speech detected. Check your microphone and system permissions.".into());
    }
    Ok(buffer.samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_levels_and_fractional_sample_rates() {
        assert_eq!(mix(&[0i16, 16384, -16384, -16384], 2), [0.25, -0.5]);
        for rate in [8000, 16000, 44100, 48000, 96000] {
            let mut buffer = Mono::default();
            for _ in 0..rate {
                buffer.push(0.5, rate);
            }
            assert_eq!(buffer.samples, vec![0.5; RATE]);
        }
    }
    #[test]
    fn privacy_errors_have_an_action() {
        assert_eq!(explain(ErrorKind::PermissionDenied.into()), DENIED);
        assert!(explain(ErrorKind::DeviceChanged.into()).contains("device"));
    }
}
