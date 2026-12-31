// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

/**
 * The init script of every page in the side panel: `desktop/src/preload/panel.js`
 * for the Tauri guest, which may call no command (Tauri's IPC object is there,
 * as in every webview, and refuses it).
 *
 * Run before the page's own scripts, in every frame. A frame gets only the
 * notification answer below. The rest is for the top frame.
 *
 * On WebView2, which shows the shell a key before the page sees it, every
 * page also tells the shell when it left a key unhandled, so that a menu key
 * runs only then, as in Electron.
 *
 * The shell fills __NO_NOTIFICATIONS__ on
 * macOS WKWebView can never show a site's notification, nor ask the person,
 * so a site, and each of its frames, is told it is denied (by the
 * Permissions API too) rather than left at a "default" that no answer ever
 * follows.
 */
;(() => {
  const webview2 = __WEBVIEW2__
  const Notify = window.Notification
  if (__NO_NOTIFICATIONS__ && typeof Notify === 'function') {
    Object.defineProperty(Notify, 'permission', { get: () => 'denied', enumerable: true, configurable: false })
    Object.defineProperty(Notify, 'requestPermission', {
      value: (callback) => {
        if (typeof callback === 'function') callback('denied')
        return Promise.resolve('denied')
      },
      writable: false,
      configurable: false,
    })
  }
  const permissions = window.navigator?.permissions
  if (__NO_NOTIFICATIONS__ && typeof permissions?.query === 'function') {
    const query = permissions.query.bind(permissions)
    const denied = Object.freeze({
      name: 'notifications',
      state: 'denied',
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      dispatchEvent: () => false,
    })
    Object.defineProperty(permissions, 'query', {
      value: (descriptor) => (descriptor?.name === 'notifications' ? Promise.resolve(denied) : query(descriptor)),
      writable: false,
      configurable: false,
    })
  }
  if (window.top !== window) return
  if (webview2 && window.chrome?.webview) {
    const say = window.chrome.webview.postMessage.bind(window.chrome.webview)
    const later = window.setTimeout.bind(window)
    window.addEventListener(
      'keydown',
      (e) => {
        if (!e.isTrusted || e.isComposing) return
        if (!(e.ctrlKey || e.altKey || e.metaKey || /^F\d+$/.test(e.key))) return
        // After every listener of the page has had it.
        later(() => {
          if (!e.defaultPrevented) say(`agentrq-panel-key:${String(e.key).toLowerCase()}`)
        }, 0)
      },
      true
    )
  }
})()
