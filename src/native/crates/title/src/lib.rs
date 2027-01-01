// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One process-wide CPU model, owned by a thread only while work is pending.
mod cache;
mod model;
mod prompt;

use async_channel::{Receiver, Sender};
use model::Model;
use std::sync::Mutex;

pub enum Event {
    Downloading(u8),
    Generating,
    Finished(Result<String, String>),
}

struct Job {
    text: String,
    events: Sender<Event>,
}

pub fn eligible(body: &str) -> bool {
    body.trim().encode_utf16().take(5).count() == 5
}

pub fn generate(app: &'static str, body: &str) -> Receiver<Event> {
    static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);
    let (events, rx) = async_channel::unbounded();
    let job = Job {
        text: body.trim().to_owned(),
        events,
    };
    enqueue(&QUEUE, job, move |job, model: &mut Option<Model>| {
        if model.is_none() {
            let dir = cache::prepare(app, &job.events)
                .map_err(|e| format!("Could not download or verify the title model. {e}"))?;
            *model = Some(
                Model::load(&dir).map_err(|e| format!("Could not load the title model. {e}"))?,
            );
        }
        let _ = job.events.try_send(Event::Generating);
        model
            .as_mut()
            .unwrap()
            .generate(&job.text)
            .map_err(|e| format!("Could not generate a title. {e}"))
    });
    rx
}

fn enqueue<T: 'static>(
    queue: &'static Mutex<Option<Sender<Job>>>,
    job: Job,
    mut run: impl FnMut(&Job, &mut Option<T>) -> Result<String, String> + Send + 'static,
) {
    let mut slot = queue.lock().unwrap();
    let job = if let Some(tx) = slot.as_ref() {
        match tx.try_send(job) {
            Ok(()) => return,
            Err(e) => e.into_inner(),
        }
    } else {
        job
    };
    let (tx, rx) = async_channel::unbounded::<Job>();
    let _ = tx.try_send(job);
    *slot = Some(tx);
    // Serialize the empty check with enqueue, then release the lock before destroying the session.
    if std::thread::Builder::new()
        .name("task-title".into())
        .spawn(move || {
            let mut model = None;
            loop {
                let job = {
                    let mut slot = queue.lock().unwrap();
                    let Ok(job) = rx.try_recv() else {
                        *slot = None;
                        return;
                    };
                    job
                };
                if !job.events.is_closed() {
                    let result = run(&job, &mut model);
                    let _ = job.events.try_send(Event::Finished(result));
                }
            }
        })
        .is_err()
    {
        *slot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_matches_javascript() {
        assert!(!eligible("    test  "));
        assert!(eligible("abc🎉"));
    }

    #[test]
    fn queue_reuses_one_model_after_a_failure_and_releases_it_when_idle() {
        static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);
        let (resume, wait) = async_channel::bounded::<()>(1);
        let (items, results) = async_channel::unbounded();
        let job = |text: &str| Job {
            text: text.into(),
            events: items.clone(),
        };
        let (lifetime, dropped) = async_channel::bounded::<()>(1);
        let mut life = Some(lifetime);
        enqueue(&QUEUE, job("one"), move |job, state| {
            if job.text == "one" {
                wait.recv_blocking().unwrap();
                *state = life.take();
                return Err("failed".into());
            }
            assert!(state.is_some());
            Ok(job.text.clone())
        });
        for text in ["two", "three"] {
            enqueue(
                &QUEUE,
                job(text),
                |_, _: &mut Option<Sender<()>>| unreachable!(),
            );
        }
        drop(items);
        resume.try_send(()).unwrap();
        for expected in [Err("failed".into()), Ok("two".into()), Ok("three".into())] {
            let Event::Finished(result) = results.recv_blocking().unwrap() else {
                panic!()
            };
            assert_eq!(result, expected);
        }
        assert!(dropped.recv_blocking().is_err());
        assert!(QUEUE.lock().unwrap().is_none());
    }

    #[test]
    #[ignore = "Downloads the pinned model into the desktop cache and runs local CPU inference"]
    fn real_title() {
        let rx = generate("agentrq-native", "Fix the login button on mobile");
        loop {
            if let Event::Finished(result) = rx.recv_blocking().unwrap() {
                let answer = result.unwrap();
                let (events, _rx) = async_channel::unbounded();
                let dir = cache::prepare("agentrq-native", &events).unwrap();
                cache::intel_graph(&dir.join("onnx/model_q4.onnx")).unwrap();
                // Exercise another session after the queue has drained.
                assert!(rx.recv_blocking().is_err());
                let again = Model::load(&dir)
                    .unwrap()
                    .generate("Water the plants")
                    .unwrap();
                println!("{answer} / {again}");
                assert!(again.to_lowercase().contains("plant"));
                assert!(answer.to_lowercase().contains("login"));
                break;
            }
        }
    }
}
