// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Background reads owned by one selection, including the sign-in screen.
use super::*;
use tokio::{
    task::{JoinError, JoinSet},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct ProfileReads {
    pub jobs: JoinSet<Option<Update>>,
    pub sessions: HashMap<String, Api>,
    last: Option<Instant>,
}

impl ProfileReads {
    pub fn refresh(&mut self, profiles: &mut Profiles, include_active: bool) {
        if self
            .last
            .is_some_and(|last| last.elapsed() < Duration::from_secs(30))
        {
            return;
        }
        self.last = Some(Instant::now());
        let mut ask = |session: Session, active| {
            self.sessions
                .insert(session.id.clone(), session.api.clone());
            self.jobs.spawn(async move {
                match session.display_account(active).await {
                    Ok(Some(account)) => Some(Update::Identity(session.id, account)),
                    Err(Error::Expired | Error::Http(401, _)) => {
                        Some(Update::ProfileExpired(session.id))
                    }
                    _ => None,
                }
            });
        };
        for other in profiles.other_sessions() {
            ask(other, false);
        }
        // Startup already identifies the active profile.
        if include_active && let Ok(active) = profiles.active() {
            ask(active, true);
        }
    }

    pub fn picture(&mut self, key: (String, String)) {
        let source = self.sessions.get(&key.0).cloned();
        self.jobs.spawn(async move {
            let image = async {
                let bytes = source?.picture(&key.1).await?;
                tokio::task::spawn_blocking(move || ui::rows::picture(&bytes))
                    .await
                    .ok()?
            }
            .await;
            Some(Update::Picture(key, image))
        });
    }

    pub async fn publish(
        &self,
        result: std::result::Result<Option<Update>, JoinError>,
        profiles: &Profiles,
        out: &Sender<Update>,
    ) {
        let Ok(Some(update)) = result else { return };
        let id = match &update {
            Update::Identity(id, _) | Update::ProfileExpired(id) | Update::Picture((id, _), _) => {
                id
            }
            _ => return,
        };
        if !self.sessions.contains_key(id) {
            return;
        }
        if let Update::Identity(id, account) = &update
            && profiles.remember(id, account).is_err()
        {
            eprintln!("Could not save profile identity");
        }
        let _ = out.send(update).await;
    }

    pub async fn wait(
        &mut self,
        profiles: &mut Profiles,
        rx: &Receiver<Command>,
        out: &Sender<Update>,
    ) -> Option<Command> {
        loop {
            tokio::select! {
                Some(result) = self.jobs.join_next() => self.publish(result, profiles, out).await,
                cmd = rx.recv() => match cmd.ok()? {
                    Command::RefreshProfiles => self.refresh(profiles, false),
                    Command::Picture(key) => self.picture(key),
                    cmd => return Some(cmd),
                }
            }
        }
    }
}
