// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Evaluate in the reference window via WebDriver after a fixture settles.
// Never collect user text, input values, tokens, query strings or real IDs.
export function observe() {
  const root = document.querySelector('#app').__vue_app__
  const names = new Set()
  function visit(vnode) {
    if (vnode.component) {
      const type = vnode.component.type
      if (type.__name || type.name) names.add(type.__name || type.name)
      visit(vnode.component.subTree)
    } else if (Array.isArray(vnode.children)) {
      for (const child of vnode.children) if (child) visit(child)
    }
  }
  visit(root._container._vnode)
  const controls = [...document.querySelectorAll(
    'a,button,input,textarea,select,summary,[role],[tabindex],[contenteditable]'
  )].filter(el => el.getClientRects().length).map(el => ({
    tag: el.localName,
    role: el.getAttribute('role'),
    type: el.getAttribute('type'),
    focused: el === document.activeElement,
    states: [...el.attributes].filter(a =>
      /^(disabled|readonly|checked|aria-(pressed|checked|expanded|selected|disabled|busy|invalid))$/.test(a.name)
    ).map(a => [a.name, a.value]),
  }))
  return {
    matched: root.config.globalProperties.$route?.matched.map(r => r.path) ?? [],
    mounted: [...names].sort(),
    controls,
  }
}
