// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { afterEach, expect, test, vi } from 'vitest'
import { createApp, h, nextTick } from 'vue'
import ExtensionViewPanel from '../agentrq/frontend/src/components/ExtensionViewPanel.vue'
import CodeText from '../agentrq/frontend/src/components/CodeText.js'
import NoPlanView from '../agentrq-pro/stripe/frontend/views/NoPlanView.vue'
import stripe from '../agentrq-pro/stripe/frontend/index.js'
import { closedAccount } from '../agentrq/frontend/src/utils/closedAccount.js'

// The route matrix covers server flags. Here the same signed-in person
// switches accounts while Stripe is on. Only the two API reads are fixtures.
// Team export has its own API. Isolate it from the account landing check.
vi.mock("../agentrq-pro/stripe/frontend/components/TeamExports.vue", () => ({ default: () => null }))
const account = vi.hoisted(() => ({ id: 'owner', accountId: 'shared' }))
vi.mock('../agentrq/frontend/src/api.js', async original => ({
  ...await original(), fetchUser: async () => account,
}))
vi.mock('../agentrq-pro/authn/frontend/api.js', async original => ({
  ...await original(), fetchAccounts: async () => [
    { accountId: 'owner', role: 'admin' }, { accountId: 'shared', role: 'member' },
  ],
}))

afterEach(() => {
  account.accountId = 'shared'
  stripe.shell.forgetPerson()
  closedAccount.value = null
})

test('AV007, AV008 and DY019 distinguish owner, member and no-plan recovery', async () => {
  const landing = (path, query = {}) => stripe.shell.landing({ path, query })
  const billing = { tab: 'addon-stripe-billing' }
  const organization = { path: '/settings', query: { tab: 'addon-authn-organization' } }
  for (const closed of [false, true]) {
    closedAccount.value = closed ? { pages: ['/billing', '/no-plan'] } : null
    account.accountId = 'shared'
    expect(await landing('/billing')).toEqual(closed ? '/no-plan' : organization)
    expect(await landing('/settings', billing)).toEqual(closed ? '/no-plan' : organization)
    expect(await landing('/no-plan')).toBe(closed ? undefined : '/')
    expect(stripe.accountSettingsTabs).toEqual([])
    account.accountId = 'owner'
    expect(await landing('/billing')).toBeUndefined()
    expect(await landing('/settings', billing)).toBeUndefined()
    expect(await landing('/no-plan')).toBe('/billing')
    expect(stripe.accountSettingsTabs.map(tab => tab.id)).toEqual(['billing'])
  }
  const page = stripe.pages.find(page => page.path === '/no-plan')
  expect((await page.component()).default).toBe(NoPlanView)
  const host = document.createElement('div')
  const app = createApp(NoPlanView)
  app.mount(host)
  expect(host.querySelector('[data-test=no-plan-page]').textContent.trim()).toBe(
    'Your organization has no active plan. An admin can change that.')
  expect(host.querySelector('button, a, input')).toBeNull()
  app.unmount()
})

test('C041 attributes a generated extension form and forwards edit, submit and close', async () => {
  const host = document.createElement('div')
  document.body.append(host)
  const events = []
  const app = createApp(ExtensionViewPanel, {
    view: { owner: 'Workspace tools', title: 'Review changes', nodes: [
      { type: 'form', action: 'review', submit: 'Save review', children: [
        { type: 'field', input: 'text', label: 'Note', key: 'note' },
        { type: 'toggle', label: 'Include tests', key: 'tests' },
      ] },
    ] },
    values: { note: 'Draft', tests: true },
    onInput: e => events.push(e), onSubmit: e => events.push(e), onClose: () => events.push('closed'),
  })
  app.mount(host)
  try {
    const panel = host.querySelector('[data-test=extension-view]')
    expect(panel.querySelector('[data-test=extension-view-owner]').textContent).toContain('Workspace tools')
    const note = panel.querySelector('input[type=text]')
    expect(note.value).toBe('Draft')
    note.value = 'Ready'
    note.dispatchEvent(new Event('input'))
    panel.querySelector('input[type=checkbox]').click()
    const submit = panel.querySelector('[data-test=extension-form-submit]')
    expect(submit.textContent.trim()).toBe('Save review')
    submit.click()
    await nextTick()
    Array.from(panel.querySelectorAll('button')).find(b => b.textContent.trim() === 'Close').click()
    expect(events).toEqual([{ key: 'note', value: 'Ready' }, { key: 'tests', value: false }, 'review', 'closed'])
  } finally {
    app.unmount()
    host.remove()
  }
})

test('JS001 isolates RTL runs and preserves the original command for copying', () => {
  const host = document.createElement('div')
  const text = 'cp ملف src/קובץ'
  const app = createApp(() => h(CodeText, { text }))
  app.mount(host)
  expect(Array.from(host.querySelectorAll('bdi'), el => el.textContent)).toEqual(['ملف', 'קובץ'])
  expect(host.textContent).toBe(text)
  app.unmount()
})
