// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Live subscription and request dispatch for the active profile.
use super::*;

pub(super) async fn online(
    profiles_store: &mut Profiles,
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
    let mut notices = api.page_notices();
    let mut checks = tokio::task::JoinSet::new();
    let mut maintenance = false;
    let mut setup = tokio::task::JoinSet::new();
    if organization {
        setup.spawn(ensure_joined_account(api.clone()));
    }
    let live = Live::paged(api.clone())?;
    let mut events = live.subscribe();
    let mut state = Stream::default();
    enum Input {
        Live(Arc<Frame>),
        Request(Command),
    }
    // One request in flight, plus one refresh if another event arrived.
    let mut team_reads = tokio::task::JoinSet::new();
    let mut directory = tokio::task::JoinSet::<Directory>::new();
    let mut names = tokio::task::JoinSet::new();
    let mut requested = HashMap::new();
    let mut previews = tokio::task::JoinSet::new();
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
    let mut photos = HashMap::from([(session.id.clone(), api.clone())]);
    for other in profiles_store.other_sessions() {
        photos.insert(other.id.clone(), other.api.clone());
        identities.spawn(async move {
            let user = r::get_auth_user()
                .timeout(std::time::Duration::from_millis(
                    client::identity::IDENTITY_TIMEOUT_MS,
                ))
                .send(&other.api)
                .await
                .ok()?;
            let account = client::identity::describe_identity(&serde_json::to_value(user).ok()?)?;
            Some(Update::Identity(other.id, account))
        });
    }
    #[cfg(feature = "voice")]
    if let Some(store) = &local {
        let _ = out.send(voice_languages(store)).await;
    }
    let shown = local.as_ref().is_none_or(tools_shown);
    let _ = out.send(Update::ShowTools(shown)).await;
    let mut muted = local
        .as_mut()
        .and_then(|l| device::update(l, serde_json::Value::Null).ok())
        .unwrap_or_default();
    loop {
        let cmd = tokio::select! {
            Some(answer)=setup.join_next(),if !setup.is_empty()=>{
                if matches!(answer,Ok(Ok(true))){live.reload()}
                continue
            }
            Ok(())=notices.changed()=>{
                let notice=notices.borrow_and_update().clone();
                match notice{
                    Some(client::api::PageNotice::Maintenance(value))=>{
                        let _=out.send(Update::Maintenance(Some(maintenance_notice(value)))).await;
                        maintenance=true;
                        schedule_check(&mut checks,api,poll_delay());
                    }
                    Some(client::api::PageNotice::Closed{..})=>{
                        // Read the complete list of allowed pages for this account.
                        return Ok(Some(Command::Activate(session.id.clone())));
                    }
                    None=>{}
                }
                continue;
            }
            Some(result)=checks.join_next(),if !checks.is_empty()=>{
                if let Ok(Ok(notice))=result {
                    if notice.active==Some(true){
                        maintenance=true;
                        let _=out.send(Update::Maintenance(Some(notice))).await;
                    }else if maintenance && notice.active==Some(false){
                        maintenance=false;
                        let _=out.send(Update::Maintenance(None)).await;
                        live.reload();
                        refresh=true;
                    }
                }
                if maintenance{schedule_check(&mut checks,api,poll_delay());}
                continue;
            }
            Some(result)=team_reads.join_next(),if !team_reads.is_empty()=>{
                if let Ok((id,result))=result && id==state.team{
                    let update=match result{Ok(tasks)=>Update::Team(id,tasks),Err(e)=>team_error(id,e)};
                    let _=out.send(update).await;
                }
                continue;
            }
            Some(result) = identities.join_next(), if !identities.is_empty() => {
                if let Ok(Some(identity))=result {let _=out.send(identity).await;}
                continue;
            }
            result=&mut registry,if reading_registry=>{
                reading_registry=false;
                if let Ok(reply)=result{
                    agent_names=reply.agents.unwrap_or_default().into_iter().filter_map(|a|{let id=a.id?;Some((id.clone(),a.name.unwrap_or(id)))}).collect::<Vec<_>>();
                    let _=out.send(Update::Registry(agent_names.clone())).await;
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
                refresh=false;
                next_overview = tokio::time::Instant::now()+std::time::Duration::from_secs(1);
                let api=api.clone();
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
            result=directory.join_next(),if !directory.is_empty()=>{
                if let Some(Ok(data))=result {
                    // Titles already fetched stay: a directory has none.
                    links.directory.teams=data.teams;
                    links.directory.projects=data.projects;
                    if let Some(key)=&state.current {
                        let rows=links.resolve(&key.id,api,&mut names,&mut requested);
                        let _=out.send(Update::Links(key.clone(),rows)).await;
                    }
                }
                continue;
            }
            result=names.join_next(),if !names.is_empty()=>{
                if let Some(Ok((page,title)))=result{
                    if let Some(title)=title{links.directory.titles.insert(page,title);}
                    else {links.directory.titles.remove(&page);}
                    if let Some(key)=&state.current {
                        let _=out.send(Update::Links(key.clone(),links.grouped(&key.id))).await;
                    }
                }
                continue;
            }
            frame = events.recv() => match frame { Some(frame) => Input::Live(frame), None => break },
            cmd = rx.recv() => match cmd { Ok(cmd) => Input::Request(cmd), Err(_) => break },
        };
        match cmd {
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
                // Status events carry a summary. The transition list and the
                // note sent with the task are only in the detail response.
                if state.team.is_empty()
                    && let Some(k) = &state.current
                    && frame
                        .events
                        .iter()
                        .any(|e| e.kind == "status.updated" && e.payload["id"] == k.id)
                {
                    live.open_task(&k.space, &k.id);
                }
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
                        let before = changes.insert(space, on).or_else(|| {
                            latest
                                .as_ref()?
                                .state
                                .workspaces
                                .get(space)?
                                .agent_connected
                        });
                        let _ = out
                            .send(Update::Presence(
                                space.into(),
                                before,
                                on,
                                muted.iter().any(|m| m == space),
                            ))
                            .await;
                    } else if let Some(mut toast) =
                        crate::shell::stream_toast(&event.kind, &event.payload)
                    {
                        let rule = match toast.kind {
                            "permission" => "agent.needsInput",
                            "failed" => "agent.connection",
                            _ => &event.kind,
                        };
                        if !crate::screens::account_notifications::muted(&session.id, space, rule)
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
                    for event in &frame.events {
                        let space = event.payload["workspaceId"].as_str().unwrap_or_default();
                        if crate::screens::account_notifications::muted(
                            &session.id,
                            space,
                            &event.kind,
                        ) {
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
                                        crate::conversation::agent_name(
                                            space.as_ref(),
                                            &agent_names,
                                            agent
                                        )
                                    );
                                }
                                name
                            },
                            &muted,
                        );
                    }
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
                    if let Ok(team) = r::get_teams().send(api).await {
                        if links.projects {
                            directory.spawn(Directory::load(
                                api.clone(),
                                team.teams.clone().unwrap_or_default(),
                            ));
                        }
                        let _ = out
                            .send(Update::Teams(team.teams.unwrap_or_default()))
                            .await;
                    }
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
                if state.team.is_empty()
                    && let Some(key) = &state.current
                    && let Some(read) = frame.state.detail_reads.get(&key.id)
                {
                    let _ = out
                        .send(Update::TaskRead(key.clone(), Some(read.clone())))
                        .await;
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
                Command::Picture(key) => {
                    let source = photos.get(&key.0).cloned();
                    identities.spawn(async move {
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
                Command::Activate(_) | Command::Add | Command::Logout => return Ok(Some(cmd)),
                Command::Machines => {
                    let machines = r::get_machines()
                        .send(api)
                        .await
                        .map(|m| m.machines.unwrap_or_default())
                        .map_err(|e| e.to_string());
                    let _ = out.send(Update::Machines(machines)).await;
                }
                Command::ReloadWorkspaces => live.reload(),
                Command::Teams => {
                    if let Ok(reply) = r::get_teams().send(api).await {
                        let _ = out
                            .send(Update::Teams(reply.teams.unwrap_or_default()))
                            .await;
                    }
                }
                Command::Team(id) => {
                    team_reads.abort_all();
                    state.team = id.clone();
                    if !id.is_empty() {
                        match r::get_teams_team_id_workspaces(&id).send(api).await {
                            Err(error) => {
                                let _ = out.send(team_error(id, error)).await;
                            }
                            Ok(reply) => {
                                let shares = reply.workspaces.unwrap_or_default();
                                let spaces = shares
                                    .iter()
                                    .cloned()
                                    .filter_map(|w| {
                                        Some(Space {
                                            id: w.id?,
                                            name: w.name?,
                                            parent: w.fork_of_id.unwrap_or_default(),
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
                                let _ = out
                                    .send(Update::TeamSpaces(id.clone(), spaces, shares))
                                    .await;
                                team_reads.spawn(team_tasks(api.clone(), id));
                            }
                        }
                    }
                }
                Command::Page(filter, offset) => live.page(filter, offset),
                Command::Open(key) => {
                    if let Some(previous) = state.current.take() {
                        live.close_task(&previous.id);
                    }
                    state.current = key.clone();
                    state.previous.clear();
                    links.replace(0, &[], &[]);
                    if let Some(k) = key {
                        let _ = out.send(Update::TaskRead(k.clone(), None)).await;
                        if state.team.is_empty() {
                            live.open_task(&k.space, &k.id);
                            live.mark_read(&k.id);
                            let api = api.clone();
                            identities.spawn(async move {
                                let (skills, workspace, account) = tokio::join!(
                                    r::get_workspaces_id_skills(&k.space).send(&api),
                                    r::get_workspaces_id_presets(&k.space).send(&api),
                                    r::get_account_presets().send(&api)
                                );
                                let mut menu = Suggestions::default();
                                for entry in skills.ok().and_then(|r| r.skills).unwrap_or_default()
                                {
                                    if entry.enabled == Some(false) {
                                        continue;
                                    }
                                    let Some(name) = entry.name.as_ref().filter(|n| !n.is_empty())
                                    else {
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
                                if teams
                                    && let Ok(group) =
                                        r::get_workspaces_id_team_skills(&k.space).send(&api).await
                                {
                                    add_team_skills(
                                        &mut menu.skills,
                                        group.skills.unwrap_or_default(),
                                    );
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
                            });
                        } else {
                            use client::live::DetailRead;
                            let detail =
                                match r::get_teams_team_id_tasks_task_id(&state.team, &k.id)
                                    .send(api)
                                    .await
                                {
                                    Ok(detail) => detail,
                                    Err(e) => {
                                        let _ = out
                                            .send(Update::TaskRead(
                                                k,
                                                Some(DetailRead::failure(&e)),
                                            ))
                                            .await;
                                        continue;
                                    }
                                };
                            let Some(t) = detail.task else {
                                let _ = out.send(Update::TaskRead(k, Some(DetailRead::Gone))).await;
                                continue;
                            };
                            let plan = detail.plan.map(|v| {
                                crate::conversation::plan::Plan::parse(
                                    v.content.as_deref().unwrap_or_default(),
                                )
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
                    }
                }
                Command::Workspace(serial, id, request) => {
                    if matches!(request, WorkspaceRequest::Open(_)) {
                        live.reload();
                    }
                    let reply = request.send(api, &id).await;
                    match reply {
                        Err(Error::Expired) => break,
                        Ok(
                            WorkspaceReply::Forked(_)
                            | WorkspaceReply::Merged(..)
                            | WorkspaceReply::Restored,
                        ) => live.reload(),
                        _ => {}
                    }
                    let _ = out.send(Update::Workspace(serial, reply)).await;
                }
                Command::Change(key, change) => {
                    match crate::shell::actions::submit(api, &key, change).await {
                        Err(Error::Expired) => break,
                        Ok(path) => {
                            live.reload();
                            if let Some(path) = path {
                                let _ = out.send(Update::Changed(key, path)).await;
                            }
                        }
                        Err(e) => {
                            let _ = out.send(Update::Notice(e.to_string())).await;
                        }
                    }
                }
                Command::Terminal(key, agent, request) => {
                    let result = match r::get_workspaces_id_session(&key.space).send(api).await {
                        Ok(reply) => {
                            let sessions = reply
                                .sessions
                                .unwrap_or_else(|| reply.session.into_iter().collect());
                            match terminal_for(sessions, &agent) {
                                Some(id) => Update::Terminal(request, id),
                                None => {
                                    Update::Notice("No terminal session in this workspace".into())
                                }
                            }
                        }
                        Err(Error::Expired) => break,
                        Err(e) => Update::Notice(e.to_string()),
                    };
                    let _ = out.send(result).await;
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
                    let bytes = attachment_bytes(api, &state.team, &key, &file.id).await;
                    let result = match bytes {
                        Ok(bytes) => Update::Preview(
                            key,
                            request,
                            crate::attachment::open(file.filename, &file.mime, bytes).with_link(
                                if state.team.is_empty() {
                                    file.url
                                } else {
                                    None
                                },
                            ),
                        ),
                        Err(Error::Http(404, _)) => {
                            Update::Preview(key, request, crate::attachment::Display::Unavailable)
                        }
                        Err(e) => Update::Notice(e.to_string()),
                    };
                    let _ = out.send(result).await;
                }
                Command::Queued(ref key, ..) => {
                    let k = key.clone();
                    let result = post(api, cmd).await;
                    if matches!(result, Err(Error::Expired)) {
                        break;
                    }
                    if result.is_ok() && state.current.as_ref() == Some(&k) {
                        live.open_task(&k.space, &k.id);
                    }
                    let _ = out
                        .send(Update::QueueResult(k, result.err().map(|e| e.to_string())))
                        .await;
                }
                Command::Status(ref key, _)
                | Command::Yolo(ref key, ..)
                | Command::Configure(ref key, ..)
                | Command::Handoff(ref key, ..)
                | Command::AlwaysAllow(ref key, ..)
                | Command::Permission(ref key, ..)
                | Command::Card(ref key, ..) => {
                    let k = key.clone();
                    let configure = matches!(cmd, Command::Configure(..));
                    let handoff = matches!(cmd, Command::Handoff(..));
                    let verdict = matches!(cmd, Command::AlwaysAllow(..) | Command::Permission(..));
                    let start = match &cmd {
                        Command::Handoff(_, pick, _, true) => Some(pick.agent.clone()),
                        _ => None,
                    };
                    let yolo = match &cmd {
                        Command::Yolo(_, value) => Some(*value),
                        _ => None,
                    };
                    match post(api, cmd).await {
                        Ok(()) => {
                            if configure {
                                let _ = out.send(Update::Configured(k.clone(), None)).await;
                            }
                            live.reload();
                            if state.current.as_ref() == Some(&k) {
                                live.open_task(&k.space, &k.id);
                            }
                            if handoff {
                                let _ = out.send(Update::HandedOff(k.clone())).await;
                            }
                            if let Some(value) = yolo {
                                let _ = out.send(Update::Yolo(k.clone(), value)).await;
                            }
                            if let Some(agent) = start
                                && let Err(e) = start_agent(api, &k.space, &agent).await
                            {
                                let _ = out
                                    .send(Update::Notice(format!(
                                        "Task handed over. {}",
                                        match e {
                                            Error::Invalid(reason) => reason.to_owned(),
                                            _ => e.to_string(),
                                        }
                                    )))
                                    .await;
                            }
                        }
                        Err(Error::Expired) => break,
                        Err(e) if configure => {
                            let _ = out.send(Update::Configured(k, Some(e.to_string()))).await;
                        }
                        Err(e) => {
                            let _ = out
                                .send(Update::Failed(handoff.then_some(k), if verdict {"Not sent: the server could not take your answer. Please answer again.".into()}else{e.to_string()}))
                                .await;
                        }
                    }
                }
                _ => {}
            },
        }
    }
    Ok(None)
}
