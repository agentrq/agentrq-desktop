// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync } from 'node:zlib'
import { descendants, lateProbe, ownedBy, responsible } from './scripts/smoke-processes.mjs'
import { PAGE, painted, untilDrawn } from './scripts/smoke-drawn.mjs'

// Rows of pixels as a PNG, each row written with the filter of its number.
function png(rows, { kind = 2, depth = 8, palette, interlaced = 0 } = {}) {
  const chunk = (type, body) => {
    const size = Buffer.alloc(4)
    size.writeUInt32BE(body.length)
    return Buffer.concat([size, Buffer.from(type), body, Buffer.alloc(4)])
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(rows[0].length, 0)
  header.writeUInt32BE(rows.length, 4)
  header.set([depth, kind, 0, 0, interlaced], 8)
  const wide = depth / 8
  const plain = rows.map(row => Buffer.from(row.flat().flatMap(v => wide === 2 ? [v, v] : [v])))
  const step = plain[0].length / rows[0].length
  const lines = plain.map((row, y) => {
    const filter = y % 5
    const coded = row.map((value, i) => {
      const a = i < step ? 0 : row[i - step]
      const b = y ? plain[y - 1][i] : 0
      const c = y && i >= step ? plain[y - 1][i - step] : 0
      const near = [a, b, c].map(v => Math.abs(a + b - c - v))
      const paeth = [a, b, c][near.indexOf(Math.min(...near))]
      return value - [0, a, b, (a + b) >> 1, paeth][filter]
    })
    return Buffer.concat([Buffer.from([filter]), coded])
  })
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]), chunk('IHDR', header),
    ...palette ? [chunk('PLTE', Buffer.from(palette.flat()))] : [],
    chunk('IDAT', deflateSync(Buffer.concat(lines))), chunk('IEND', Buffer.alloc(0))])
}
const white = [255, 255, 255]
const picture = (color, more = []) => Array.from({ length: 20 }, (_, y) =>
  Array.from({ length: 30 }, (_, x) => [...x < 10 && y > 5 ? color : [x * 8, 200, y * 12], ...more]))

test('the page is found in what each system writes', () => {
  assert.equal(painted(png(picture(PAGE)), PAGE), 140)
  assert.equal(painted(png(picture(PAGE, [255]), { kind: 6 }), PAGE), 140)
  assert.equal(painted(png(picture(PAGE, [255]), { kind: 6, depth: 16 }), PAGE), 140)
  // As a wide-gamut screen has it.
  assert.equal(painted(png(picture([234, 51, 160])), PAGE), 140)
  const two = Array.from({ length: 12 }, () => Array.from({ length: 12 }, (_, x) => [x % 2]))
  assert.equal(painted(png(two, { kind: 3, palette: [white, PAGE] }), PAGE), 72)
  assert.equal(painted(png(two, { kind: 0 }), PAGE), 0)
  assert.throws(() => painted(png(two, { kind: 0, interlaced: 1 }), PAGE), /Cannot read/)
  assert.throws(() => painted(Buffer.from('GIF89a..'), PAGE), /Not a PNG/)
})

test('a page drawn late is waited for, and one that stays blank fails', async () => {
  // Something else on the screen has the page's colour, with the page or not.
  const screen = height => png(Array.from({ length: 100 }, (_, y) =>
    Array.from({ length: 200 }, (_, x) => y < 24 && x < 150 || y > 60 && y <= 60 + height ? PAGE : white)))
  const blank = screen(0)
  const shots = [blank, blank, screen(24)]
  assert.equal(await untilDrawn('browser', PAGE, blank, () => shots.shift(), { wait: 0 }), 3)
  await assert.rejects(untilDrawn('browser', PAGE, blank, () => blank, { tries: 3, wait: 0 }), /browser stayed blank/)
})

test('only the page processes of our own app count', () => {
  const rows = ['11 com.apple.WebKit.GPU', '12 com.apple.WebKit.GPU', '13 com.apple.WebKit.WebContent']
  const owners = new Map([[11, 7], [12, 5], [13, 7]])
  assert.deepEqual(ownedBy(rows, 7, () => owners), [rows[0], rows[2]])
  if (process.platform === 'darwin') {
    assert.ok(responsible([process.pid]).get(process.pid) > 0)
    assert.equal(responsible([]).size, 0)
  }
})

test('a page process that outlives its parent is still ours on Windows', () => {
  const family = descendants(7)
  // Listed by number, so a child can come before its parent.
  const rows = ['10 20 msedgewebview2.exe', '20 7 msedgewebview2.exe', '30 5 msedgewebview2.exe']
  assert.deepEqual(family(rows), rows.slice(0, 2))
  assert.deepEqual(family([rows[0], rows[2]]), [rows[0]])
})

test('allow one probe interval after close, never traffic after drain', () => {
  assert.equal(lateProbe(1000, null, false), false)
  for (const sent of [999, 1000, 1002, 1250]) {
    assert.equal(lateProbe(sent, 1000, false), false)
    assert.equal(lateProbe(sent, 1000, true), true)
  }
  assert.equal(lateProbe(1251, 1000, false), true)
  assert.equal(lateProbe(1000, null, true), true)
})
