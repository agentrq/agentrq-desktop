// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { SWITCH, SWITCH_KNOB } from './src/utils/formStyles.js'

const { dark, checked, label } = window.sample
document.documentElement.classList.toggle('dark', dark)
const stage = document.querySelector('#app')
stage.style.cssText = 'display:grid;place-items:center;height:100vh;background:' + (dark ? '#18181b' : '#fff')
const control = document.createElement('button')
control.className = SWITCH
control.role = 'switch'
control.setAttribute('aria-label', label)
control.setAttribute('aria-checked', String(checked))
const knob = document.createElement('span')
knob.className = SWITCH_KNOB
control.append(knob)
stage.append(control)
window.ready = true
