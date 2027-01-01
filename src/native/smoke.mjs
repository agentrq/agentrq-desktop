// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Run outside the application so an abort, early exit or stalled UI fails CI.
import assert from 'node:assert/strict'
import { BAND, PAGE, PDF, untilDrawn } from './scripts/smoke-drawn.mjs'
import { descendants, macProcesses, ownedBy, responsible, socketTicks } from './scripts/smoke-processes.mjs'
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { appendFileSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'

const windows = process.platform === 'win32'
const mac = process.platform === 'darwin'
const app = resolve(process.argv[2])
const screens = resolve(process.argv[3])
mkdirSync(screens, { recursive: true })
const log = data => appendFileSync(join(screens, 'smoke.log'), data)
const dir = mkdtempSync(join(tmpdir(), 'preview-'))
process.chdir(dir)
copyFileSync(new URL('../agentrq/frontend/public/pwa-192x192.png', import.meta.url), 'sample.png')
writeFileSync('sample.html', BAND + '<h1>Local HTML preview</h1>')
let pdf = '%PDF-1.4\n', xref = 'xref\n0 5\n0000000000 65535 f \n'
const stream = '0 0.5 0.9 rg 30 30 140 140 re f\n'
for (const [i, body] of ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>',
  '<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]/Resources<<>>/Contents 4 0 R>>',
  `<</Length ${stream.length}>>\nstream\n${stream}endstream`].entries()) {
  xref += String(pdf.length).padStart(10, '0') + ' 00000 n \n'
  pdf += `${i + 1} 0 obj\n${body}\nendobj\n`
}
writeFileSync('sample.pdf', pdf + xref + 'trailer\n<</Root 1 0 R/Size 5>>\nstartxref\n' + pdf.length + '\n%%EOF\n')

// The window the pages open in, before any did.
let without
const verified = new Set()
const focus = new Set()
// Prove each page is active first. Its close marker is written by the UI
// thread immediately after dropping the engine, before any process sampling.
const probes = {
  timer: "setInterval(() => fetch('/tick/timer?' + Date.now(), {cache:'no-store'}), 250)",
  socket: `const ws = new WebSocket('ws://' + location.host + '/live')
    ws.onopen = () => setInterval(() => ws.send(String(Date.now())), 250)`,
  audio: `const ctx = new AudioContext(), tone = ctx.createOscillator(), gain = ctx.createGain()
    gain.gain.value = 0.01
    tone.connect(gain).connect(ctx.destination)
    tone.start()
    ctx.resume()
    let last = 0
    setInterval(() => {
      if (ctx.state === 'running' && ctx.currentTime > last) {
        last = ctx.currentTime
        fetch('/tick/audio?' + Date.now(), {cache:'no-store'})
      }
    }, 250)`
}
const ticks = new Map()
const late = new Set()
let connected = false
// Synchronous screenshots can delay delivery on the test server. Compare
// the time the page sent the probe, and reject all traffic after teardown.
const gone = new Set()
function tick(name, sent) {
  const received = Date.now()
  assert(Number.isSafeInteger(sent) && sent > 0)
  const marker = name + '.closed'
  const closed = existsSync(marker) ? Number(readFileSync(marker, 'utf8')) : null
  log(name + ' sent=' + sent + ' received=' + received + ' closed=' + closed + '\n')
  if (gone.has(name) || (closed !== null && sent >= closed)) late.add(name)
  ticks.set(name, (ticks.get(name) || 0) + 1)
}
const server = createServer(async (req, res) => {
  const path = req.url
  log(req.method + ' ' + path + '\n')
  if (path.startsWith('/tick/')) {
    const [name, sent] = path.slice(6).split('?')
    tick(name, Number(sent))
  }
  let body = ''
  for await (const chunk of req) body += chunk
  if (path === '/focus' || path === '/blur' || path === '/input') focus.add(path)
  const probe = path.slice(1)
  if (Object.hasOwn(probes, probe)) {
    res.setHeader('Content-Type', 'text/html')
    return res.end(`${BAND}<h1>${probe}</h1><script>${probes[probe]}</script>`)
  }
  if (path === '/browser' || path === '/provider') {
    res.setHeader('Content-Type', 'text/html')
    return res.end(path === '/browser' ? `${BAND}<h1>Side panel</h1><input autofocus>
      <script>
        oninput = () => fetch('/input')
        onfocus = () => fetch('/focus')
        onblur = () => fetch('/blur')
        if (document.hasFocus()) onfocus()
      </script>` :
      '<script>location.replace("/callback")</script>')
  }
  if (path === '/api/v1/auth/oauth2/local/login') {
    res.writeHead(302, { location: '/provider' })
    return res.end()
  }
  if (path === '/callback' || (path === '/api/v1/auth/root/login' && JSON.parse(body).rootToken === 'smoke')) {
    const method = path === '/callback' ? 'provider' : 'password'
    res.setHeader('Set-Cookie', ['at=' + method + '; HttpOnly; Path=/', 'rt=refresh; HttpOnly; Path=/api/v1/auth/refresh'])
  }
  res.setHeader('Content-Type', 'application/json')
  if (path === '/api/v1/auth/config') {
    return res.end('{"rootLoginEnabled":true,"oauth2Providers":[{"id":"local","name":"Local"}]}')
  }
  if (path === '/photo' || path === '/photo.png') {
    assert.match(req.headers.cookie || '', /\bat=(provider|password)\b/)
    if (path === '/photo') {
      res.writeHead(302, { location: '/photo.png' })
      return res.end()
    }
    res.setHeader('Content-Type', 'image/png')
    return res.end(readFileSync('sample.png'))
  }
  if (path === '/api/v1/auth/user') {
    const method = req.headers.cookie?.match(/\bat=(provider|password)\b/)?.[1]
    if (!method) res.statusCode = 401
    else {
      verified.add(method)
      return res.end('{"id":"demo","name":"Preview","picture":"/photo"}')
    }
  }
  if (path === '/api/v1/auth/refresh') res.statusCode = 401
  res.end('{}')
})
server.on('upgrade', (req, socket) => {
  if (req.url !== '/live') return socket.destroy()
  const accept = createHash('sha1').update(req.headers['sec-websocket-key'] +
    '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64')
  socket.write('HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ' + accept + '\r\n\r\n')
  connected = true
  socket.on('data', socketTicks(sent => tick('socket', sent), () => socket.end(Buffer.from([0x88, 0]))))
  socket.on('error', err => log(err.message + '\n'))
  socket.on('close', () => { connected = false })
})
server.listen(0, '127.0.0.1')
await once(server, 'listening')

function engines(label) {
  const list = windows ? execFileSync('powershell.exe', ['-NoProfile', '-Command',
    `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | ForEach-Object { "$($_.ProcessId) $($_.ParentProcessId) $($_.Name)" }; exit 0`])
    : execFileSync('ps', ['-axo', 'pid=,comm='])
  const rows = list.toString().split(/\r?\n/).filter(s => /msedgewebview2|WebKit(Web|Network|GPU)|com\.apple\.WebKit\./i.test(s))
  log(label + ' engines ' + JSON.stringify(rows) + '\n')
  return rows.map(row => row.trim())
}
const baseline = new Set(mac ? [] : engines('before'))
async function drained(sample, label, quitting = false) {
  for (let i = 0; i < 30; i++) {
    const live = sample(engines(label), quitting)
    if (mac && quitting) log('surviving PIDs ' + JSON.stringify(live) + '\n')
    if (!live.length) return
    // WKWebView can keep a warm renderer and one of each shared helper.
    if (mac && !quitting && ['WebContent', 'Networking', 'GPU'].every(
      type => live.filter(row => row.endsWith('.' + type)).length <= 1
    ) && live.every(row => /\.(WebContent|Networking|GPU)$/.test(row))) return
    await sleep(1000)
  }
  assert.fail('Webview process survived close')
}
function screenshot(name) {
  const file = name + '.png'
  if (windows) execFileSync('powershell.exe', ['-NoProfile', '-Command', `
    $ErrorActionPreference='Stop'
    Add-Type -AssemblyName System.Windows.Forms
    $r=[Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b=New-Object Drawing.Bitmap $r.Width,$r.Height
    $g=[Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($r.Location,[Drawing.Point]::Empty,$r.Size)
    $b.Save([IO.Path]::GetFullPath('${file}'),[Drawing.Imaging.ImageFormat]::Png)`])
  else if (mac) execFileSync('screencapture', ['-x', file])
  else execFileSync('import', ['-window','root',file])
  copyFileSync(file, join(screens, file))
  return readFileSync(file)
}

try {
  for (const phase of ['start', 'restart1', 'restart2', 'restart3', 'password', 'provider']) {
    const demo = phase === 'start' || phase.startsWith('restart')
    const root = join(dir, demo ? 'demo' : phase)
    const panic = join(root, 'logs', 'panic.log')
    const before = mac ? macProcesses(engines(phase + ' before')) : null
    log('launch ' + phase + '\n')
    const child = spawn(app, demo ? ['--demo'] : [], { env: { ...process.env,
      AGENTRQ_SERVER_URL: 'http://127.0.0.1:' + server.address().port,
      AGENTRQ_PREVIEW_SMOKE_DIR: root, AGENTRQ_SMOKE_PHASE: phase } })
    child.stderr.on('data', log)
    child.stdout.on('data', log)
    const done = once(child, 'close')
    // Other programs open and close web pages of their own meanwhile.
    const owner = mac ? responsible([child.pid]).get(child.pid) : child.pid
    const family = windows ? descendants(child.pid) : null
    const sample = (rows, exited) => {
      const ours = mac ? before(ownedBy(rows, owner), exited)
        : (family ? family(rows) : rows).filter(row => !baseline.has(row))
      log('ours ' + JSON.stringify(ours.map(row => Number(row.split(' ')[0]))) + ' of ' + owner + '\n')
      return ours
    }
    try {
      const until = Date.now() + (phase === 'start' ? 210000 : 60000)
      while (child.exitCode === null && !child.signalCode) {
        if (Date.now() >= until) {
          screenshot(phase + '-timeout')
          assert.fail(phase + ' timed out')
        }
        assert(!existsSync(panic), 'panic logged')
        if (existsSync('capture')) {
          const name = readFileSync('capture','utf8')
          if (!name) continue
          log('capture ' + name + '\n')
          if (Object.hasOwn(probes, name)) {
            for (let i = 0; i < 60 && !(ticks.get(name) >= 3); i++) await sleep(250)
            assert(ticks.get(name) >= 3, name + ' never active')
          }
          if (name.startsWith('after-') || name === 'provider') {
            await sleep(1500)
            await drained(sample, name)
            gone.add(name.slice('after-'.length))
            log(name + ' drained=' + Date.now() + '\n')
            assert(!connected, 'WebSocket survived close')
            assert.deepEqual([...late], [], 'activity after close')
            log('released ' + name + ' ' + JSON.stringify(Object.fromEntries(ticks)) + '\n')
          } else if (['browser','timer','socket','audio','html','pdf','png'].includes(name)) {
            assert(sample(engines(name)).length, name + ' has no engine')
          }
          if (!windows && !mac && name === 'browser') {
            const bounds = execFileSync('xdotool', ['search','--name','AgentRQ Preview','getwindowgeometry','--shell']).toString()
            const [x,y,w] = ['X','Y','WIDTH'].map(k => Number(bounds.match(new RegExp(k + '=(\\d+)'))[1]))
            execFileSync('xdotool', ['mousemove',String(x+w-230),String(y+130),'click','1','type','guest'])
          }
          const color = name === 'pdf' ? PDF
            : name === 'html' || name === 'browser' || Object.hasOwn(probes, name) ? PAGE : null
          if (color) {
            const shots = await untilDrawn(name, color, without, () => screenshot(name))
            log(name + ' drawn in picture ' + shots + '\n')
          } else if (!name.startsWith('after-')) {
            const shot = screenshot(name)
            if (name === 'wide') without = shot
          }
          await sleep(100)
          if (mac && ['closed', 'restored', 'password', 'provider'].includes(name)) {
            sample(engines(phase + ' before quit'))
          }
          unlinkSync('capture')
        }
        await sleep(150)
      }
      assert.equal((await done)[0], 0, phase + ' crashed')
      assert(!existsSync(panic), 'panic at shutdown')
      assert(existsSync(phase + '.done'), phase + ' exited early')
      if (demo) {
        const actual = readFileSync(phase + '.bounds', 'utf8')
        const expected = readFileSync('start.bounds', 'utf8')
        log(phase + ' bounds ' + actual + '\n')
        assert.equal(actual, expected, phase + ' restored ' + actual + ' instead of ' + expected)
      } else assert(verified.has(phase))
      await drained(sample, phase + ' quit', true)
      assert.deepEqual([...late], [], 'activity after close')
    } finally {
      child.kill()
      if (existsSync(panic)) log(readFileSync(panic))
    }
  }
  if (windows || mac) assert.deepEqual(focus, new Set(['/focus','/blur']))
  else assert(focus.has('/input'))
  assert.doesNotMatch(readFileSync(join(screens,'smoke.log'),'utf8'), /panicked|panic at/i)
} finally {
  server.close()
}
