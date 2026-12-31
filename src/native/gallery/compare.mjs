// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Compare decoded device pixels. Ignore no channel and apply no tolerance.
export async function compare({ pair, width, height }) {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d', { willReadFrequently: true })
  async function pixels(src) {
    const image = new Image()
    image.src = src
    await image.decode()
    if (image.naturalWidth !== width || image.naturalHeight !== height) throw Error('Size mismatch')
    ctx.clearRect(0, 0, width, height)
    ctx.drawImage(image, 0, 0)
    return ctx.getImageData(0, 0, width, height).data
  }
  const a = await pixels(pair[0])
  const b = await pixels(pair[1])
  const diff = ctx.createImageData(width, height)
  let changed = 0, max = 0
  for (let i = 0; i < a.length; i += 4) {
    let delta = 0
    for (let j = i; j < i + 4; j++) delta = Math.max(delta, Math.abs(a[j] - b[j]))
    if (delta) changed++
    max = Math.max(max, delta)
    diff.data.set(delta ? [255, 0, 102, 255] : [244, 246, 249, 255], i)
  }
  ctx.putImageData(diff, 0, 0)
  return { changed, max, image: canvas.toDataURL().split(',')[1] }
}
