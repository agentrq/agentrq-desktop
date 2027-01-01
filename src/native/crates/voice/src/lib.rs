// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One cancellable worker per dictation. The UI owns the session, never audio.
mod mic;
mod model;
pub use model::{Model, SIZE_MB};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
type Events = async_channel::Sender<Event>;

/// Progress and the final result of one dictation.
#[derive(Debug)]
pub enum Event {
    /// Voice model download in progress, in percent.
    Downloading(u8),
    /// Preparing the microphone.
    Opening,
    /// Recording with the current peak level from 0 to 100.
    Recording(u8),
    /// Decoding locally after capture stops.
    Transcribing,
    /// Final transcript.
    Text(String),
    /// Failure to display in the composer.
    Error(String),
}

/// Owns one recording. Drop it to cancel even if a listener still exists.
pub struct Session {
    events: async_channel::Receiver<Event>,
    stop: Arc<AtomicBool>,
}

impl Drop for Session {
    fn drop(&mut self) {
        // Closing even when the UI still has a pending receive aborts the
        // HTTP request, stops capture and interrupts the decoder.
        self.events.close();
    }
}

impl Session {
    /// Start a worker and download a missing model only with consent.
    ///
    /// # Errors
    /// Returns a thread creation error. Later failures arrive as worker events.
    pub fn start(model: Model, consent: bool, language: String) -> Result<Self> {
        let (tx, events) = async_channel::unbounded();
        let stop = Arc::new(AtomicBool::new(false));
        let session = Self {
            events,
            stop: stop.clone(),
        };
        std::thread::Builder::new()
            .name("voice".into())
            .spawn(move || {
                let result = dictate(model, consent, language, &tx, stop);
                // This unbounded send fails only if the UI cancelled the session.
                let _ = tx.try_send(match result {
                    Ok(text) => Event::Text(text),
                    Err(e) => Event::Error(e.to_string()),
                });
            })?;
        Ok(session)
    }

    /// Receive worker events. Cloned receivers compete for events.
    pub fn events(&self) -> async_channel::Receiver<Event> {
        self.events.clone()
    }

    /// Finish recording and transcribe the samples captured so far.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn dictate(
    model: Model,
    consent: bool,
    saved: String,
    tx: &Events,
    stop: Arc<AtomicBool>,
) -> Result<String> {
    let data = if model.installed() {
        model.read()?
    } else if consent {
        tx.try_send(Event::Downloading(0))?;
        model.download(tx)?
    } else {
        return Err("The voice model is missing. Click the microphone to download it.".into());
    };
    tx.try_send(Event::Opening)?;
    let samples = mic::record(tx, stop)?;
    tx.try_send(Event::Transcribing)?;
    let lang = language(&saved, &sys_locale::get_locale().unwrap_or_default());
    transcribe(data, &samples, lang, tx)
}

/// Use the decoder's language table for the settings menu so a choice always
/// maps back to an installed language code.
pub fn languages() -> &'static [(&'static str, String)] {
    static CHOICES: std::sync::OnceLock<Vec<(&str, String)>> = std::sync::OnceLock::new();
    CHOICES.get_or_init(|| {
        let mut options = (0..=whisper_rs::get_lang_max_id())
            .filter_map(|id| {
                let code = whisper_rs::get_lang_str(id)?;
                let mut name = whisper_rs::get_lang_str_full(id)?.to_owned();
                if let Some(first) = name.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                Some((code, format!("{name} ({code})")))
            })
            .collect::<Vec<_>>();
        options.sort_by(|a, b| a.1.cmp(&b.1));
        let system = language("auto", &sys_locale::get_locale().unwrap_or_default());
        let name = options
            .iter()
            .find(|(code, _)| *code == system)
            .and_then(|(_, label)| label.split_once(" ("))
            .map_or(system, |(name, _)| name);
        options.insert(0, ("auto", format!("Use System Language ({name})")));
        options
    })
}

fn language(saved: &str, system: &str) -> &'static str {
    whisper_rs::install_logging_hooks();
    let code = |s: &str| {
        let s = s.trim().split(['-', '_']).next()?.to_ascii_lowercase();
        if s.contains('\0') || s.is_empty() || s == "auto" {
            return None;
        }
        whisper_rs::get_lang_id(&s).and_then(whisper_rs::get_lang_str)
    };
    code(saved).or_else(|| code(system)).unwrap_or("en")
}

/// # Safety
/// The decoder must pass the live sender borrowed by transcribe and
/// must finish all callback calls before returning from the decode.
// SAFETY: registered only with the matching sender pointer below.
unsafe extern "C" fn abort(data: *mut std::ffi::c_void) -> bool {
    // SAFETY: state.full is synchronous and the shared sender outlives it.
    unsafe { &*data.cast::<Events>() }.is_closed()
}

fn transcribe(data: Vec<u8>, samples: &[f32], lang: &str, tx: &Events) -> Result<String> {
    whisper_rs::install_logging_hooks();
    let ctx = WhisperContext::new_from_buffer_with_params(&data, Default::default())?;
    drop(data);
    let mut state = ctx.create_state()?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(lang));
    params.set_translate(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_print_special(false);
    params.set_suppress_nst(true);
    // SAFETY: the callback borrows this thread-safe sender only until full
    // returns. No heap allocation or worker handle survives the decode.
    unsafe {
        params.set_abort_callback(Some(abort));
        params.set_abort_callback_user_data(std::ptr::from_ref(tx).cast_mut().cast());
    }
    state.full(params, samples)?;
    let mut text = String::new();
    for segment in state.as_iter() {
        text.push_str(&segment.to_str_lossy()?);
    }
    let text = text.trim();
    if text.is_empty() {
        return Err("No speech detected.".into());
    }
    Ok(text.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoder_aborts_only_after_cancellation() {
        let (tx, rx) = async_channel::unbounded::<Event>();
        let data = std::ptr::from_ref(&tx).cast_mut().cast();
        // SAFETY: tx lives on this stack until both synchronous calls finish.
        let cancelled = || unsafe { abort(data) };
        assert!(!cancelled());
        rx.close();
        assert!(cancelled());
    }

    #[test]
    fn workspace_then_system_then_english() {
        let choices = languages();
        assert_eq!(choices[0].0, "auto");
        assert!(choices[0].1.starts_with("Use System Language ("));
        assert!(
            choices
                .iter()
                .any(|(code, label)| *code == "de" && label == "German (de)")
        );
        for (code, _) in &choices[1..] {
            assert_eq!(language(code, "en"), *code);
        }
        assert_eq!(language("de", "en-US"), "de");
        assert_eq!(language("auto", "pt_BR"), "pt");
        assert_eq!(language("", "es-419"), "es");
        assert_eq!(language("a\0b", "xx"), "en");
    }
    #[test]
    fn no_implicit_download_or_capture() {
        let model = Model::cached("agentrq-voice-test-missing").unwrap();
        let session = Session::start(model, false, "en".into()).unwrap();
        let events = session.events();
        assert!(
            matches!(events.recv_blocking().unwrap(), Event::Error(e) if e.contains("missing"))
        );
        drop(session);
        assert!(events.is_closed());
    }
    #[test]
    fn closing_screen_cancels_even_with_pending_listener() {
        let (tx, events) = async_channel::unbounded();
        let session = Session {
            events,
            stop: Default::default(),
        };
        let rx = session.events();
        session.stop();
        assert!(session.stop.load(Ordering::Acquire));
        drop(session);
        assert!(rx.is_closed() && tx.is_closed());
    }

    #[test]
    #[ignore = "CI supplies the public speech recording and model"]
    fn recorded_speech() {
        let wav = std::fs::read(std::env::var_os("VOICE_WAV").unwrap()).unwrap();
        assert_eq!(
            model::digest(&wav),
            "59dfb9a4acb36fe2a2affc14bacbee2920ff435cb13cc314a08c13f66ba7860e"
        );
        // This pinned recording is 16 kHz mono signed PCM.
        let start = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let audio: Vec<_> = wav[start..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&p| f32::from(i16::from_le_bytes(p)) / 32768.)
            .collect();
        let model = std::fs::read(std::env::var_os("VOICE_MODEL").unwrap()).unwrap();
        model::verify(&model).unwrap();
        let (tx, _rx) = async_channel::unbounded();
        let text = transcribe(model, &audio, "en", &tx).unwrap().to_lowercase();
        assert!(
            text.contains("your country") && text.contains("do for you"),
            "{text}"
        );
    }
}
