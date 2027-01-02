// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use agentrq_native_gallery::components;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn stable_gallery_ids_and_paths_are_unique() {
    let mut ids = BTreeSet::new();
    let mut fixtures = BTreeSet::new();
    for entry in components() {
        assert!(ids.insert(entry.id), "duplicate ID {}", entry.id);
        assert!(
            fixtures.insert(entry.fixture),
            "duplicate fixture {}",
            entry.fixture
        );
        assert!(!entry.id.is_empty() && !entry.fixture.is_empty());
        assert!(entry
            .fixture
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
    }
}

#[test]
fn every_source_is_mapped_or_explicitly_excluded() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut expected = BTreeSet::new();
    for entry in components() {
        assert!(
            expected.insert(entry.source),
            "repeated source {}",
            entry.source
        );
    }
    for row in include_str!("../exclusions.tsv").lines() {
        let (reason, source) = row.split_once('\t').unwrap();
        assert!(matches!(
            reason,
            "web-admin" | "web-only" | "unreferenced" | "extensions"
        ));
        assert!(
            expected.insert(source),
            "duplicate exclusion or mapped component {source}"
        );
    }

    let mut actual = BTreeSet::new();
    for (name, reference) in [
        ("agentrq", "829431d1fa1602e40be9009dfaea286764b54e1a"),
        ("agentrq-pro", "c62988987b2c6175e5f4062c27a46f5df9be0e0e"),
    ] {
        let repo = src.join(name);
        let pin = git(src, &["rev-parse", &format!("HEAD:src/{name}")]);
        assert_eq!(
            pin.trim(),
            reference,
            "{name} changed. Review the new reference before moving the baseline"
        );
        assert_eq!(
            git(&repo, &["rev-parse", "HEAD"]).trim(),
            reference,
            "run git submodule update --init"
        );
        for path in git(&repo, &["ls-tree", "-r", "--name-only", "HEAD"]).lines() {
            if path.ends_with(".vue") || (path.contains("/components/") && path.ends_with(".js")) {
                actual.insert(format!("{name}/{path}"));
            }
        }
    }
    let actual: BTreeSet<_> = actual.iter().map(String::as_str).collect();
    let delta: Vec<_> = actual.symmetric_difference(&expected).collect();
    assert!(
        delta.is_empty(),
        "unmapped or stale gallery paths: {delta:?}"
    );
}
