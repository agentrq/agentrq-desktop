// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// An engine reports a page as loaded before the window shows it, so only the
// picture tells. Each page of the smoke test has a colour of its own. Other
// things on the screen have some of it too, so a page is what adds to those.
import { inflateSync } from 'node:zlib'
import { setTimeout as sleep } from 'node:timers/promises'

export const PAGE = [255, 0, 160]
export const PDF = [0, 128, 230]
// A band of its colour along the foot of every HTML page, moving nothing in it.
export const BAND = `<div style="position:fixed;bottom:0;left:0;right:0;height:24px;background:rgb(${PAGE})"></div>`

// A screen's colour profile moves a colour, but not this far.
const NEAR = 70

/** How many pixels of a PNG, as the three capture tools write them, are near `color`. */
export function painted(png, color) {
  if (png.readUInt32BE(0) !== 0x89504e47) throw Error('Not a PNG')
  let header, palette
  const data = []
  for (let at = 8; at < png.length;) {
    const size = png.readUInt32BE(at)
    const type = png.toString('latin1', at + 4, at + 8)
    const body = png.subarray(at + 8, at + 8 + size)
    if (type === 'IHDR') header = body
    else if (type === 'PLTE') palette = body
    else if (type === 'IDAT') data.push(body)
    at += size + 12
  }
  const [width, height] = [header.readUInt32BE(0), header.readUInt32BE(4)]
  const [depth, kind, , , interlaced] = header.subarray(8)
  const channels = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[kind]
  if (!channels || interlaced || (depth !== 8 && depth !== 16)) {
    throw Error(`Cannot read a PNG of type ${kind} with ${depth} bits`)
  }
  const step = channels * depth / 8
  const bytes = inflateSync(Buffer.concat(data))
  const line = width * step
  let above = Buffer.alloc(line)
  let found = 0
  for (let y = 0; y < height; y++) {
    const filter = bytes[y * (line + 1)]
    const row = bytes.subarray(y * (line + 1) + 1, (y + 1) * (line + 1))
    for (let i = 0; i < line; i++) {
      const a = i < step ? 0 : row[i - step]
      const b = above[i]
      const c = i < step ? 0 : above[i - step]
      if (filter === 1) row[i] += a
      else if (filter === 2) row[i] += b
      else if (filter === 3) row[i] += (a + b) >> 1
      else if (filter === 4) {
        const [pa, pb, pc] = [Math.abs(b - c), Math.abs(a - c), Math.abs(a + b - 2 * c)]
        row[i] += pa <= pb && pa <= pc ? a : pb <= pc ? b : c
      }
    }
    for (let x = 0; x < width; x++) {
      const at = x * step
      const wide = depth / 8
      const rgb = kind === 3 ? palette.subarray(row[at] * 3, row[at] * 3 + 3)
        : channels < 3 ? [row[at], row[at], row[at]]
          : [row[at], row[at + wide], row[at + 2 * wide]]
      if (color.every((value, i) => Math.abs(value - rgb[i]) < NEAR)) found++
    }
    above = row
  }
  return found
}

// Half of what the band has in the narrowest side panel.
const ENOUGH = 3000

/**
 * Take pictures until one shows more of `color` than `without`, the picture of
 * the same window with no page in it. Fails if none does: a page that stays
 * blank is what this test is for.
 */
export async function untilDrawn(name, color, without, take, { tries = 40, wait = 250 } = {}) {
  const before = painted(without, color)
  for (let i = 1; i <= tries; i++) {
    if (painted(take(), color) >= before + ENOUGH) return i
    await sleep(wait)
  }
  throw Error(`${name} stayed blank`)
}
