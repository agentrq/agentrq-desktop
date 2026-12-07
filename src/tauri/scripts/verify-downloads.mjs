// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

/**
 * End-to-end check of a download in the main window: the file is saved, the
 * page is told where, and "Show in folder" asks the file manager for it.
 *
 * The unit tests cover where a download went and the toast it makes, but not
 * the path between them: the webview's download handler, the event and the
 * reveal command. That path only exists inside a running window, and without
 * the handler WKWebView saves nothing at all.
 *
 * The download is what the attachment preview's Download button does: an
 * `<a download>` on a blob URL, clicked. Needs no backend: the app is pinned
 * to a server that is not there and lands on the login screen, which is
 * enough, because the toast is shown above every route.
 *
 * Linux only: there the Downloads folder is the one `user-dirs.dirs` names, so
 * the run saves into a folder of its own, and the file manager is a stand-in
 * on a private bus (see lib/shell-stub.mjs). Elsewhere a run would write into
 * the real Downloads folder of whoever ran it.
 *
 *   npm run verify:downloads
 */
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { launchApp } from './lib/app.mjs'
import { printResults, runVerify, skip, summarize } from './lib/report.mjs'
import { stubShell } from './lib/shell-stub.mjs'
import { waitFor } from './lib/webdriver.mjs'

// Nothing listens on port 1.
const NO_SERVER = 'http://127.0.0.1:1'
// No space: some WebKitGTK releases, CI's among them, save a suggested
// `a b.txt` as `a_b.txt`.
const NAME = 'verify-report.txt'
const BODY = 'saved by verify-downloads\n'

/** Save `body` as `name`, as `downloadAttachment` does. */
const download = (name, body) => `(() => {
  const url = URL.createObjectURL(new Blob([${JSON.stringify(body)}], { type: 'text/plain' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = ${JSON.stringify(name)};
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 40000);
})()`

/** The text of every toast on screen. */
const TOASTS = `[...document.querySelectorAll('.toast')].map((t) => t.innerText.replace(/\\s+/g, ' ').trim())`

/** Click the toast that mentions `text`; whether there was one. */
const clickToast = (text) => `(() => {
  const toast = [...document.querySelectorAll('.toast.clickable')].find((t) => t.innerText.includes(${JSON.stringify(text)}));
  toast?.click();
  return Boolean(toast);
})()`

const results = []
const record = (name, pass, detail) => results.push({ name, pass, detail })

let app
let dir
let shell

await runVerify(
  async () => {
    if (process.platform !== 'linux') {
      const why = 'only Linux lets a run choose its Downloads folder'
      const skipped = [skip('a download is saved, announced and revealed', why)]
      printResults('downloads, in a real window', skipped)
      return summarize([], skipped)
    }

    dir = await mkdtemp(join(tmpdir(), 'agentrq-downloads-'))
    const home = join(dir, 'home')
    const saved = join(dir, 'Downloads')
    await mkdir(home)
    await mkdir(saved)
    // launchApp points XDG_CONFIG_HOME at `home`, where the webview looks up
    // the Downloads folder.
    await writeFile(join(home, 'user-dirs.dirs'), `XDG_DOWNLOAD_DIR="${saved}"\n`)

    shell = await stubShell()
    app = await launchApp({ serverUrl: NO_SERVER, home, env: shell.env })
    const { session } = app
    await session.waitForPage('the app to mount', "!!window.agentrq && !!document.querySelector('#app')?.children.length")
    await session.waitForPage('the login screen', "location.pathname === '/login'")

    const bridge = await session.evaluate(
      "typeof window.agentrq?.downloads?.onFinished === 'function' && typeof window.agentrq?.downloads?.reveal === 'function'"
    )
    record('the bridge exposes downloads.onFinished and downloads.reveal', bridge === true, String(bridge))

    /** The toast saying `text`, once one does; every toast when the wait runs out. */
    const toast = async (text) => {
      let last = []
      await waitFor(`a toast saying ${text}`, async () => (last = await session.evaluate(TOASTS)).some((t) => t.includes(text)), {
        timeout: 10000,
      }).catch(() => {})
      return last.find((t) => t.includes(text)) ?? JSON.stringify(last)
    }

    const first = join(saved, NAME)
    await session.evaluate(download(NAME, BODY))
    const told = await toast(`Downloaded ${NAME}`)
    record('the page says the file was downloaded', told.includes(`Downloaded ${NAME}`), told)
    record('and where it went', told.includes(first), told)
    // The link line is upper-cased by CSS, which innerText follows.
    record('and offers to show it', told.toLowerCase().includes('show in folder'), told)
    const body = await readFile(first, 'utf-8').catch((err) => `unreadable: ${err.message}`)
    record('the file is in the Downloads folder, whole', body === BODY, JSON.stringify(body))

    // A second file of the same name is numbered, not written over.
    const second = join(saved, 'verify-report (1).txt')
    await session.evaluate(download(NAME, 'again\n'))
    const numbered = await toast('Downloaded verify-report (1).txt')
    record('a second file of that name is numbered', numbered.includes(second), numbered)
    record('and the first is left alone', (await readFile(first, 'utf-8').catch(() => '')) === BODY, first)

    if (shell.reveals) {
      const clicked = await session.evaluate(clickToast(first))
      const shown = pathToFileURL(first).href
      const asked = await waitFor('the file manager to be asked', async () => (await shell.reveals()).includes(shown), {
        timeout: 5000,
      }).catch(() => false)
      record('"Show in folder" asks the file manager for that file', clicked && asked === true, JSON.stringify(await shell.reveals()))
      printResults('downloads, in a real window', results)
      return summarize(results)
    }
    const skipped = [skip('"Show in folder" asks the file manager for that file', shell.whyNoReveals)]
    printResults('downloads, in a real window', [...results, ...skipped])
    return summarize(results, skipped)
  },
  async () => {
    await app?.close()
    await shell?.stop()
    if (dir) await rm(dir, { recursive: true, force: true })
  }
)
