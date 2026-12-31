// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { createApp, h, ref } from 'vue'
import ToggleSwitch from './src/components/ToggleSwitch.vue'
import FormField from './src/components/FormField.vue'
import A2uiNode from './src/components/a2ui/A2uiNode.vue'
import { fieldClass } from './src/utils/formStyles.js'

const { dark, checked, label, specimen, state, value, description } = window.sample
document.documentElement.classList.toggle('dark', dark)
const stage = document.querySelector('#app')
stage.style.cssText = 'display:grid;place-items:center;height:100vh;background:' + (dark ? '#18181b' : '#fff')

function mount() {
  if (specimen === 'A009') {
    const components = new Map([['rule', { component: 'Divider', axis: state }]])
    return () => h('div', { style: 'display:flex;width:144px;height:48px;align-items:flex-start' },
      [h(A2uiNode, { id: 'rule', ctx: { surface: { components } } })])
  }
  if (specimen === 'C046') {
    const readonly = state === 'readonly'
    const size = readonly ? 'form' : state
    return () => h(FormField, { label, style: 'width:160px' }, {
      default: ({ id, describedBy, invalid }) => h('input', {
        id, value, readonly, 'aria-describedby': describedBy, class: fieldClass(invalid, { size, readonly }),
      }),
      description: () => description,
    })
  }
  const on = ref(checked)
  return () => h(ToggleSwitch, {
    'aria-label': label, modelValue: on.value,
    'onUpdate:modelValue': next => { on.value = next },
  })
}

if (specimen === 'providers') {
  const { resolveProviders } = await import('./providers.mjs')
  window.providers = await resolveProviders()
} else createApp({ setup: mount }).mount(stage)
await document.fonts.ready
window.ready = true
