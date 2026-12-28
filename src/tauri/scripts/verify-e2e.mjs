// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

/**
 * End-to-end check of the app's proxy against a real AgentRQ backend, on the
 * Tauri build: the Tauri twin of desktop/scripts/verify-e2e.mjs, with the same
 * checks in the same order.
 *
 * The bundled renderer loads, an unauthenticated request is rejected,
 * root-token login through the proxy stores the `at` cookie in the profile's
 * jar, the following authenticated call replays it, and the SSE stream connects.
 *
 * The app is the real debug build, pinned to a scratch backend with
 * AGENTRQ_SERVER_URL as a user would pin it, and driven by `tauri-driver`.
 * Where the Electron script stands in for the shell with its own IPC handlers,
 * the real shell answers here.
 *
 *   npm run verify:e2e
 *
 * To use a server of your own: AGENTRQ_SERVER_URL=http://localhost:3999
 * AGENTRQ_ROOT_TOKEN=... npm run verify:e2e
 */
import { launchApp } from './lib/app.mjs'
import { startBackend } from './lib/backend.mjs'
import { printResults, runVerify, skip, summarize } from './lib/report.mjs'

let backend
let app

// What the page shows. It changes nothing, so it can run again.
const PAGE_CHECKS = `(() => {
  const out = [];
  const record = (name, pass, detail) => out.push({ name, pass, detail });

  // The SPA itself must have booted from the bundled assets.
  record('renderer mounted', !!document.querySelector('#app')?.children.length,
    document.querySelector('#app')?.children.length + ' child nodes');

  // The shared auth guard ran and redirected: proof that the frontend's own
  // route table and navigation guard are driving this window, over
  // createWebHistory on the app:// origin.
  record('shared auth guard routed to /login', location.pathname === '/login', 'at ' + location.pathname);

  // Tailwind's source detection is rooted at the build, and a wrong root
  // silently drops every utility — the DOM looks correct and the app renders
  // unstyled. Assert a computed style, not just presence.
  const styled = getComputedStyle(document.body).fontFamily.includes('Inter')
    || document.styleSheets.length > 0;
  const probe = document.createElement('div');
  probe.className = 'rounded-3xl';
  document.body.appendChild(probe);
  const radius = getComputedStyle(probe).borderRadius;
  probe.remove();
  record('stylesheet is applied', parseFloat(radius) > 0, 'rounded-3xl -> ' + radius);

  // The desktop bridge is visible to the renderer, with every surface the
  // shell needs to reach it.
  const bridge = window.agentrq ?? {};
  const expected = ['connection', 'notifications', 'navigation', 'theme', 'updates'];
  const surfaces = expected.filter((k) => bridge[k]);
  record('desktop bridge exposed', bridge.isDesktop === true && surfaces.length === expected.length,
    'platform ' + bridge.platform + ', surfaces: ' + surfaces.join(', '));

  return out;
})()`

// What goes over the proxy. It signs in, so it runs once.
const apiChecksFor = (rootToken) => `(async () => {
  const out = [];
  const record = (name, pass, detail) => out.push({ name, pass, detail });

  // Relative URL, exactly as src/api.js writes it — no absolute server URL anywhere.
  const anon = await fetch('/api/v1/auth/user');
  record('unauthenticated /auth/user is 401', anon.status === 401, 'status ' + anon.status);

  const login = await fetch('/api/v1/auth/root/login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ rootToken: ${JSON.stringify(rootToken)} }),
  });
  record('root login succeeds through proxy', login.ok, 'status ' + login.status);

  // Passes only if Set-Cookie landed in the main-process jar and was replayed.
  const me = await fetch('/api/v1/auth/user');
  const body = me.ok ? await me.json() : null;
  record('cookie replayed on next call', me.status === 200, 'status ' + me.status + (body ? ' user=' + (body.email ?? body.id ?? 'ok') : ''));

  const ws = await fetch('/api/v1/workspaces');
  record('authenticated API call works', ws.status === 200, 'status ' + ws.status);

  // The live-update transport, now against the real backend through the proxy.
  const sse = await new Promise((resolve) => {
    const es = new EventSource('/api/v1/events/stream');
    const wait = Number(${JSON.stringify(process.env.AGENTRQ_SSE_TIMEOUT_MS ?? "6000")});
    const timer = setTimeout(() => { es.close(); resolve({ pass: false, detail: "no open within " + wait + "ms" }); }, wait);
    es.onopen = () => { clearTimeout(timer); es.close(); resolve({ pass: true, detail: 'stream opened' }); };
    es.onerror = () => { clearTimeout(timer); es.close(); resolve({ pass: false, detail: 'connection error' }); };
  });
  record('SSE stream connects through proxy', sse.pass, sse.detail);

  // Exercise the bundled HTML attachment frame through WebKit's navigation
  // policy. Only the inner srcdoc can acknowledge that it actually loaded.
  const preview = await new Promise((resolve) => {
    const frame = document.createElement('iframe');
    frame.sandbox = 'allow-scripts';
    frame.src = '/drawers/html.html';
    const timer = setTimeout(() => finish(false), 10000);
    function finish(pass) {
      clearTimeout(timer);
      window.removeEventListener('message', receive);
      frame.remove();
      resolve(pass);
    }
    function receive(event) {
      if (event.source === frame.contentWindow && event.data?.type === 'ready') {
        const html = '<script>top.postMessage("preview-loaded", "*")</script>';
        event.source.postMessage({ type: 'draw', html }, '*');
      } else if (event.data === 'preview-loaded' && event.origin === 'null') {
        finish(true);
      }
    }
    window.addEventListener('message', receive);
    document.body.appendChild(frame);
  });
  record('HTML attachment loads inside its sandbox', preview, preview ? 'loaded' : 'no reply');

  record('no update banner before there is an update',
    !document.body.textContent.includes('A new version of AgentRQ is available'),
    'banner absent');

  return out;
})()`

// Electron drives the update banner by sending the status event itself. Here
// the shell owns that event, and the page cannot emit one (the capability
// grants listen only), so the banner can be raised only by a real update.
const UPDATE_SKIPPED = [
  skip(
    'a ready update raises the shared update banner',
    'needs an update feed the shell can verify; the page cannot emit the status event'
  ),
]

// The page a check reads: booted, routed to /login and given the bridge.
const SETTLED = "location.pathname === '/login' && !!document.querySelector('#app')?.children.length && window.agentrq?.isDesktop === true"

// What a reload in flight leaves empty for a moment (#21, Nov 2026 CI).
const PAGE_STATE = ['renderer mounted', 'desktop bridge exposed']

await runVerify(
  async () => {
    backend = await startBackend()
    app = await launchApp({ serverUrl: backend.url })
    const { session } = app

    // The SPA boots, then its router guard sends a signed-out visitor to /login.
    await session.waitForPage('the shared auth guard to route to /login', SETTLED)

    let page = await session.evaluate(PAGE_CHECKS)
    // On CI the window was sometimes caught reloading just after it settled:
    // wait for it to settle again and read the page once more. A broken
    // renderer fails both times. Only the page checks repeat: the API checks
    // sign in, and a second run would find the visitor already signed in.
    if (page.some((r) => PAGE_STATE.includes(r.name) && !r.pass)) {
      console.log('page was reloading during the checks: checking once more')
      await session.waitForPage('the page to settle again', SETTLED)
      page = await session.evaluate(PAGE_CHECKS)
    }
    const results = [...page, ...(await session.evaluate(apiChecksFor(backend.rootToken)))]
    printResults(`app proxy against ${backend.url}`, [...results, ...UPDATE_SKIPPED])
    return summarize(results, UPDATE_SKIPPED)
  },
  async () => {
    await app?.close()
    await backend?.stop()
  }
)
