// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A signed-in desktop owns the last successful reads, never views or form state.
//! Replacing Reads at session boundaries also isolates outstanding requests.
use serde_json::Value;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

#[derive(Clone, Default)]
pub(crate) struct Reads(Rc<RefCell<VecDeque<(String, String, Value)>>>);

impl Reads {
    pub fn get(&self, path: &str, field: &str) -> Option<Value> {
        self.0
            .borrow()
            .iter()
            .find(|(p, f, _)| p == path && f == field)
            .map(|(_, _, v)| v.clone())
    }
    pub fn put(&self, path: &str, field: &str, value: &Value) {
        self.remove(path, field);
        let mut rows = self.0.borrow_mut();
        rows.push_front((path.to_owned(), field.to_owned(), value.clone()));
        rows.truncate(64);
    }
    pub fn remove(&self, path: &str, field: &str) {
        self.0
            .borrow_mut()
            .retain(|(p, f, _)| p != path || f != field);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_are_bounded_and_isolated_by_session_route_and_field() {
        let first = Reads::default();
        let next = Reads::default();
        first.put("/workspaces/a", "workspace", &json!(1));
        first.put("/workspaces/a", "workspace", &json!(2));
        assert_eq!(first.get("/workspaces/a", "workspace"), Some(json!(2)));
        assert!(next.get("/workspaces/a", "workspace").is_none());
        assert!(first.get("/workspaces/b", "workspace").is_none());
        assert!(first.get("/workspaces/a", "user").is_none());
        for i in 0..64 {
            first.put("/settings", &i.to_string(), &json!(i));
        }
        assert!(first.get("/workspaces/a", "workspace").is_none());
    }
}
