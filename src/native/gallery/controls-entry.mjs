// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { createApp, h, ref } from 'vue'
import { createPinia } from 'pinia'
import * as styles from './src/utils/formStyles.js'
import Switch from './src/components/ToggleSwitch.vue'
import Segments from './src/components/SegmentedControl.vue'
import Avatar from './src/components/OwnerAvatar.vue'
import Picker from './src/components/ItemPicker.vue'
import Tools from './src/components/TaskOptionsTools.vue'

const upstream = import.meta.glob('./src/components/{AssigneeIcon,SidebarTaskMark}.vue',
  { eager: true, import: 'default' })
const Assignee = upstream['./src/components/AssigneeIcon.vue']
const Mark = upstream['./src/components/SidebarTaskMark.vue']
const { theme, state, panel, count = 12 } = window.sample
const dark = theme === 'dark'
document.documentElement.classList.toggle('dark', dark)
const root = document.querySelector('#app')
root.style.cssText = 'height:100vh;color:var(--ink);font-size:12px;line-height:16px;background:' +
  (dark ? '#18181b' : '#fff')
const disabled = state === 'disabled'
// An unrelated control rerender must preserve edits and independent choices.
const fields = Array(4).fill('Example')
const chosen = state === 'selected'
const files = ref(chosen)
const notifications = ref(chosen)
const buttons = ['PRIMARY', 'SECONDARY', 'CANCEL', 'ICON', 'DANGER', 'QUIET_DANGER',
  'CHAT_PRIMARY', 'CHAT_SECONDARY', 'CHAT_DANGER', 'COMPACT_PRIMARY', 'COMPACT_SECONDARY']
const labels = ['Save', 'Edit', 'Cancel', 'Actions', 'Delete', 'Deny', 'Send', 'Later', 'Deny', 'Open', 'Close']
const tones = ['ongoing', 'stalled', 'blocked', 'pending', 'notstarted', 'completed', 'idle']
const items = Array.from({ length: count }, (_, i) => ({
  value: String(i), label: i === 1 ? 'A very long workspace name that must truncate' : 'Workspace ' + (i + 1),
  ...(Assignee && i === 1 && { detail: 'Assigned to a workspace member' }),
}))
const value = ref('0'), extra = ref('')
const blockers = ref([])
window.setBlockers = n => {
  blockers.value = Array.from({ length: n }, (_, i) => ({
    id: 'task-' + i, title: 'Task ' + (i + 1), status: 'notstarted',
  }))
}
const opts = {
  events: ref([]), workflows: ref([]), assignee: ref('human'), scheduleType: ref('none'), blockers,
  completionTriggerLabel: ref(''), selectedEventId: ref(''), selectedWorkflowId: ref(''),
  addBlocker: task => blockers.value.push(task),
  processFiles: files => { window.files = Array.from(files, f => f.name) },
}
function at(x, y, child, style = '', attrs = {}) {
  return h('div', { style: 'position:absolute;display:flex;align-items:center;left:' + x +
    'px;top:' + y + 'px;' + style, ...attrs }, child)
}
function dots(size) {
  return h('svg', { width: size, height: size, viewBox: '0 0 24 24', fill: 'currentColor' },
    [5, 12, 19].map(cx => h('circle', { cx, cy: 12, r: 1.75 })))
}
function picker(tool = false) {
  return h(Picker, {
    modelValue: value.value, 'onUpdate:modelValue': v => { value.value = v },
    ariaLabel: 'Workspace', items, disabled, tool, chosen,
    extra: [{ label: 'Blocked', value: 'blocked' }], extraValue: extra.value,
    'onUpdate:extraValue': v => { extra.value = v },
  }, tool ? { default: () => dots(14) } : {})
}
function specimens() {
  if (panel === 'wait') {
    return at(16, 0, [h(Tools, { opts, workspaceId: 'demo' },
      state === 'slot' ? { 'after-assignee': () => h('span', { id: 'after' }, 'After') } : {})],
    'top:auto;bottom:28px;right:16px;container-type:inline-size;gap:4px;flex-wrap:wrap', { 'data-input-box': '' })
  }
  if (panel === 'tool') return at(16, 0, [picker(true)], 'top:auto;bottom:28px;right:16px', { 'data-input-box': '' })
  return [
    ...buttons.map((kind, i) => at(16 + (i % 2) * 144, 12 + Math.floor(i / 2) * 48,
      [h('button', {
        class: [styles[kind + '_BUTTON'], i === 3 && styles.SECONDARY_COLORS],
        id: 'b' + i, disabled: disabled || state === 'loading', 'aria-label': labels[i],
        'aria-busy': state === 'loading' || undefined, style: i === 3 ? '' : 'width:132px',
      }, i === 3 ? dots(20) : state === 'loading' ? 'Saving…' : labels[i])])),
    at(16, 302, [h('label', { for: 'form', class: styles.LABEL }, 'Workspace')]),
    ...['form', 'compact', 'chat', 'readonly'].map((size, i) =>
      at(16 + i % 2 * 144, i < 2 ? 324 : 376, [h('input', {
        id: size, value: fields[i], onInput: e => { fields[i] = e.target.value }, 'aria-label': i ? size : undefined,
        disabled: disabled || state === 'answered', readonly: i === 3,
        'aria-invalid': state === 'error',
        class: styles.fieldClass(state === 'error', { size: i === 3 ? 'form' : size,
          readonly: i === 3, answered: state === 'answered' }),
      })], 'width:132px')),
    at(16, 422, [h('span', { class: state === 'error' ? styles.ERROR : styles.HELP },
      state === 'error' ? 'Required' : 'Choose a name')]),
    at(16, 452, [h('input', { id: 'check', type: 'checkbox', disabled, defaultChecked: chosen,
      style: 'width:16px;height:16px', 'aria-label': 'Remember' })]),
    at(52, 448, [h(Switch, { modelValue: notifications.value, disabled, 'aria-label': 'Notifications',
      'onUpdate:modelValue': v => { notifications.value = v } })]),
    at(116, 452, [h('a', { href: '#help', style: 'text-decoration:underline' }, 'Help')]),
    ...['COUNT_BADGE', 'ALERT_BADGE'].map((kind, i) => at(170 + i * 30, 452,
      [h('span', { class: styles[kind] }, '3')])),
    ...['xs', 'sm', 'md'].map((size, i) => at(230 + i * 24, 448, [h(Avatar, {
      size, owner: [null, { email: 'sam@example.org' }, { name: 'Ada' }][i],
    })], 'height:24px')),
    at(16, 484, [h(Segments, { chat: true, modelValue: files.value, 'aria-label': 'View',
      'onUpdate:modelValue': v => { files.value = v },
      options: [{ label: 'Chat', value: false, disabled }, { label: 'Files', value: true, disabled }] })]),
    at(16, 528, [picker()], 'width:192px'),
    Assignee && at(16, 576, [
      ...[undefined, true, false].map(human => h(Assignee, { human, class: 'size-3.5' })),
      ...tones.map(tone => h(Mark, { tone })),
    ], 'gap:10px'),
    Assignee && at(16, 604, [h('button', { 'aria-label': 'Task actions', id: 'actions',
      class: [styles.SIDEBAR_ROW_BUTTON, 'right-1'] }, dots(14))],
    'height:28px;width:260px', { class: 'group/row' }),
  ]
}
const app = createApp({ render: specimens })
app.use(createPinia())
app.directive('click-outside', { mounted() {} })
app.mount(root)
await document.fonts.ready
window.ready = true
