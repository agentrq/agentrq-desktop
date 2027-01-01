// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Layout for workflow-owned and independent trigger paths. Keep the two
//! event namespaces separate even when the same event occurs on both paths.
use super::*;
#[derive(Debug)]
pub(super) struct Node {
    pub key: String,
    pub event: String,
    pub label: String,
    pub task: Option<Value>,
    pub external: bool,
    pub x: f32,
    pub y: f32,
    pub depth: usize,
}
impl Node {
    pub(super) fn tooltip(&self, start: &str) -> String {
        let mut lines = Vec::new();
        if !self.label.is_empty() {
            lines.push(self.label.clone());
        }
        if let Some(task) = &self.task {
            let mut kind = s(&task["targetKind"]).chars();
            let mut line = match kind.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), kind.as_str()),
                None => "Workspace".into(),
            };
            let title = s(&task["title"]).trim();
            if !title.is_empty() {
                line.push_str(&format!(" · creates \"{title}\""));
            }
            lines.push(line);
            let cron = s(&task["cronSchedule"]).trim();
            if !cron.is_empty() {
                lines.push(format!("Runs on schedule {cron}"));
            }
            if self.external {
                lines.push("Global subscriber · always runs on this event".into());
            }
        } else {
            lines.push(
                if self.external {
                    "Event · published outside this workflow"
                } else if self.event == start {
                    "Event · starts this workflow"
                } else {
                    "Event"
                }
                .into(),
            );
        }
        lines.join("\n")
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct StackRow {
    pub indent: usize,
    pub elbow: bool,
    pub rails: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<(usize, usize)>,
    pub width: f32,
    index: HashMap<String, usize>,
    next_row: usize,
}
impl Graph {
    pub fn layout(d: &Value) -> Self {
        let mut graph = Self {
            width: 220.,
            ..Default::default()
        };
        let start = s(&d["workflow"]["startEventId"]);
        if !start.is_empty() {
            graph.event(d, start, false, 0);
        }
        for node in &mut graph.nodes {
            let saved = &d["positions"][&node.key];
            node.x = saved["x"]
                .as_f64()
                .map(|x| x as f32)
                .unwrap_or(32. + node.depth as f32 * (graph.width + 56.))
                .clamp(0., 100000.);
            node.y = saved["y"]
                .as_f64()
                .map(|v| v as f32)
                .unwrap_or(node.y)
                .clamp(0., 100000.);
        }
        // Saved positions predate some edits. Keep a horizontal gap where
        // two linked boxes share a row, without undoing a backwards drag.
        for _ in 0..=graph.edges.len() {
            let mut moved = false;
            for &(from, to) in &graph.edges {
                let a = &graph.nodes[from];
                let b = &graph.nodes[to];
                let right = a.x + graph.width + 56.;
                if (a.y - b.y).abs() < 68. && b.x >= a.x && b.x < right {
                    graph.nodes[to].x = right;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        graph
    }
    /// DFS order matches event(): one elbow per branch, with a rail through
    /// its descendants only while a later sibling remains.
    pub fn stack(&self) -> Vec<StackRow> {
        let mut rows = vec![StackRow::default(); self.nodes.len()];
        let mut children = vec![vec![]; rows.len()];
        let mut seen = HashSet::new();
        for &(parent, child) in &self.edges {
            if child > parent && seen.insert(child) {
                children[parent].push(child);
            }
        }
        for (index, next) in children.iter().enumerate() {
            for (i, &child) in next.iter().enumerate() {
                let mut row = rows[index].clone();
                row.elbow = next.len() > 1;
                if i + 1 < next.len() {
                    row.rails.push(row.indent);
                }
                row.indent += usize::from(row.elbow);
                rows[child] = row;
            }
        }
        rows
    }
    fn event(&mut self, d: &Value, event: &str, external: bool, depth: usize) -> usize {
        let key = format!("{}event:{event}", if external { "global-" } else { "" });
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        let i = self.nodes.len();
        self.index.insert(key.clone(), i);
        let label = workflows::lookup(d, "events", event);
        self.width = self
            .width
            .max((30. + label.chars().count() as f32 * 8.).min(320.));
        self.nodes.push(Node {
            key,
            event: event.into(),
            label,
            task: None,
            external,
            x: 0.,
            y: 0.,
            depth,
        });
        let mut ys = vec![];
        for (source, global) in [("steps", false), ("triggers", true)] {
            if !global && external {
                continue;
            }
            for step in list(&d[source]).iter().filter(|v| v["eventId"] == event) {
                let key = format!("{}:{}", if global { "global" } else { "step" }, id(step));
                if let Some(&j) = self.index.get(&key) {
                    self.edges.push((i, j));
                    ys.push(self.nodes[j].y);
                    continue;
                }
                let j = self.nodes.len();
                self.index.insert(key.clone(), j);
                let label = if step["targetKind"] == "project" {
                    list(&d["projects"])
                        .iter()
                        .find(|v| v["id"] == step["targetId"])
                        .and_then(|v| v["title"].as_str())
                        .unwrap_or("(project out of reach)")
                        .to_owned()
                } else {
                    workflows::lookup(d, "workspaces", s(&step["workspaceId"]))
                };
                let len = (s(&step["title"]).chars().count() as f32 * 7.4).max(
                    (if global { 88. } else { 106. }) + label.encode_utf16().count() as f32 * 7.,
                );
                self.width = self.width.max((len + 30.).ceil().min(320.));
                self.nodes.push(Node {
                    key,
                    label,
                    event: event.into(),
                    task: Some(step.clone()),
                    external: global,
                    x: 0.,
                    y: 0.,
                    depth: depth + 1,
                });
                self.edges.push((i, j));
                let next = s(&step["emitEventId"]);
                let y = if next.is_empty() || depth >= 256 {
                    self.row()
                } else {
                    let dest = self.event(d, next, global, depth + 2);
                    self.edges.push((j, dest));
                    if self.nodes[dest].y == 0. {
                        self.row()
                    } else {
                        self.nodes[dest].y
                    }
                };
                self.nodes[j].y = y;
                ys.push(y)
            }
        }
        self.nodes[i].y = if ys.is_empty() {
            self.row()
        } else {
            ys.iter().sum::<f32>() / ys.len() as f32
        };
        i
    }
    fn row(&mut self) -> f32 {
        let row = self.next_row;
        self.next_row += 1;
        32. + 88. * row as f32
    }
    pub fn contains(&self, key: &str) -> bool {
        self.index.contains_key(key)
    }
}
pub(in super::super) fn cycle(steps: &[Value], editing: &str, source: &str, target: &str) -> bool {
    let mut seen = HashSet::new();
    let mut stack = vec![target];
    while let Some(event) = stack.pop() {
        if event.is_empty() || !seen.insert(event) {
            continue;
        }
        if event == source {
            return true;
        }
        for step in steps
            .iter()
            .filter(|v| v["eventId"] == event && id(v) != editing)
        {
            stack.push(s(&step["emitEventId"]))
        }
    }
    false
}
#[cfg(test)]
mod tests {
    use super::{Graph, cycle};
    use serde_json::json;
    #[test]
    fn branches_keep_their_rails_and_separate_overlapping_boxes() {
        let graph = Graph::layout(
            &json!({"workflow":{"startEventId":"a"},"positions":{"step:1":{"x":60,"y":40}},"steps":[{"id":"1","eventId":"a","emitEventId":"b"},{"id":"2","eventId":"a"}]}),
        );
        let rows = graph.stack();
        assert!(rows[1].elbow && rows[3].elbow);
        assert_eq!(rows[2].rails, [0]);
        assert!(!rows[2].elbow);
        assert_eq!(rows[3].indent, 1);
        assert!(rows[3].rails.is_empty());
        assert_eq!(graph.nodes[1].x, 32. + graph.width + 56.);
    }
    #[test]
    fn node_hints_describe_the_event_and_scheduled_work() {
        let mut node = super::Node {
            key: String::new(),
            event: "e".into(),
            label: "Build".into(),
            task: None,
            external: false,
            x: 0.,
            y: 0.,
            depth: 0,
        };
        assert_eq!(node.tooltip("e"), "Build\nEvent · starts this workflow");
        assert_eq!(node.tooltip("other"), "Build\nEvent");
        node.external = true;
        assert_eq!(
            node.tooltip("e"),
            "Build\nEvent · published outside this workflow"
        );
        node.task =
            Some(json!({"title":" Report ", "cronSchedule":" @daily ", "targetKind":"board"}));
        assert_eq!(
            node.tooltip("e"),
            "Build\nBoard · creates \"Report\"\nRuns on schedule @daily\nGlobal subscriber · always runs on this event"
        );
        node.label.clear();
        node.external = false;
        node.task = Some(json!({}));
        assert_eq!(node.tooltip("e"), "Workspace");
    }

    #[test]
    fn project_subscribers_size_the_graph_by_project_name() {
        let mut data = json!({
            "workflow":{"startEventId":"e"},
            "triggers":[{"id":"t","eventId":"e","targetKind":"project","targetId":"p","title":"Review"}],
            "projects":[{"id":"p","name":"Storefront / Checkout redesign","title":"Checkout redesign"}]
        });
        let graph = Graph::layout(&data);
        let subscriber = &graph.nodes[1];
        assert!(subscriber.external);
        assert_eq!(subscriber.label, "Checkout redesign");
        assert_eq!(graph.width, 237.);
        // Card padding and borders, two gaps, badge and link must leave the
        // project name the same room it gets on the desktop web card.
        let available = graph.width
            - 30.
            - 16.
            - super::super::ISSUE_BADGE_WIDTH
            - super::super::GLOBAL_LINK_WIDTH;
        assert!(available >= 109.);
        assert_eq!(subscriber.event, "e");
        assert!(subscriber.tooltip("e").contains("Project · creates"));
        data["projects"] = json!([]);
        assert_eq!(
            Graph::layout(&data).nodes[1].label,
            "(project out of reach)"
        );
    }
    #[test]
    fn owned_and_external_paths() {
        let d = json!({"workflow":{"startEventId":"a"},"positions":{"step:1":{"x":81,"y":100}},"steps":[{"id":"1","eventId":"a","emitEventId":"b"},{"id":"orphan","eventId":"c"}],"triggers":[{"id":"2","eventId":"a","emitEventId":"b"},{"id":"3","eventId":"b","emitEventId":"a"}]});
        let g = Graph::layout(&d);
        assert_eq!(g.nodes.len(), 7);
        assert!(!g.contains("step:orphan"));
        assert!(g.contains("global-event:b"));
        assert!(g.contains("event:b"));
        assert_eq!(g.nodes[1].x, 81.);
        assert_eq!(g.nodes[1].y, 100.);
        assert!(cycle(super::list(&d["steps"]), "", "b", "a"));
        assert!(!cycle(super::list(&d["steps"]), "1", "b", "a"));
        assert!(!cycle(&[], "", "a", ""));
        assert!(cycle(&[], "", "a", "a"))
    }
}
