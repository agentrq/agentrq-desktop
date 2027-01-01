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
