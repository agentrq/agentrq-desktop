// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { execFileSync } from 'node:child_process'

const pid = row => Number(row.trim().split(/\s+/)[0])

// The process macOS holds responsible for each of these. WebKit's helpers are
// launchd's children, so this is what tells our app's from another program's.
// A program started from a shell shares the answer with the shell.
export function responsible(pids) {
  if (!pids.length) return new Map()
  const script = `ObjC.bindFunction('responsibility_get_pid_responsible_for_pid', ['int', ['int']])
    JSON.stringify([${pids.map(Number)}].map(p => $.responsibility_get_pid_responsible_for_pid(p)))`
  const owners = JSON.parse(execFileSync('osascript', ['-l', 'JavaScript', '-e', script]).toString())
  return new Map(pids.map((p, i) => [p, owners[i]]))
}
export function ownedBy(rows, owner, lookup = responsible) {
  const owners = lookup(rows.map(pid))
  return rows.filter(row => owners.get(pid(row)) === owner)
}

// Windows keeps a process's parent: the app starts the browser process, and
// that one the rest. A row is "pid parent name". One seen once stays ours,
// since a process that outlives its parent is what the test looks for.
export function descendants(app) {
  const ours = new Set([app])
  return rows => {
    for (let found = true; found;) {
      found = false
      for (const row of rows) {
        const [child, parent] = row.trim().split(/\s+/).map(Number)
        if (ours.has(parent) && !ours.has(child)) found = !!ours.add(child)
      }
    }
    return rows.filter(row => ours.has(pid(row)))
  }
}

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

// The page process can send one last probe while the dropped view shuts
// down. Allow one probe interval, but never accept traffic after it drained.
export function lateProbe(sent, closed, gone) {
  return gone || (closed !== null && sent > closed + 250)
}

// The loopback probe sends one short masked text frame per timestamp.
// A TCP read can contain part of a frame, several frames or a close.
export function socketTicks(tick, close) {
  let pending = Buffer.alloc(0)
  return bytes => {
    pending = Buffer.concat([pending, bytes])
    while (pending.length >= 2) {
      const length = pending[1] & 127
      if (!(pending[1] & 128) || length > 125) throw Error('Invalid probe frame')
      if (pending.length < 6 + length) return
      if (pending[0] === 0x88) return close()
      if (pending[0] !== 0x81) throw Error('Expected text probe')
      const payload = pending.subarray(6, 6 + length)
      for (let i = 0; i < length; i++) payload[i] ^= pending[2 + i % 4]
      tick(Number(payload.toString()))
      pending = pending.subarray(6 + length)
    }
  }
}
