// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use ort::{session::Session, value::Tensor};
use std::{path::Path, sync::LazyLock};
use tokenizers::{DecodeOptions, EncodeOptions, Tokenizer};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

// Geometry and token IDs of the pinned Granite v3 export.
const LAYERS: usize = 28;
const VOCAB: usize = 49_942;
const EOS: usize = 49_847;
const MAX_NEW: usize = 32;
const CONTEXT: usize = 32_768;

pub struct Model {
    session: Session,
    tokenizer: Tokenizer,
}

// ort accepts one environment per process, even after its last handle
// is dropped. Only this configuration survives the worker, never a model.
fn session_builder() -> Result<ort::session::builder::SessionBuilder> {
    static ENV: LazyLock<ort::Result<ort::environment::Environment>> =
        LazyLock::new(|| ort::init().with_telemetry(false).build());
    Ok(Session::builder(ENV.as_ref().map_err(|e| e.to_string())?)?)
}

#[test]
fn new_worker_can_start_after_idle() {
    drop(session_builder().unwrap());
    drop(session_builder().unwrap());
}

impl Model {
    pub fn load(dir: &Path) -> Result<Self> {
        let tokenizer = tokenizers::from_file(dir.join("tokenizer.json"))?;
        let graph = dir.join("onnx/model_q4.onnx");
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        let graph = crate::cache::intel_graph(&graph)?;
        let session = session_builder()?
            .with_intra_threads(4)
            .map_err(|e| e.to_string())?
            .commit_from_file(&graph)?;
        Ok(Self { session, tokenizer })
    }

    pub fn generate(&mut self, text: &str) -> Result<String> {
        let prompt = format!(
            "<|start_of_role|>system<|end_of_role|>Write a short title for this task.<|end_of_text|>\n<|start_of_role|>user<|end_of_role|>{text}<|end_of_text|>\n<|start_of_role|>assistant<|end_of_role|>"
        );
        let encoding = self
            .tokenizer
            .encode(prompt.as_str(), &EncodeOptions::default())
            .wait()?;
        let prompt = encoding[0].ids();
        if prompt.len() + MAX_NEW > CONTEXT {
            return Err("The description exceeds the model’s context length.".into());
        }
        // The graph returns a full vocabulary of scores for every input token.
        // Bound that allocation for long descriptions without truncating them.
        let mut chunks = prompt.chunks(256).peekable();
        let mut length = 0;
        let mut next_token = 0;
        let mut cache = Vec::new();
        for _ in 0..2 * LAYERS {
            cache.push(Tensor::from_array(([1, 4, 0, 64], Vec::<f32>::new()))?.into_dyn());
        }
        let mut answer = Vec::new();
        while answer.len() < MAX_NEW {
            let ids = match chunks.next() {
                Some(chunk) => chunk.iter().copied().map(i64::from).collect::<Vec<_>>(),
                None => vec![next_token],
            };
            length += ids.len();
            let mut inputs = vec![
                (
                    "input_ids".to_string(),
                    Tensor::from_array(([1, ids.len()], ids))?.into_dyn(),
                ),
                (
                    "attention_mask".to_string(),
                    Tensor::from_array(([1, length], vec![1i64; length]))?.into_dyn(),
                ),
            ];
            for (i, value) in cache.drain(..).enumerate() {
                let kind = ["key", "value"][i % 2];
                inputs.push((format!("past_key_values.{}.{kind}", i / 2), value));
            }
            let mut out = self.session.run(inputs)?;
            if chunks.peek().is_none() {
                let (_, scores) = out["logits"].try_extract_tensor::<f32>()?;
                let logits = &scores[scores.len() - VOCAB..];
                // Strict comparison keeps the first index on a tie, like argmax.
                let next =
                    (1..VOCAB).fold(0, |best, i| if logits[i] > logits[best] { i } else { best });
                if next == EOS {
                    break;
                }
                answer.push(next as u32);
                next_token = next as i64;
            }
            for layer in 0..LAYERS {
                for kind in ["key", "value"] {
                    cache.push(
                        out.remove(format!("present.{layer}.{kind}"))
                            .ok_or("Missing model output")?,
                    );
                }
            }
        }
        let title =
            crate::prompt::clean(&self.tokenizer.decode(&answer, &DecodeOptions::default())?);
        if title.is_empty() {
            return Err("The model returned an empty title.".into());
        }
        Ok(title)
    }
}
