// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Live subscription and request dispatch for the active profile.
use super::*;

pub(super) async fn online(
    profiles_store: &mut Profiles,
    reads: &mut ProfileReads,
    session: &Session,
    rx: &Receiver<Command>,
    out: &Sender<Update>,
    notifications: Option<&system::Events>,
    mut local: Option<client::local::Local>,
    mut links: Index,
    teams: bool,
    organization: bool,
) -> Result<Option<Command>> {
    let api = &session.api;
    let (mut titles_tx, mut titles_rx) = async_channel::unbounded();
    let _ = out.send(Update::TitleInbox(titles_tx.clone())).await;
    let mut titles = tokio::task::JoinSet::new();
    let mut notices = api.page_notices();
    let mut checks = tokio::task::JoinSet::new();
    let mut maintenance = false;
    let mut setup = tokio::task::JoinSet::new();
    if organization {
        setup.spawn(ensure_joined_account(api.clone(), None));
    }
    let live = Live::paged(api.clone())?;
    let mut events = live.subscribe();
    let mut state = Stream::default();
    // Keep only the feed cursor for a waiting conversation. It must not
    // become the selected task, mark it read or replace the window's links.
    let mut waiting = HashMap::<Key, Stream>::new();
    enum Input {
        Live(Arc<Frame>),
        Request(Command),
        Detail(Key, Result<Box<r::TeamTaskDetail>>),
    }
    // One request in flight, plus one refresh if another event arrived.
    let mut team_reads = tokio::task::JoinSet::<Update>::new();
    let mut directory = tokio::task::JoinSet::<Directory>::new();
    let mut names = tokio::task::JoinSet::new();
    let mut requested = HashMap::new();
    let mut previews = tokio::task::JoinSet::new();
    let mut dispatch = dispatch::Dispatch::default();
    let mut leaving = None;
    let mut team_list = tokio::task::JoinSet::<Result<Vec<r::Team>>>::new();
    let mut details = tokio::task::JoinSet::<(Key, Result<Box<r::TeamTaskDetail>>)>::new();
    let mut files = files::Files::default();
    let mut refresh = false;
    let mut next_overview = tokio::time::Instant::now();
    let mut latest: Option<Arc<Frame>> = None;
    let mut last_status = Status::Connecting;
    // The initial read belongs to this session. Drop it on a profile switch.
    let clock = async { r::get_account_settings().send(api).await };
    tokio::pin!(clock);
    let mut reading_clock = true;
    let registry = async { r::get_acp_registry_agents().send(api).await };
    tokio::pin!(registry);
    let mut reading_registry = true;
    let mut agent_names = Vec::new();
    let mut identities = tokio::task::JoinSet::new();
    #[cfg(feature = "voice")]
    if let Some(store) = &local {
        let _ = out.send(voice_languages(store)).await;
    }
    let shown = local.as_ref().is_none_or(tools_shown);
    let _ = out.send(Update::ShowTools(shown)).await;
    let mut muted = local
        .as_mut()
        .and_then(|l| {
            device::update(l, serde_json::Value::Null)
                .inspect_err(|_| eprintln!("Could not refresh local device settings"))
                .ok()
        })
        .unwrap_or_default();
    loop {
        // Once the account changes, later commands belong to its successor.
        if !dispatch.writing()
            && let Some(cmd) = leaving.take()
        {
            if !matches!(cmd, Command::Logout | Command::AccountGone)
                || session::sign_out(session, &cmd, out).await
            {
                return Ok(Some(cmd));
            }
            // A refused logout keeps the session, but leaving closed its title inbox.
            (titles_tx, titles_rx) = async_channel::unbounded();
            let _ = out.send(Update::TitleInbox(titles_tx.clone())).await;
        }
        let cmd = tokio::select! {
            Ok((key, body)) = titles_rx.recv(), if !titles_rx.is_closed() => {
                if titles::enabled(local.as_ref(), &key.space) && title::eligible(&body) {
                    let events = title::generate(titles::CACHE, &body);
                    let client = api.clone();
                    let space = key.space.clone();
                    titles.spawn(async move { let _ = titles::count(&client, space).await; });
                    titles.spawn(titles::name(api.clone(), key, events, titles_tx.clone()));
                }
                continue;
            }
            Some(_) = titles.join_next(), if !titles.is_empty() => continue,
            Some(answer) = setup.join_next(), if !setup.is_empty() => {
                match answer {
                    Ok(Ok(true)) => live.reload(),
                    Ok(Ok(false)) => {}
                    Ok(Err(_)) | Err(_) => eprintln!("Could not initialize the joined account"),
                }
                continue;
            }
            Ok(()) = notices.changed() => {
                let notice = notices.borrow_and_update().clone();
                match notice {
                    Some(client::api::PageNotice::RateLimited(message)) => {
                        let _ = out.send(Update::Failed(None, message)).await;
                    }
                    Some(client::api::PageNotice::Maintenance(value)) => {
                        let _ = out.send(Update::Maintenance(Some(maintenance_notice(value)))).await;
                        maintenance = true;
                        schedule_check(&mut checks, api, poll_delay());
                    }
                    Some(client::api::PageNotice::Closed { .. }) => {
                        // Read the complete list of allowed pages for this account.
                        return Ok(Some(Command::Activate(session.id.clone())));
                    }
                    None => {}
                }
                continue;
            }
            Some(result) = checks.join_next(), if !checks.is_empty() => {
                if let Ok(Ok(notice)) = result {
                    if notice.active == Some(true) {
                        maintenance = true;
                        let _ = out.send(Update::Maintenance(Some(notice))).await;
                    } else if maintenance && notice.active == Some(false) {
                        maintenance = false;
                        let _ = out.send(Update::Maintenance(None)).await;
                        live.reload();
                        refresh = true;
                    }
                }
                if maintenance {
                    schedule_check(&mut checks, api, poll_delay());
                }
                continue;
            }
            Some(Ok(Ok(rows))) = team_list.join_next() => {
                if links.projects {
                    directory = tokio::task::JoinSet::new();
                    directory.spawn(Directory::load(api.clone(), rows.clone()));
                }
                let _ = out.send(Update::Teams(rows)).await;
                continue;
            }
            Some(Ok(update)) = team_reads.join_next() => {
                if let Update::TeamSpaces(id, ..) = &update {
                    let api = api.clone();
                    let id = id.clone();
                    team_reads.spawn(async move {
                        let (id, result) = team_tasks(api, id).await;
                        match result {
                            Ok(tasks) => Update::Team(id, tasks),
                            Err(e) => team_error(id, e),
                        }
                    });
                }
                let _ = out.send(update).await;
                continue;
            }
            Some(Ok((k, result))) = details.join_next() => Input::Detail(k, result),
            Some(result) = reads.jobs.join_next() => {
                reads.publish(result, profiles_store, out).await;
                continue;
            }
            Some(result) = identities.join_next(), if !identities.is_empty() => {
                match result {
                    Ok(Some(update)) => { let _ = out.send(update).await; }
                    Ok(None) => {}
                    Err(_) => eprintln!("Background profile request did not finish"),
                }
                continue;
            }
            result = &mut registry, if reading_registry => {
                reading_registry = false;
                if let Ok(reply) = result {
                    agent_names = reply.agents.unwrap_or_default().into_iter().filter_map(|a| {
                        let id = a.id?;
                        Some((id.clone(), a.name.unwrap_or(id)))
                    }).collect();
                    let _ = out.send(Update::Registry(agent_names.clone())).await;
                }
                continue;
            }
            result = &mut clock, if reading_clock => {
                reading_clock = false;
                if let Some(format) = result.ok().and_then(|r| r.settings?.display?.time_format) {
                    let _ = out.send(Update::Clock(format)).await;
                }
                continue;
            }
            _ = tokio::time::sleep_until(next_overview), if refresh && previews.is_empty() => {
                refresh = false;
                next_overview = tokio::time::Instant::now() + std::time::Duration::from_secs(1);
                let api = api.clone();
                previews.spawn(async move { r::get_tasks_overview().send(&api).await });
                continue;
            }
            result = previews.join_next(), if !previews.is_empty() => {
                if let Some(Ok(Ok(reply))) = result {
                    state.overview = reply.workspaces.map(|v| v.into_iter().filter_map(records::overview).collect());
                    let _ = out.send(Update::Overview(state.overview.clone())).await;
                }
                continue;
            }
            Some(result) = dispatch.next(api) => {
                match result {
                    Err(Error::Expired) => break,
                    Err(e) => { let _ = out.send(Update::Notice(e.to_string())).await; }
                    Ok(effects) => {
                        if effects.reload { live.reload(); }
                        if let Some(k) = effects.refresh && (state.current.as_ref() == Some(&k) || waiting.contains_key(&k)) {
                            live.open_task(&k.space, &k.id);
                        }
                        for update in effects.updates {
                            let _ = out.send(update).await;
                        }
                    }
                }
                continue;
            }
            Some(update) = files.next() => {
                let _ = out.send(update).await;
                continue;
            }
            result = directory.join_next(), if !directory.is_empty() => {
                if let Some(Ok(data)) = result {
                    // Titles already fetched stay: a directory has none.
                    links.directory.teams = data.teams;
                    links.directory.projects = data.projects;
                    if let Some(key) = &state.current {
                        let rows = links.resolve(&key.id, api, &mut names, &mut requested);
                        let _ = out.send(Update::Links(key.clone(), rows)).await;
                    }
                }
                continue;
            }
            result = names.join_next(), if !names.is_empty() => {
                if let Some(Ok((page, title))) = result {
                    if let Some(title) = title {
                        links.directory.titles.insert(page, title);
                    } else {
                        links.directory.titles.remove(&page);
                    }
                    if let Some(key) = &state.current {
                        let _ = out.send(Update::Links(key.clone(), links.grouped(&key.id))).await;
                    }
                }
                continue;
            }
            frame = events.recv() => match frame { Some(frame) => Input::Live(frame), None => break },
            cmd = rx.recv(), if leaving.is_none() => match cmd { Ok(cmd) => Input::Request(cmd), Err(_) => break },
        };
        match cmd {
            Input::Detail(k, result) => {
                use client::live::DetailRead;
                let detail = match result {
                    Ok(detail) => detail,
                    Err(e) => {
                        let _ = out
                            .send(Update::TaskRead(k, Some(DetailRead::failure(&e))))
                            .await;
                        continue;
                    }
                };
                let Some(t) = detail.task else {
                    let _ = out.send(Update::TaskRead(k, Some(DetailRead::Gone))).await;
                    continue;
                };
                if let Some(into) = t
                    .workspace_id
                    .as_ref()
                    .filter(|id| !id.is_empty() && *id != &k.space)
                {
                    let _ = out.send(Update::TaskMoved(k, into.clone(), false)).await;
                    continue;
                }
                let plan = detail.plan.map(|v| {
                    crate::conversation::plan::Plan::parse(v.content.as_deref().unwrap_or_default())
                });
                let _ = out.send(Update::Plan(k.clone(), plan)).await;
                let mut messages = vec![records::message(r::Message {
                    by_user_id: t.created_by_user_id,
                    text: t.body,
                    attachments: t.attachments,
                    ..Default::default()
                })];
                messages.extend(
                    t.messages
                        .unwrap_or_default()
                        .into_iter()
                        .map(records::message),
                );
                links.replace(0, &messages, &[]);
                let groups = links.resolve(&k.id, api, &mut names, &mut requested);
                let _ = out.send(Update::Links(k.clone(), groups)).await;
                let _ = out
                    .send(Update::Feed(
                        k.clone(),
                        0,
                        messages,
                        t.tool_calls
                            .unwrap_or_default()
                            .into_iter()
                            .map(Arc::new)
                            .collect(),
                    ))
                    .await;
                let _ = out
                    .send(Update::TaskRead(k, Some(DetailRead::Loaded)))
                    .await;
            }

            Input::Live(frame) => {
                if frame
                    .events
                    .iter()
                    .any(|event| event.kind == "server.maintenance")
                    || (frame.state.status == Status::Maintenance
                        && last_status != Status::Maintenance
                        && !maintenance)
                {
                    checks = tokio::task::JoinSet::new();
                    let jitter = if maintenance {
                        getrandom::u64().unwrap_or_default() % 5000
                    } else {
                        0
                    };
                    schedule_check(&mut checks, api, std::time::Duration::from_millis(jitter));
                }
                refresh |= frame.state.status == Status::Online
                    && (last_status != Status::Online
                        || frame.events.iter().any(|e| {
                            e.kind.starts_with("task.")
                                || matches!(
                                    e.kind.as_str(),
                                    "status.updated"
                                        | "reply.received"
                                        | "respond.ack"
                                        | "workspaces.changed"
                                        | "messages.given"
                                )
                        }));
                // Only the destination announces where a task went. Do not
                // refresh links at the old address in response to that event.
                let mut moved = false;
                for event in &frame.events {
                    if event.kind != "task.created" || event.team.is_some() {
                        continue;
                    }
                    let (Some(id), Some(into)) = (
                        event.payload["id"].as_str(),
                        event.payload["workspaceId"].as_str(),
                    ) else {
                        continue;
                    };
                    let current = state
                        .current
                        .as_ref()
                        .filter(|k| k.id == id && state.team.is_empty());
                    let from = current
                        .or_else(|| waiting.keys().find(|k| k.id == id))
                        .map(|k| k.space.as_str())
                        .or_else(|| {
                            latest
                                .as_ref()?
                                .state
                                .tasks
                                .get(id)?
                                .task
                                .workspace_id
                                .as_deref()
                        });
                    if let Some(old) = from.filter(|old| *old != into && !into.is_empty()) {
                        moved |= current.is_some();
                        let key = Key {
                            id: id.into(),
                            space: old.into(),
                        };
                        let _ = out.send(Update::TaskMoved(key, into.into(), false)).await;
                    }
                }
                // Account events contain summaries. Only the detail response
                // has transitions and both directions of the task's links.
                if !moved
                    && state.team.is_empty()
                    && let Some(k) = &state.current
                    && frame.events.iter().any(|e| {
                        links_changed(e, &k.id, frame.state.tasks.get(&k.id).map(AsRef::as_ref))
                    })
                {
                    live.open_task(&k.space, &k.id);
                }
                publish_events(&frame, latest.as_deref(), &state, &session.id, &muted, out).await;
                let previous = latest.replace(frame.clone());
                if frame.events.iter().any(|e| e.kind.starts_with("pano.")) {
                    let _ = out.send(Update::Refresh).await;
                }
                if !state.team.is_empty()
                    && frame
                        .events
                        .iter()
                        .any(|e| e.team.as_ref() == Some(&state.team))
                {
                    let _ = out.send(Update::TeamChanged(state.team.clone())).await;
                }
                if let Some(sender) = notifications {
                    notify(sender, &frame, &session.id, &agent_names, &muted);
                }
                if frame.state.status == Status::Expired
                    || frame.errors.iter().any(|e| matches!(e, Error::Expired))
                {
                    break;
                }
                if let Some(update) = state.connection_update(&mut last_status, &frame.state.status)
                {
                    let _ = out.send(update).await;
                }
                if !state.first && frame.state.status == Status::Online {
                    state.first = true;
                    team_list = tokio::task::JoinSet::new();
                    team_list.spawn(fetch_teams(api.clone()));
                }
                if let Some(old) = &previous
                    && old.state.workspaces.ptr_eq(&frame.state.workspaces)
                    && old.state.pages.ptr_eq(&frame.state.pages)
                    && old.state.page_order.ptr_eq(&frame.state.page_order)
                    && old.state.has_archived == frame.state.has_archived
                {
                    let changes = patch(old, &frame);
                    if !changes.is_empty() {
                        let _ = out.send(Update::Patch(changes)).await;
                    }
                } else {
                    let _ = out.send(Update::Board(state.board(&frame))).await;
                }
                if let Some(key) = &state.current
                    && (state.previous.is_empty()
                        || previous
                            .as_ref()
                            .is_none_or(|old| feed_changed(old, &frame, key)))
                    && let Some(feed) = state.feed(&frame)
                {
                    if let (Some(store), Some(key)) = (&mut local, &state.current)
                        && let Some(thread) = frame.state.tasks.get(&key.id)
                        && let Err(e) = device::remember(store, &thread.task)
                    {
                        let _ = out.send(Update::Notice(e.to_string())).await;
                    }
                    if let Some(key) = &state.current
                        && let Some(thread) = frame.state.tasks.get(&key.id)
                        && (matches!(&feed, Update::Feed(_, 0, _, _))
                            || previous
                                .as_ref()
                                .and_then(|f| f.state.tasks.get(&key.id))
                                .is_none_or(|old| old.plan != thread.plan))
                    {
                        let plan = thread.plan.as_ref().map(|v| {
                            crate::conversation::plan::Plan::parse(
                                v.content.as_deref().unwrap_or_default(),
                            )
                        });
                        let _ = out.send(Update::Plan(key.clone(), plan)).await;
                    }
                    if let Update::Feed(key, start, rows, _) = &feed
                        && let Some(thread) = frame.state.tasks.get(&key.id)
                        && links.replace(*start, rows, &thread.pano_docs)
                    {
                        let groups = links.resolve(&key.id, api, &mut names, &mut requested);
                        let _ = out.send(Update::Links(key.clone(), groups)).await;
                    }
                    let _ = out.send(feed).await;
                }
                use client::live::DetailRead;
                for (key, stream) in &mut waiting {
                    // A list summary must not replace a full team conversation.
                    let read = frame.state.detail_reads.get(&key.id);
                    if read == Some(&DetailRead::Gone) {
                        stream.previous.clear();
                    }
                    if stream.previous.is_empty() && read != Some(&DetailRead::Loaded) {
                        continue;
                    }
                    if (stream.previous.is_empty()
                        || previous
                            .as_ref()
                            .is_none_or(|f| feed_changed(f, &frame, key)))
                        && let Some(feed) = stream.feed(&frame)
                    {
                        let _ = out.send(feed).await;
                    }
                }
                let personal = state.current.iter().filter(|_| state.team.is_empty());
                for key in personal.chain(waiting.keys()) {
                    if let Some(read) = frame.state.detail_reads.get(&key.id) {
                        let update = match read {
                            DetailRead::Moved(into) => {
                                Update::TaskMoved(key.clone(), into.clone(), false)
                            }
                            // A personal lookup cannot revoke a team's access.
                            DetailRead::Loaded => {
                                if state.team.is_empty()
                                    && state.current.as_ref() == Some(key)
                                    && frame.state.tasks.get(&key.id).is_some_and(|t| {
                                        t.detail_workspace.as_ref() == Some(&key.space)
                                            && t.task.workspace_id.as_ref() == Some(&key.space)
                                    })
                                {
                                    let _ = out.send(Update::RecoverDrafts(key.clone())).await;
                                }
                                Update::TaskRead(key.clone(), Some(DetailRead::Loaded))
                            }
                            _ if waiting.contains_key(key) => continue,
                            _ => Update::TaskRead(key.clone(), Some(read.clone())),
                        };
                        let _ = out.send(update).await;
                    }
                }
                if frame.state.status == Status::Online
                    && let Some(error) = frame.errors.first()
                {
                    let _ = out.send(Update::Notice(error.to_string())).await;
                }
            }
            Input::Request(cmd) => match cmd {
                Command::People(key) => {
                    if state.team.is_empty() {
                        let api = api.clone();
                        identities.spawn(async move {
                            let reply =
                                r::get_workspaces_id_tasks_task_id_people(&key.space, &key.id)
                                    .send(&api)
                                    .await
                                    .ok()?;
                            Some(Update::People(reply.people?))
                        });
                    }
                }
                Command::RefreshProfiles => reads.refresh(profiles_store, true),
                Command::Picture(key) => reads.picture(key),
                Command::FindCached(reply) => {
                    let tasks = local
                        .as_ref()
                        .filter(|store| device::cache_enabled(store))
                        .map(|store| {
                            let mut rows: Vec<_> = store
                                .settings
                                .preferences
                                .iter()
                                .filter(|(k, _)| k.starts_with("task:"))
                                .filter_map(|(_, v)| {
                                    serde_json::from_str::<serde_json::Value>(v).ok()
                                })
                                .collect();
                            rows.sort_by_key(|r| std::cmp::Reverse(r["time"].as_i64()));
                            rows.into_iter()
                                .filter_map(|r| serde_json::from_value(r).ok())
                                .collect()
                        });
                    let _ = reply.try_send(tasks);
                }
                Command::ShowTools(shown) => {
                    if let Some(local) = &mut local {
                        let choice = if shown { "on" } else { "off" };
                        local
                            .settings
                            .preferences
                            .insert(TOOLS_SHOWN.into(), choice.into());
                        if let Err(e) = local.save() {
                            let _ = out.send(Update::Notice(e.to_string())).await;
                        }
                    }
                }
                Command::SaveDevice(prefs, reply) => {
                    let result = if let Some(local) = &mut local {
                        match device::write(local, prefs) {
                            Ok((ids, freed)) => {
                                muted = ids;
                                #[cfg(feature = "voice")]
                                let _ = out.send(voice_languages(local)).await;
                                Ok(freed)
                            }
                            Err(e) => Err(e.to_string()),
                        }
                    } else {
                        Err("Device storage unavailable".into())
                    };
                    let _ = reply.try_send(result);
                }
                Command::Device(prefs) => {
                    let quiet = prefs.get("clearWorkspace").is_some();
                    if let Some(local) = &mut local {
                        match device::update(local, prefs) {
                            Ok(ids) => {
                                muted = ids;
                                #[cfg(feature = "voice")]
                                let _ = out.send(voice_languages(local)).await;
                                if !quiet {
                                    let _ = out
                                        .send(Update::Notice("Device settings saved".into()))
                                        .await;
                                }
                            }
                            Err(e) => {
                                let _ = out.send(Update::Notice(e.to_string())).await;
                            }
                        }
                    }
                }
                Command::ProbeMaintenance(..) | Command::CancelAdd => {}
                Command::Remove(id) => {
                    if id != session.id && profiles_store.list().profiles.iter().any(|p| p.id == id)
                    {
                        let result = profiles_store.remove(&id, &session.id);
                        if !profiles_store.list().profiles.iter().any(|p| p.id == id) {
                            reads.sessions.remove(&id);
                            let _ = out.send(Update::Removed(id)).await;
                        }
                        if let Err(error) = result {
                            let _ = out
                                .send(Update::Notice(format!(
                                    "Could not remove that profile: {error}"
                                )))
                                .await;
                        }
                    }
                }
                Command::Logout | Command::AccountGone | Command::Activate(_) | Command::Add => {
                    leaving = Some(cmd)
                }
                Command::ReloadWorkspaces => {
                    live.reload();
                    refresh = true;
                }
                Command::Teams => {
                    team_list = tokio::task::JoinSet::new();
                    team_list.spawn(fetch_teams(api.clone()));
                }
                Command::Team(id) => {
                    if state.team != id {
                        files = files::Files::default();
                        details = tokio::task::JoinSet::new();
                    }
                    team_reads = tokio::task::JoinSet::new();
                    state.team = id.clone();
                    if !id.is_empty() {
                        let api = api.clone();
                        team_reads.spawn(async move {
                            match r::get_teams_team_id_workspaces(&id).send(&api).await {
                                Ok(reply) => {
                                    let shares = reply.workspaces.unwrap_or_default();
                                    let spaces = shares
                                        .iter()
                                        .filter_map(|w| {
                                            Some(Space {
                                                id: w.id.clone()?,
                                                name: w.name.clone()?,
                                                parent: w.fork_of_id.clone().unwrap_or_default(),
                                                connected: w
                                                    .additional
                                                    .get("agentConnected")
                                                    .and_then(|v| v.as_bool())
                                                    .unwrap_or(false),
                                                asking: w
                                                    .additional
                                                    .get("agentAsking")
                                                    .and_then(|v| v.as_bool())
                                                    .unwrap_or(false),
                                                ..Default::default()
                                            })
                                        })
                                        .collect();
                                    Update::TeamSpaces(id, spaces, shares)
                                }
                                Err(error) => team_error(id, error),
                            }
                        });
                    }
                }
                Command::Page(filter, offset) => live.page(filter, offset),
                Command::ResolveWorkspace(id) => {
                    let api = api.clone();
                    identities.spawn(async move { Some(resolve_workspace(&api, id).await) });
                }
                Command::MergedWorkspace(old, into) => {
                    if let Some(local) = &mut local {
                        match device::merge_workspace(local, &old, &into) {
                            Ok(ids) => muted = ids,
                            Err(e) => {
                                let _ = out.send(Update::Notice(e.to_string())).await;
                            }
                        }
                        crate::screens::account_notifications::restore(&session.id, Some(local));
                    }
                    live.reload();
                }
                Command::WatchQueues(keys) => {
                    waiting.retain(|key, _| {
                        if keys.contains(key) {
                            return true;
                        }
                        live.close_task(&key.id);
                        false
                    });
                    let mut refresh_spaces = false;
                    for key in keys {
                        if waiting.contains_key(&key) {
                            continue;
                        }
                        refresh_spaces |= latest
                            .as_ref()
                            .is_some_and(|f| !f.state.workspaces.contains_key(&key.space));
                        live.open_task(&key.space, &key.id);
                        waiting.insert(
                            key.clone(),
                            Stream {
                                current: Some(key),
                                ..Default::default()
                            },
                        );
                    }
                    if refresh_spaces {
                        live.reload();
                    }
                }
                Command::Open(key) => {
                    files.select(key.as_ref());
                    details = tokio::task::JoinSet::new();
                    if let Some(previous) = state.current.take()
                        && !waiting.keys().any(|key| key.id == previous.id)
                    {
                        live.close_task(&previous.id);
                    }
                    state.current = key.clone();
                    state.previous.clear();
                    links.replace(0, &[], &[]);
                    if let Some(k) = key {
                        let _ = out.send(Update::TaskRead(k.clone(), None)).await;
                        if state.team.is_empty() {
                            if latest
                                .as_ref()
                                .is_some_and(|f| !f.state.workspaces.contains_key(&k.space))
                            {
                                live.reload();
                            }
                            live.open_task(&k.space, &k.id);
                            live.mark_read(&k.id);
                            identities.spawn(suggestions(api.clone(), k, teams));
                        } else {
                            let team = state.team.clone();
                            let api = api.clone();
                            details.spawn(async move {
                                let result = r::get_teams_team_id_tasks_task_id(&team, &k.id)
                                    .send(&api)
                                    .await;
                                (k, result.map(Box::new))
                            });
                        }
                    }
                }
                Command::CardMedia(key, id, sender) => {
                    let api = api.clone();
                    let team = state.team.clone();
                    identities.spawn(async move {
                        if !sender.is_closed()
                            && let Ok(bytes) = attachment_bytes(&api, &team, &key, &id).await
                        {
                            let _ = sender.try_send(bytes);
                        }
                        None
                    });
                }
                Command::File(key, request, file) => {
                    files.fetch(api, &state.team, key, request, file);
                }
                Command::Machines
                | Command::Terminal(..)
                | Command::Workspace(..)
                | Command::Change(..)
                | Command::Queued(..)
                | Command::Status(..)
                | Command::Yolo(..)
                | Command::Configure(..)
                | Command::Handoff(..)
                | Command::AlwaysAllow(..)
                | Command::Permission(..)
                | Command::Card(..) => {
                    if matches!(cmd, Command::Workspace(_, _, WorkspaceRequest::Open(_))) {
                        live.reload();
                    }
                    dispatch.push(api, cmd);
                }
                Command::Login(..) | Command::Browser(..) => {}
            },
        }
    }
    Ok(None)
}

async fn publish_events(
    frame: &Frame,
    previous: Option<&Frame>,
    state: &Stream,
    profile: &str,
    muted: &[String],
    out: &Sender<Update>,
) {
    // Read presence before applying this batch, including rapid
    // disconnect/reconnect pairs delivered in the same frame.
    let mut changes = HashMap::new();
    for event in &frame.events {
        let space = event.payload["workspaceId"].as_str().unwrap_or_default();
        if event.kind == "session.updated" {
            let _ = out
                .send(Update::SessionChanged(event.payload.clone()))
                .await;
        }
        if event.kind == "machine.updated" {
            let _ = out
                .send(Update::MachineChanged(event.payload.clone()))
                .await;
        }
        if event.kind == "agent.connected"
            && let Some(on) = event.payload["connected"].as_bool()
        {
            let before = changes
                .insert(space, on)
                .or_else(|| previous?.state.workspaces.get(space)?.agent_connected);
            let _ = out
                .send(Update::Presence(
                    space.into(),
                    before,
                    on,
                    muted.iter().any(|m| m == space),
                ))
                .await;
        } else if let Some(mut toast) = crate::shell::stream_toast(&event.kind, &event.payload) {
            let rule = match toast.kind {
                "permission" => "agent.needsInput",
                "failed" => "agent.connection",
                _ => &event.kind,
            };
            if !crate::screens::account_notifications::muted(profile, space, rule)
                && (toast.kind == "failed" || !muted.iter().any(|m| m == space))
            {
                if toast.kind != "failed" {
                    toast.workspace = frame
                        .state
                        .workspaces
                        .get(space)
                        .and_then(|w| w.name.clone())
                        .unwrap_or_default();
                }
                let _ = out.send(Update::StreamToast(toast)).await;
            }
        }
        if event.kind == "machine.updated" && state.current.is_some() {
            let _ = out.send(Update::CheckMachine).await;
        }
        if event.kind == "toolCall.activity"
            && state.team.is_empty()
            && let Some(k) = &state.current
            && event.payload["taskId"] == k.id
        {
            let _ = out
                .send(Update::ToolActivity(k.clone(), event.payload.clone()))
                .await;
        }
        if event.kind == "agent.session"
            && let Some(id) = event.payload["taskId"].as_str()
        {
            let _ = out
                .send(Update::AgentSession(
                    id.into(),
                    event.payload["state"] == "resuming",
                ))
                .await;
        }
    }
}

fn notify(
    sender: &system::Events,
    frame: &Frame,
    profile: &str,
    agent_names: &[(String, String)],
    muted: &[String],
) {
    for event in &frame.events {
        let space = event.payload["workspaceId"].as_str().unwrap_or_default();
        if crate::screens::account_notifications::muted(profile, space, &event.kind) {
            continue;
        }
        sender.task_event(
            &event.kind,
            &event.payload,
            &|id| {
                let ws = frame.state.workspaces.get(id);
                let name = ws.and_then(|w| w.name.clone()).unwrap_or_default();
                if event.kind == "reply.received"
                    && let Some(agent) = event.payload["messages"]
                        .as_array()
                        .and_then(|ms| ms.last())
                        .and_then(|m| m["agent"].as_str())
                        .filter(|s| !s.is_empty())
                {
                    let space = ws.and_then(|w| records::workspace((**w).clone()));
                    return format!(
                        "{} · {name}",
                        crate::conversation::agent_name(space.as_ref(), agent_names, agent)
                    );
                }
                name
            },
            muted,
        );
    }
}

// Each source is optional. Losing one must not hide the other suggestions.
async fn suggestions(api: Api, k: Key, teams: bool) -> Option<Update> {
    let (skills, workspace, account) = tokio::join!(
        r::get_workspaces_id_skills(&k.space).send(&api),
        r::get_workspaces_id_presets(&k.space).send(&api),
        r::get_account_presets().send(&api)
    );
    let mut menu = Suggestions::default();
    for entry in skills.ok().and_then(|r| r.skills).unwrap_or_default() {
        if entry.enabled == Some(false) {
            continue;
        }
        let Some(name) = entry.name.as_ref().filter(|n| !n.is_empty()) else {
            continue;
        };
        let cmd = records::slash(name);
        let description = serde_json::json!(entry)["description"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        menu.details
            .insert(cmd.clone(), (description, "skill".into()));
        menu.skills.push(cmd);
    }
    if teams && let Ok(group) = r::get_workspaces_id_team_skills(&k.space).send(&api).await {
        add_team_skills(&mut menu, group.skills.unwrap_or_default());
    }
    menu.presets(
        &serde_json::json!(workspace.ok().and_then(|v| v.presets)),
        "Workspace preset",
    );
    menu.presets(
        &serde_json::json!(account.ok().and_then(|v| v.presets)),
        "Account preset",
    );
    Some(Update::Suggestions(k, menu))
}

#[tokio::test]
async fn presence_uses_the_previous_event_within_a_batch() {
    let mut previous = Frame {
        state: Default::default(),
        events: vec![],
        errors: vec![],
    };
    previous.state.workspaces.insert(
        "w".into(),
        Arc::new(r::Workspace {
            agent_connected: Some(true),
            ..Default::default()
        }),
    );
    let events = [false, true].map(|connected| client::live::Event {
        kind: "agent.connected".into(),
        payload: serde_json::json!({"workspaceId":"w", "connected":connected}),
        team: None,
        sequence: None,
    });
    let frame = Frame {
        state: Default::default(),
        events: events.into(),
        errors: vec![],
    };
    let (tx, rx) = async_channel::unbounded();
    publish_events(
        &frame,
        Some(&previous),
        &Stream::default(),
        "profile",
        &["w".into()],
        &tx,
    )
    .await;
    for expected in [false, true] {
        let Ok(Update::Presence(id, before, connected, muted)) = rx.try_recv() else {
            panic!("missing presence update");
        };
        assert_eq!(id, "w");
        assert_eq!(before, Some(!expected));
        assert_eq!(connected, expected);
        assert!(muted);
    }
    assert!(rx.is_empty());
}

// An unlinked task in any workspace can start waiting on the open one.
fn links_changed(
    event: &client::live::Event,
    current: &str,
    thread: Option<&client::live::Thread>,
) -> bool {
    if event.team.is_some() {
        return false;
    }
    let Some(id) = event.payload["id"].as_str() else {
        return false;
    };
    let linked = || {
        thread.is_some_and(|t| {
            t.blocked_by
                .iter()
                .chain(&t.blocks)
                .any(|other| other.id.as_deref() == Some(id))
        })
    };
    match event.kind.as_str() {
        "task.deleted" => linked(),
        "task.created" | "task.updated" | "status.updated" => {
            id == current || linked() || event.payload["waitingOn"].as_u64().unwrap_or_default() > 0
        }
        _ => false,
    }
}

#[test]
fn linked_task_events_refresh_detail_across_workspaces() {
    let mut thread = client::live::Thread::default();
    thread.blocks.push(r::TaskBlocker {
        id: Some("other".into()),
        ..Default::default()
    });
    let event = |kind: &str, id: &str, n: u64| client::live::Event {
        kind: kind.into(),
        payload: serde_json::json!({"id":id,"waitingOn":n}),
        sequence: None,
        team: None,
    };
    let refresh = |e| links_changed(&e, "current", Some(&thread));
    assert!(refresh(event("status.updated", "current", 0)));
    assert!(refresh(event("task.updated", "other", 0)));
    assert!(refresh(event("task.deleted", "other", 0)));
    assert!(refresh(event("task.created", "new", 1)));
    assert!(!refresh(event("task.deleted", "new", 1)));
    assert!(!refresh(event("task.updated", "new", 0)));
    assert!(!refresh(event("reply.received", "other", 1)));
}

async fn fetch_teams(api: Api) -> Result<Vec<r::Team>> {
    Ok(r::get_teams().send(&api).await?.teams.unwrap_or_default())
}
