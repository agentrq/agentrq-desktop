// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use client::routes as r;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};
use url::{Position, Url};

macro_rules! re {
    ($s:literal) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
        &*RE
    }};
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Group {
    Pull,
    Issue,
    Run,
    Pano,
    Task,
    Project,
    External,
}
impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Self::Pull => "Pull requests",
            Self::Issue => "Issues",
            Self::Run => "Actions",
            Self::Pano => "Pano",
            Self::Task => "Tasks",
            Self::Project => "Projects",
            Self::External => "External",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub group: Group,
    pub target: String,
    pub label: String,
    pub code: String,
    pub name: String,
    pub mark: &'static str,
    key: String,
    titled: bool,
}

impl Link {
    pub(crate) fn task_id(&self) -> Option<&str> {
        if self.group != Group::Task {
            return None;
        }
        self.key.rsplit_once('/').map(|(_, id)| id)
    }

    fn title(&mut self, title: &str) {
        self.titled = true;
        self.label = title.into();
        if self.mark == "agentrq"
            && self.group == Group::Project
            && re!(r"^[0-9A-Za-z]{10,}$").is_match(&self.code)
        {
            self.code.clear();
        }
        if !self.code.is_empty() {
            self.name = title.into();
        }
    }
}

fn long_id(s: &str) -> bool {
    s.len() >= 12
        && s.bytes().all(|b| b.is_ascii_alphanumeric())
        && s.bytes().any(|b| b.is_ascii_digit())
}
fn words(segment: &str) -> String {
    let decoded = percent_encoding::percent_decode_str(segment)
        .decode_utf8()
        .unwrap_or(segment.into());
    let cleaned = re!(r"(?i)\.(?:html?|php|aspx?|jsp)$").replace(&decoded, "");
    let mut parts: Vec<_> = cleaned
        .split(|c: char| c.is_whitespace() || "-_+".contains(c))
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() > 1 && long_id(parts.last().unwrap()) {
        parts.pop();
    }
    parts.join(" ")
}
fn path_title(path: &str) -> String {
    let mut parts = path.rsplit('/').filter(|s| !s.is_empty());
    let Some(last) = parts.next() else {
        return String::new();
    };
    if long_id(last)
        || re!(r"(?i)^(?:[0-9]+|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$").is_match(last)
    {
        return format!("{} {last}", words(parts.next().unwrap_or("")))
            .trim()
            .into();
    }
    let title = words(last);
    if title.is_empty() { last.into() } else { title }
}

#[derive(Debug)]
enum Mention {
    Url(String, String),
    Key(String),
}
fn markdown(text: &str, projects: bool, out: &mut Vec<Mention>) {
    if !projects && !text.contains([':', '[']) && !text.contains("www.") {
        return;
    }
    let mut link = None;
    let mut skip = 0;
    for event in Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Image { .. }) => skip += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Image) => skip -= 1,
            _ if skip > 0 => {}
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = Some((dest_url.to_string(), String::new()))
            }
            Event::End(TagEnd::Link) => {
                if let Some((url, title)) = link.take() {
                    out.push(Mention::Url(url, title))
                }
            }
            Event::Text(s) | Event::Code(s) if link.is_some() => {
                link.as_mut().unwrap().1.push_str(&s)
            }
            Event::Text(text) => {
                let candidates = re!(
                    r#"(?i:\b(?:https?://|www\.)[^\s<>"'`]+)|\b(?:[A-Z]{3}-[0-9]+|[0-9A-Za-z]{11})\b"#
                );
                for m in candidates.find_iter(&text) {
                    let mut s = m.as_str();
                    if !s.contains('.') && !s.contains(':') {
                        let before = text[..m.start()].chars().next_back();
                        let mut after = text[m.end()..].chars();
                        let suffix = match after.next() {
                            Some('-' | '.') => after.next().is_some_and(char::is_alphanumeric),
                            Some('/' | '@') => true,
                            _ => false,
                        };
                        if projects
                            && !matches!(before, Some('-' | '/' | '.' | '@'))
                            && !suffix
                            && s.bytes().any(|b| b.is_ascii_digit())
                        {
                            out.push(Mention::Key(s.into()))
                        }
                        continue;
                    }
                    s = s.trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_', '~']);
                    while s.ends_with(')') && s.matches(')').count() > s.matches('(').count() {
                        s = &s[..s.len() - 1]
                    }
                    let url = if s.get(..4).is_some_and(|v| v.eq_ignore_ascii_case("www.")) {
                        format!("http://{s}")
                    } else {
                        s.into()
                    };
                    out.push(Mention::Url(url, String::new()));
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
pub struct Directory {
    pub teams: HashMap<String, String>,
    pub projects: HashMap<String, (String, String)>,
    pub titles: HashMap<String, String>,
}
#[derive(Default)]
pub struct Index {
    pub origins: Vec<String>,
    pub projects: bool,
    pub directory: Directory,
    rows: Vec<Vec<Mention>>,
    docs: Vec<r::TaskDetailEnvelopePanoDocsItem>,
}
impl Index {
    // On a streaming update only lex the changed suffix, never during paint.
    pub fn replace(
        &mut self,
        start: usize,
        rows: &[crate::model::Message],
        docs: &[r::TaskDetailEnvelopePanoDocsItem],
    ) -> bool {
        let mut changed =
            start == 0 || self.docs != docs || self.rows[start..].iter().any(|r| !r.is_empty());
        self.rows.truncate(start);
        self.docs = docs.to_vec();
        for m in rows {
            let mut links = vec![];
            if m.metadata["type"] != "draft" {
                markdown(&m.text, self.projects, &mut links);
                for msg in m.metadata["messages"].as_array().into_iter().flatten() {
                    for component in msg["createSurface"]["components"]
                        .as_array()
                        .or_else(|| msg["updateComponents"]["components"].as_array())
                        .into_iter()
                        .flatten()
                    {
                        if component["component"] == "Text"
                            && let Some(text) = component["text"].as_str()
                        {
                            markdown(text, self.projects, &mut links)
                        }
                    }
                }
            }
            changed |= !links.is_empty();
            self.rows.push(links);
        }
        changed
    }
    pub fn grouped(&self, task: &str) -> Vec<Link> {
        let mut result: Vec<Link> = vec![];
        let mut seen = HashMap::new();
        let mut add = |link: Link| {
            let i = *seen
                .entry((link.group, link.key.clone()))
                .or_insert(result.len());
            if let Some(old) = result.get_mut(i) {
                if link.titled && !old.titled {
                    old.label = link.label;
                    old.name = link.name;
                    old.code = link.code;
                    old.titled = true;
                }
            } else {
                result.push(link)
            }
        };
        for doc in &self.docs {
            if let Some(id) = &doc.id {
                add(Link {
                    group: Group::Pano,
                    key: id.clone(),
                    target: format!("/pano/{id}"),
                    label: doc
                        .title
                        .clone()
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| id.clone()),
                    code: String::new(),
                    name: String::new(),
                    mark: "",
                    titled: true,
                });
            }
        }
        for item in self.rows.iter().flatten() {
            let link = match item {
                Mention::Url(href, title) => self.classify(href, title, task),
                Mention::Key(key) => {
                    if let Some((team, name)) = self.directory.projects.get(key) {
                        self.classify(&format!("/teams/{team}/projects/{key}"), name, task)
                    } else if let Some(team) = key
                        .split_once('-')
                        .and_then(|(prefix, _)| self.directory.teams.get(prefix))
                    {
                        self.classify(&format!("/teams/{team}/issues/{key}"), "", task)
                    } else {
                        None
                    }
                }
            };
            if let Some(link) = link {
                add(link)
            }
        }
        result.sort_by_key(|l| l.group);
        result
    }
    fn classify(&self, href: &str, title: &str, task: &str) -> Option<Link> {
        use Group::*;
        let url = Url::parse(self.origins.first()?).ok()?.join(href).ok()?;
        if !matches!(url.scheme(), "https" | "http") {
            return None;
        }
        let host = url.host_str()?;
        let site = &url[Position::BeforeHost..Position::AfterPort];
        let path = url.path();
        let title = title.trim();
        let title = if title == href || re!(r"(?i)^https?://").is_match(title) {
            ""
        } else {
            title
        };
        let mut link = Link {
            group: External,
            mark: "",
            target: url.to_string(),
            key: url.to_string(),
            code: String::new(),
            name: String::new(),
            label: title.into(),
            titled: !title.is_empty(),
        };
        let github = matches!(host, "github.com" | "www.github.com")
            .then(|| {
                re!(r"^/([^/]+)/([^/]+)/(pull|issues|actions/runs)/([0-9]+)(?:/|$)").captures(path)
            })
            .flatten();
        let gitlab =
            re!(r"^/(.+)/([^/]+)/-/(merge_requests|issues|work_items|pipelines)/([0-9]+)(?:/|$)")
                .captures(path);
        if let Some(c) = github.or(gitlab) {
            let lab = path.contains("/-/");
            link.group = match &c[3] {
                "pull" | "merge_requests" => Pull,
                "issues" | "work_items" => Issue,
                _ => Run,
            };
            link.mark = if lab { "gitlab" } else { "github" };
            link.code = format!(
                "{}{}",
                if lab && link.group == Pull { "!" } else { "#" },
                &c[4]
            );
            link.name = c[2].into();
            link.label = format!("{}{}", link.name, link.code);
            link.key = format!(
                "{}{}/{}",
                if lab {
                    format!("{site}/")
                } else {
                    String::new()
                },
                &c[1],
                link.label
            );
            return Some(link);
        }
        let mut issue = |mark: &'static str, id: &str, name: &str| {
            link.group = Issue;
            link.mark = mark;
            link.key = format!("{mark} {site}/{id}");
            link.code = id.into();
            link.name = if title.is_empty() { name } else { title }.into();
            if title.is_empty() {
                link.label = id.into()
            }
        };
        if let Some(c) = re!(r"^/(?:jira/)?browse/([A-Z][A-Z0-9_]*-[0-9]+)/?$").captures(path) {
            issue("jira", &c[1], "");
            return Some(link);
        }
        if host.ends_with(".atlassian.net") {
            if let Some((_, id)) = url
                .query_pairs()
                .find(|(k, v)| k == "selectedIssue" && re!(r"^[A-Z][A-Z0-9_]*-[0-9]+$").is_match(v))
            {
                issue("jira", &id, "");
                return Some(link);
            }
            if let Some(c) = re!(r"/issues/([A-Z][A-Z0-9_]*-[0-9]+)/?$").captures(path) {
                issue("jira", &c[1], "");
                return Some(link);
            }
        }
        if host == "linear.app"
            && let Some(c) =
                re!(r"^/[^/]+/issue/([A-Za-z][A-Za-z0-9]*-[0-9]+)(?:/([^/]+))?/?$").captures(path)
        {
            issue(
                "linear",
                &c[1].to_ascii_uppercase(),
                &words(c.get(2).map_or("", |m| m.as_str())),
            );
            return Some(link);
        }
        if let Some(c) = re!(r"^/(?:organizations/([^/]+)/)?issues/([0-9]+)(?:/|$)").captures(path)
            && let Some(org) = c
                .get(1)
                .map(|m| m.as_str())
                .or_else(|| host.strip_suffix(".sentry.io"))
        {
            issue("sentry", &c[2], org);
            return Some(link);
        }
        if let Some(team) = host.strip_suffix(".slack.com")
            && let Some(c) = re!(r"^/archives/([A-Z0-9]+)(?:/(p[0-9]+))?/?$")
                .captures(path)
                .or_else(|| {
                    re!(r"^/client/[A-Z0-9]+/([A-Z0-9]+)(?:/thread/[A-Z0-9]+-(p?[0-9.]+))?/?$")
                        .captures(path)
                })
        {
            link.mark = "slack";
            link.key = format!("{site}/{}/{}", &c[1], c.get(2).map_or("", |m| m.as_str()));
            if title.is_empty() {
                link.label = format!(
                    "{} {}",
                    if team == "app" { "Slack" } else { team },
                    if c.get(2).is_some() {
                        "message"
                    } else {
                        "channel"
                    }
                );
            }
            return Some(link);
        }
        if self.origins.contains(&url.origin().ascii_serialization()) {
            let to = &url[Position::BeforePath..];
            let parts: Vec<_> = path.trim_matches('/').split('/').collect();
            let core = match parts.as_slice() {
                ["teams", _, rest @ ..] => rest,
                rest => rest,
            };
            match core {
                ["workspaces", space, "tasks", id] | ["tasks", _, space, id] if *id != "new" => {
                    if *id == task {
                        return None;
                    }
                    link.group = Task;
                    link.target = to.into();
                    link.key = format!("{space}/{id}");
                    if title.is_empty() {
                        link.label = (*id).into()
                    }
                    return Some(link);
                }
                ["pano", id] if !matches!(*id, "new" | "chat") => {
                    link.group = Pano;
                    link.target = to.into();
                    link.key = (*id).into();
                    if title.is_empty() {
                        link.label = (*id).into()
                    }
                    return Some(link);
                }
                _ => {}
            }
            if self.projects
                && let ["teams", team, kind, id] = parts.as_slice()
            {
                link.group = match *kind {
                    "issues" if re!(r"^[A-Z]{3}-[0-9]+$").is_match(id) => Issue,
                    "projects" if re!(r"^[A-Za-z0-9]+$").is_match(id) => Project,
                    _ => External,
                };
                if link.group != External {
                    link.mark = "agentrq";
                    link.target = to.into();
                    link.key = format!("{team}/{id}");
                    link.code = (*id).into();
                    link.label = (*id).into();
                    let name = self
                        .directory
                        .titles
                        .get(&link.key)
                        .map_or(title, String::as_str);
                    if !name.is_empty() && name != *id {
                        link.title(name)
                    }
                    return Some(link);
                }
            }
        }
        let site = site.strip_prefix("www.").unwrap_or(site);
        if title.is_empty() {
            link.label = path_title(path)
        }
        if link.label.is_empty() {
            link.label = site.into()
        }
        if link.label != site {
            link.name = site.into()
        }
        Some(link)
    }
}

use client::api::Api;
use std::time::{Duration, Instant};

impl Directory {
    pub async fn load(api: Api, teams: Vec<r::Team>) -> Self {
        let mut result = Self::default();
        for team in teams.into_iter().filter_map(|t| t.id) {
            if let Ok(r) = r::get_teams_team_issue_key(&team).send(&api).await
                && let Some(key) = r.issue_key
            {
                result.teams.insert(key, team.clone());
            }
            let mut cursor = String::new();
            for _ in 0..20 {
                let Ok(page) = r::get_teams_team_projects(&team)
                    .query(
                        "status",
                        "backlog,notstarted,ongoing,blocked,completed,rejected,archived",
                    )
                    .query("limit", 50)
                    .query("cursor", &cursor)
                    .send(&api)
                    .await
                else {
                    break;
                };
                for item in page.projects.unwrap_or_default() {
                    if let (Some(id), Some(name)) = (item.id, item.name) {
                        result.projects.insert(id, (team.clone(), name));
                    }
                }
                cursor = page.next_cursor.unwrap_or_default();
                if cursor.is_empty() {
                    break;
                }
            }
        }
        result
    }
}
impl Index {
    pub fn resolve(
        &self,
        task: &str,
        api: &Api,
        names: &mut tokio::task::JoinSet<(String, Option<String>)>,
        requested: &mut HashMap<String, Instant>,
    ) -> Vec<Link> {
        let groups = self.grouped(task);
        for link in &groups {
            if link.mark != "agentrq"
                || requested
                    .get(&link.key)
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(300))
            {
                continue;
            }
            requested.insert(link.key.clone(), Instant::now());
            let key = link.key.clone();
            let project = link.group == Group::Project;
            let api = api.clone();
            names.spawn(async move {
                let (team, id) = key.split_once('/').unwrap();
                let title = if project {
                    r::get_teams_team_projects_id(team, id)
                        .send(&api)
                        .await
                        .ok()
                        .and_then(|r| r.project?.name)
                } else {
                    r::get_teams_team_issues_id(team, id)
                        .send(&api)
                        .await
                        .ok()
                        .and_then(|r| r.issue?.title)
                };
                (key, title)
            });
        }
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Message;
    fn index() -> Index {
        Index {
            origins: vec!["https://app.test".into(), "https://eu.test".into()],
            projects: true,
            ..Default::default()
        }
    }
    #[test]
    fn merges_card_titles_and_pano_first_without_changing_destinations() {
        let mut i = index();
        let mut msg=Message{text:"[Me](/workspaces/w/tasks/t) [Ref](/pano/f) [Bad](file:///tmp/x) https://eu.test/tasks/active/w/two?q=v https://github.com/o/r/pull/32. `https://ignored.test`\n\n~~~\nhttps://other.test\n~~~\n\n![Image](https://pic.test)".into(),..Default::default()};
        msg.metadata = serde_json::json!({"messages":[{"updateComponents":{"components":[{"component":"Text","text":"[Second](/workspaces/w/tasks/two) [Later](/pano/m)"},{"component":"Text","text":{"path":"/bound"}}]}}]});
        let docs = [r::TaskDetailEnvelopePanoDocsItem {
            id: Some("m".into()),
            title: Some("Notes".into()),
            ..Default::default()
        }];
        assert!(i.replace(0, &[msg], &docs));
        let links = i.grouped("t");
        assert_eq!(
            links.iter().map(|l| l.label.as_str()).collect::<Vec<_>>(),
            ["r#32", "Notes", "Ref", "Second"]
        );
        assert_eq!(links[3].target, "/tasks/active/w/two?q=v");
        assert!(!i.replace(1, &[Message::default()], &docs));
        assert!(i.replace(0, &[], &[]));
        assert!(i.grouped("t").is_empty());
    }
    #[test]
    fn trackers_and_internal_routes() {
        use Group::*;
        let i = index();
        for (url, group, mark, label) in [
            (
                "https://git.test/a/b/r/-/merge_requests/1",
                Pull,
                "gitlab",
                "r!1",
            ),
            ("https://git.test/a/r/-/pipelines/2", Run, "gitlab", "r#2"),
            (
                "https://github.com/a/r/actions/runs/9/job/8",
                Run,
                "github",
                "r#9",
            ),
            (
                "https://www.github.com/a/r/issues/1",
                Issue,
                "github",
                "r#1",
            ),
            (
                "https://x.atlassian.net/b?selectedIssue=ABC-2",
                Issue,
                "jira",
                "ABC-2",
            ),
            (
                "https://x.atlassian.net/a/issues/ABC-2",
                Issue,
                "jira",
                "ABC-2",
            ),
            ("https://jira.test/browse/AB1-23", Issue, "jira", "AB1-23"),
            (
                "https://linear.app/a/issue/x-2/fix-now",
                Issue,
                "linear",
                "X-2",
            ),
            ("https://org.sentry.io/issues/43", Issue, "sentry", "43"),
            (
                "https://a.slack.com/archives/C12/p34",
                External,
                "slack",
                "a message",
            ),
            (
                "https://app.slack.com/client/T1/C12",
                External,
                "slack",
                "Slack channel",
            ),
            ("/teams/x/issues/ENG-12", Issue, "agentrq", "ENG-12"),
            ("/teams/x/projects/21", Project, "agentrq", "21"),
            ("/teams/x/pano/doc#title", Pano, "", "doc"),
            ("/teams/x/workspaces/w/tasks/a", Task, "", "a"),
            ("/pano/new", External, "", "new"),
            ("https://www.other.test/", External, "", "other.test"),
            ("https://other.test/a/123", External, "", "a 123"),
            (
                "https://other.test/hello%20world-test.html",
                External,
                "",
                "hello world test",
            ),
            ("https://other.test/work-abcdef123456", External, "", "work"),
        ] {
            let l = i.classify(url, "", "t").unwrap();
            assert_eq!(
                (l.group, l.mark, l.label.as_str()),
                (group, mark, label),
                "{url}"
            );
        }
        assert!(i.classify("mailto:x@y.test", "", "t").is_none());
    }
    #[test]
    fn bare_keys_require_a_known_team() {
        let mut i = index();
        i.replace(
            0,
            &[Message {
                text: "ABC-3 0kP3aRt7Qwz XYZ-9 ABC-4.md topic/ABC-5 www.example.com".into(),
                ..Default::default()
            }],
            &[],
        );
        assert_eq!(i.grouped("t").len(), 1);
        i.directory.teams.insert("ABC".into(), "tm".into());
        i.directory.titles.insert("tm/ABC-3".into(), "Blue".into());
        i.directory
            .projects
            .insert("0kP3aRt7Qwz".into(), ("tm".into(), "Sky".into()));
        let links = i.grouped("t");
        assert_eq!(links.len(), 3);
        assert_eq!(links[0].name, "Blue");
        assert_eq!(links[1].label, "Sky");
        assert!(links[1].code.is_empty());
    }
}
