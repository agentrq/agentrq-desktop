// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { createApp, h } from 'vue'
import Fork from './src/components/ForkIcon.vue'
import Markdown from './src/components/MarkdownBody.vue'
import ExportData from './src/components/ExportData.vue'
import * as styles from './src/utils/formStyles.js'

// These components do not exist at the two desktop revisions.
const preview = import.meta.glob('./src/components/{SidebarTaskRow,SidebarTaskMark,AssigneeIcon}.vue',
  { eager: true, import: 'default' })
const Row = preview['./src/components/SidebarTaskRow.vue']
const Mark = preview['./src/components/SidebarTaskMark.vue']
const Assignee = preview['./src/components/AssigneeIcon.vue']
const { track, theme } = window.sample
const tones = ['ongoing', 'stalled', 'blocked', 'pending', 'notstarted', 'completed', 'idle']
document.documentElement.classList.toggle('dark', theme === 'dark')
const stage = document.querySelector('#app')
stage.style.cssText = 'height:100vh;padding:16px;color:var(--ink);font-size:12px;line-height:16px;background:' +
  (theme === 'dark' ? '#18181b' : '#fff')

function line(y, children, style = '') {
  return h('div', { style: 'position:absolute;left:16px;right:16px;top:' + y + 'px;' + style }, children)
}

function rail() {
  return tones.map((tone, i) => h(Row, {
    tone, first: !i, last: i === tones.length - 1, to: '/task/' + i, label: 'No task',
    task: i === 6 ? '' : i ? tone : 'An ongoing task with a long title that must truncate',
  }, {
    icon: () => h(Fork, { class: 'size-2.5 text-gray-400 dark:text-zinc-500' }),
    menu: () => h('button', { class: [styles.SIDEBAR_ROW_BUTTON, 'right-1'], 'aria-label': tone + ' actions' },
      h('svg', { class: 'w-3.5 h-3.5', fill: 'currentColor', viewBox: '0 0 24 24' },
        [5, 12, 19].map(cx => h('circle', { cx, cy: 12, r: 1.75 })))),
  }))
}

function specimens() {
  const flex = 'display:flex;align-items:center;gap:10px'
  return [
    line(16, ['--accent', '--accent-bg', '--ink', '--quiet', '--line'].map(token =>
      h('span', { 'data-token': token, style: 'width:24px;height:24px;background:var(' + token + ')' })), flex),
    ...[400, 500, 600, 700, 900].map((weight, i) =>
      line(48 + i * 16, 'Inter ' + weight + '  Ag 019  fi → …', 'font-weight:' + weight)),
    ...[400, 700].map((weight, i) =>
      line(128 + i * 16, 'Mono ' + weight + '  ├─ λ 012', 'font-family:"JetBrains Mono",monospace;font-weight:' + weight)),
    line(168, [h(Fork, { style: 'width:14px;height:14px' }), ...(Row ? [
      ...[undefined, true, false].map(human => h(Assignee, { human, class: 'size-3.5 text-gray-500 dark:text-zinc-400' })),
      ...tones.map(tone => h(Mark, { tone })),
    ] : [])], flex),
    line(192, [true, false].map(breaks => h(Markdown, {
      text: 'First line\nNext line', ...(track === 'pins' ? {} : { breaks }),
    })), 'display:grid;grid-template-columns:1fr 1fr'),
    track !== 'pins' && line(256, h(ExportData, { label: 'Export' },
      () => 'Download a copy of your workspace data and settings.')),
    Row && line(360, rail(), 'width:260px'),
  ]
}
const app = createApp({ render: specimens })
app.component('RouterLink', { props: ['to'], render() { return h('a', { href: this.to }, this.$slots.default()) } })
app.mount(stage)
await document.fonts.ready
window.ready = true
