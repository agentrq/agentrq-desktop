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
        graph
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
                let label = workflows::lookup(d, "workspaces", s(&step["workspaceId"]));
                let len = (s(&step["title"]).chars().count() as f32 * 7.4)
                    .max(106. + label.chars().count() as f32 * 7.);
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
pub(super) fn cycle(steps: &[Value], editing: &str, source: &str, target: &str) -> bool {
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
