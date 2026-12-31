// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'

// What `core::side_panel::child::guest_init_script` sends: the text, with the
// placeholder filled.
const SOURCE = readFileSync(new URL('../src/guest/panel.js', import.meta.url), 'utf8')
function run(href, { webview2 = false, noNotifications = false, Notification, navigator, frame = false, chrome, setTimeout = (fn) => fn() } = {}) {
  const url = new URL(href)
  const listeners = []
  const window = {
    location: { protocol: url.protocol, host: url.host, hostname: url.hostname },
    addEventListener: vi.fn((type, listener, capture) => listeners.push({ type, listener, capture })),
    setTimeout,
    chrome,
    listeners,
    Notification,
    navigator,
  }
  window.top = frame ? {} : window
  const script = SOURCE.replaceAll('__WEBVIEW2__', String(webview2)).replaceAll('__NO_NOTIFICATIONS__', String(noNotifications))
  new Function('window', 'location', script)(window, window.location)
  return window
}


describe('the side panel guest init script', () => {
  it('gives a website nothing', () => {
    expect(run('https://a.example/').agentrq).toBeUndefined()
    expect(run('https://notes.example/', { webview2: true }).agentrq).toBeUndefined()
  })

  it('tells a site on macOS it may never notify, and leaves it alone elsewhere', async () => {
    /** WebKit's own: a static getter and method a page can read, as WKWebView has them. */
    const native = () => {
      function Notification() {}
      Object.defineProperty(Notification, 'permission', { get: () => 'default', configurable: true })
      Notification.requestPermission = async () => 'default'
      return Notification
    }
    const mac = run('https://chat.example/', { noNotifications: true, Notification: native() })
    expect(mac.Notification.permission).toBe('denied')
    const told = vi.fn()
    await expect(mac.Notification.requestPermission(told)).resolves.toBe('denied')
    expect(told).toHaveBeenCalledWith('denied')
    await expect(mac.Notification.requestPermission()).resolves.toBe('denied')
    // The page cannot put back the "default" nobody would ever answer.
    expect(() => Object.defineProperty(mac.Notification, 'permission', { get: () => 'default' })).toThrow()
    expect(() => {
      'use strict'
      mac.Notification.requestPermission = async () => 'granted'
    }).toThrow()

    // So does a frame's, and the Permissions API.
    const frame = run('https://chat.example/', { noNotifications: true, frame: true, Notification: native() })
    expect(frame.Notification.permission).toBe('denied')
    await expect(frame.Notification.requestPermission()).resolves.toBe('denied')
    const query = vi.fn(async (descriptor) => ({ name: descriptor.name, state: 'prompt' }))
    const permissions = { query }
    const asked = run('https://chat.example/', { noNotifications: true, frame: true, navigator: { permissions } })
    const status = await asked.navigator.permissions.query({ name: 'notifications' })
    expect(status).toMatchObject({ name: 'notifications', state: 'denied', onchange: null })
    status.addEventListener('change', () => {})
    status.removeEventListener('change', () => {})
    expect(status.dispatchEvent(new Event('change'))).toBe(false)
    expect(Object.isFrozen(status)).toBe(true)
    expect(query).not.toHaveBeenCalled()
    await expect(permissions.query({ name: 'camera' })).resolves.toEqual({ name: 'camera', state: 'prompt' })
    expect(query).toHaveBeenCalledWith({ name: 'camera' })
    expect(() => {
      'use strict'
      permissions.query = async () => ({ state: 'granted' })
    }).toThrow()
    // A webview with no Permissions API keeps having none.
    expect(run('https://chat.example/', { noNotifications: true, navigator: {} }).navigator.permissions).toBeUndefined()

    // Elsewhere the webview answers, through the window's bar.
    const linux = run('https://chat.example/', { Notification: native() })
    expect(linux.Notification.permission).toBe('default')
    await expect(linux.Notification.requestPermission()).resolves.toBe('default')
    const elsewhere = { query }
    run('https://chat.example/', { navigator: { permissions: elsewhere } })
    expect(elsewhere.query).toBe(query)
    // And a webview with no notifications at all keeps having none.
    expect(run('https://chat.example/', { noNotifications: true }).Notification).toBeUndefined()
  })

  it('tells WebView2 which keys the page left unhandled, from the top frame only', () => {
    const postMessage = vi.fn()
    const window = run('https://a.example/', { webview2: true, chrome: { webview: { postMessage } } })
    const [{ type, listener, capture }] = window.listeners
    expect([type, capture]).toEqual(['keydown', true])
    const key = (init) => ({ isTrusted: true, isComposing: false, defaultPrevented: false, ...init })
    listener(key({ key: 'R', ctrlKey: true }))
    listener(key({ key: 'F11' }))
    expect(postMessage.mock.calls).toEqual([['agentrq-panel-key:r'], ['agentrq-panel-key:f11']])
    // Handled by the page, typed, composed, or made by a script.
    listener(key({ key: 'r', ctrlKey: true, defaultPrevented: true }))
    listener(key({ key: 'r' }))
    listener(key({ key: 'r', altKey: true, isComposing: true }))
    listener(key({ key: 'r', metaKey: true, isTrusted: false }))
    expect(postMessage).toHaveBeenCalledTimes(2)
    // Not a frame, not elsewhere, not without the channel.
    for (const options of [
      { webview2: true, frame: true, chrome: { webview: { postMessage } } },
      { webview2: false, chrome: { webview: { postMessage } } },
      { webview2: true },
    ]) {
      expect(run('https://a.example/', options).listeners).toEqual([])
    }
  })

})
