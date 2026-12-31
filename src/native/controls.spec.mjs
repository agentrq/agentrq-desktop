// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { test, expect } from 'vitest'
import { createApp, h } from 'vue'
import { CONTROL_SIZE, fieldClass } from '../agentrq/frontend/src/utils/formStyles.js'
import ExtensionNode from '../agentrq/frontend/src/components/ExtensionNode.vue'
import ModalShell from '../agentrq/frontend/src/components/ModalShell.vue'
import { combinations } from './variants.mjs'
import { observe } from './observe.mjs'

test('F001–F005 preserve the 24 field combinations', () => {
  const variants = new Set()
  for (const size of Object.keys(CONTROL_SIZE)) {
    for (const invalid of [false, true]) {
      for (const readonly of [false, true]) {
        for (const answered of [false, true]) {
          const classes = fieldClass(invalid, { size, readonly, answered })
          expect(classes).toContain(CONTROL_SIZE[size])
          variants.add(classes)
        }
      }
    }
  }
  expect(variants.size).toBe(24)
})

test('C040 renders nested inputs with supplied values and forwards changes', () => {
  const inputs = []
  const children = ['text', 'multiline', 'secret', 'number'].map(input => ({
    type: 'field', input, label: input, key: input,
  }))
  children.push({ type: 'select', key: 'pick', options: [{ label: 'A', value: 'a' }] },
    { type: 'toggle', key: 'on' })
  const tones = ['default', 'muted', 'positive', 'warning', 'critical']
  const node = { type: 'group', children: [
    { type: 'heading', value: 'Title' },
    ...tones.flatMap(tone => ['text', 'badge', 'button'].map(type => ({ type, tone, value: tone, label: tone }))),
    { type: 'rows', items: [{ type: 'row' }, { type: 'row', href: 'https://example.org' }] },
    { type: 'link' }, { type: 'link', href: 'https://example.org' }, { type: 'empty' },
    { type: 'form', children, action: 'save' },
  ] }
  const mount = document.createElement('div')
  document.body.append(mount)
  const app = createApp(() => h(ExtensionNode, {
    node, values: { text: 'draft', pick: 'a', on: true },
    onInput: event => inputs.push(event),
  }))
  app.mount(mount)
  expect(mount.querySelectorAll('a')).toHaveLength(2)
  expect(mount.querySelectorAll('dd')).toHaveLength(2)
  expect(mount.querySelectorAll('button')).toHaveLength(6)
  for (const selector of ['section > span', 'section > p']) {
    const tones = [...mount.querySelectorAll(selector)].slice(0, 5)
    expect(new Set(tones.map(e => e.className)).size).toBe(5)
  }
  const fields = [...mount.querySelectorAll('input,textarea,select')]
  expect(fields.map(field => field.type)).toEqual(['text', 'textarea', 'password', 'number', 'select-one', 'checkbox'])
  expect(fields[0].value).toBe('draft')
  expect(fields[4].value).toBe('a')
  expect(fields[5].checked).toBe(true)
  fields[5].click()
  expect(inputs).toEqual([{ key: 'on', value: false }])
  app.unmount()
  mount.remove()
})

test('the WebDriver probe identifies mounted owners and omits input content', () => {
  const host = document.createElement('div')
  host.id = 'app'
  document.body.append(host)
  const app = createApp({ name: 'Sample', render: () => h('div', [
    h('input', { disabled: true, value: 'private' }), h(() => h('span', 'private')),
  ]) })
  app.mount(host)
  host.querySelector('input').getClientRects = () => [{}]
  expect(observe().matched).toEqual([])
  app.config.globalProperties.$route = { matched: [{ path: '/tasks/:filter' }] }
  const sample = observe()
  expect(sample.matched).toEqual(['/tasks/:filter'])
  expect(sample.mounted).toEqual(['Sample'])
  expect(sample.controls[0].states).toEqual([['disabled', '']])
  expect(JSON.stringify(sample)).not.toContain('private')
  app.unmount()
  host.remove()
})

test('C069, DY006 and TP006 render every flag combination as both a form and a div', () => {
  const flags = Object.keys(ModalShell.props).filter(key => ModalShell.props[key] === Boolean)
  expect(flags).toHaveLength(8)
  const host = document.createElement('div')
  document.body.append(host)
  for (const inputs of combinations(flags)) {
    for (const as of ['div', 'form']) {
      const app = createApp(() => h(ModalShell, { ...inputs, as, title: 'Reference' }, {
        default: () => 'Body', footer: () => 'Actions', icon: () => 'Icon',
      }))
      app.mount(host)
      const card = document.querySelector('.modal-shell-card')
      expect(!!card).toBe(inputs.show)
      if (card) {
        expect(host.contains(card)).toBe(!inputs.teleport)
        expect(card.localName).toBe(as)
        expect(card.textContent).toContain('Body')
        expect(card.textContent.includes('Actions')).toBe(!inputs.panel)
        expect(card.textContent.includes('Icon')).toBe(!inputs.panel)
      }
      app.unmount()
      expect(document.querySelector('.modal-shell-card')).toBeNull()
    }
  }
  host.remove()
})
