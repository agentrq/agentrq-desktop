// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

/// What the platform's updater reports.
#[derive(Debug, Clone, PartialEq)]
pub enum UpdaterEvent {
    Checking,
    Available { version: Option<String> },
    DownloadProgress { percent: Option<f64>, bytes: u64 },
    Downloaded { version: Option<String> },
    NotAvailable,
    Error(String),
}
