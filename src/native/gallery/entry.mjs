// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { createApp, h, ref } from 'vue'
import ToggleSwitch from './src/components/ToggleSwitch.vue'

const { dark, checked, label } = window.sample
document.documentElement.classList.toggle('dark', dark)
const stage = document.querySelector('#app')
stage.style.cssText = 'display:grid;place-items:center;height:100vh;background:' + (dark ? '#18181b' : '#fff')
const value = ref(checked)
createApp({
  render: () => h(ToggleSwitch, {
    'aria-label': label, modelValue: value.value,
    'onUpdate:modelValue': next => { value.value = next },
  }),
}).mount(stage)
window.ready = true
