// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// WebKit helpers are shared across the desktop process listing. Keep every
// PID seen during this launch, excluding the baseline and new arrivals after exit.
export function macProcesses(before) {
  const baseline = new Set(before)
  const observed = new Set()
  return (rows, exited = false) => {
    if (!exited) {
      for (const row of rows) if (!baseline.has(row)) observed.add(row)
    }
    return rows.filter(row => observed.has(row))
  }
}
