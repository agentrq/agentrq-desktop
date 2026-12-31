// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Run outside the application so an abort, early exit or stalled UI fails CI.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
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
copyFileSync(new URL('../tauri/src-tauri/icons/64x64.png', import.meta.url), 'sample.png')
writeFileSync('sample.html', '<h1>Local HTML preview</h1>')
let pdf = '%PDF-1.4\n', xref = 'xref\n0 5\n0000000000 65535 f \n'
const stream = '0 0.5 0.9 rg 30 30 140 140 re f\n'
for (const [i, body] of ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>',
  '<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]/Resources<<>>/Contents 4 0 R>>',
  `<</Length ${stream.length}>>\nstream\n${stream}endstream`].entries()) {
  xref += String(pdf.length).padStart(10, '0') + ' 00000 n \n'
  pdf += `${i + 1} 0 obj\n${body}\nendobj\n`
}
writeFileSync('sample.pdf', pdf + xref + 'trailer\n<</Root 1 0 R/Size 5>>\nstartxref\n' + pdf.length + '\n%%EOF\n')

const verified = new Set()
const focus = new Set()
const server = createServer(async (req, res) => {
  const path = req.url
  log(req.method + ' ' + path + '\n')
  let body = ''
  for await (const chunk of req) body += chunk
  if (path === '/focus' || path === '/blur' || path === '/input') focus.add(path)
  if (path === '/' || path === '/provider') {
    res.setHeader('Content-Type', 'text/html')
    return res.end(path === '/' ? `<h1>Side panel</h1><input autofocus>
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
  if (path === '/api/v1/auth/user') {
    const method = req.headers.cookie?.match(/\bat=(provider|password)\b/)?.[1]
    if (!method) res.statusCode = 401
    else {
      verified.add(method)
      return res.end('{"id":"demo","name":"Preview"}')
    }
  }
  if (path === '/api/v1/auth/refresh') res.statusCode = 401
  res.end('{}')
})
server.listen(0, '127.0.0.1')
await once(server, 'listening')

function engines(label) {
  const list = windows ? execFileSync('powershell.exe', ['-NoProfile', '-Command',
    'Get-Process msedgewebview2 -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Id) $($_.Name)" }; exit 0'])
    : execFileSync('ps', ['-axo', 'pid=,comm='])
  const rows = list.toString().split(/\r?\n/).filter(s => /msedgewebview2|WebKit(Web|Network|GPU)|com\.apple\.WebKit\./i.test(s))
  log(label + ' engines ' + JSON.stringify(rows) + '\n')
  return rows
}
const baseline = new Set(engines('before'))
async function drained() {
  for (let i = 0; i < 30; i++) {
    if (engines('after').every(row => baseline.has(row))) return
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
}

try {
  for (const phase of ['start', 'restart', 'password', 'provider']) {
    const demo = ['start','restart'].includes(phase)
    const root = join(dir, demo ? 'demo' : phase)
    const panic = join(root, 'logs', 'panic.log')
    log('launch ' + phase + '\n')
    const child = spawn(app, demo ? ['--demo'] : [], { env: { ...process.env,
      AGENTRQ_SERVER_URL: 'http://127.0.0.1:' + server.address().port,
      AGENTRQ_PREVIEW_SMOKE_DIR: root, AGENTRQ_SMOKE_PHASE: phase } })
    child.stderr.on('data', log)
    child.stdout.on('data', log)
    const done = once(child, 'close')
    try {
      const until = Date.now() + (phase === 'start' ? 210000 : 60000)
      while (child.exitCode === null && !child.signalCode) {
        assert(Date.now() < until, phase + ' timed out')
        assert(!existsSync(panic), 'panic logged')
        if (existsSync('capture')) {
          const name = readFileSync('capture','utf8')
          if (!name) continue
          log('capture ' + name + '\n')
          if (name === 'browser') assert(engines('open').some(row => !baseline.has(row)))
          if (name === 'closed' || name === 'provider') await drained()
          if (!windows && !mac && name === 'browser') {
            const bounds = execFileSync('xdotool', ['search','--name','AgentRQ Preview','getwindowgeometry','--shell']).toString()
            const [x,y,w] = ['X','Y','WIDTH'].map(k => Number(bounds.match(new RegExp(k + '=(\\d+)'))[1]))
            execFileSync('xdotool', ['mousemove',String(x+w-230),String(y+130),'click','1','type','guest'])
          }
          screenshot(name)
          unlinkSync('capture')
        }
        await sleep(150)
      }
      assert.equal((await done)[0], 0, phase + ' crashed')
      assert(!existsSync(panic), 'panic at shutdown')
      assert(existsSync(phase + '.done'), phase + ' exited early')
      if (!demo) assert(verified.has(phase))
      await drained()
    } finally {
      child.kill()
      if (existsSync(panic)) log(readFileSync(panic))
    }
  }
  if (windows || mac) assert.deepEqual(focus, new Set(['/focus','/blur']))
  else assert(focus.has('/input'))
  assert.equal(readFileSync('restart.bounds','utf8'), readFileSync('start.bounds','utf8'))
  assert.doesNotMatch(readFileSync(join(screens,'smoke.log'),'utf8'), /panicked|panic at/i)
} finally {
  server.close()
}
