// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { archive, desktop, git } from '../capture/archive.mjs'

const base = resolve(process.argv[2])
function pins(ref) {
  const sha = git(desktop, 'rev-parse', ref)
  const pin = name => git(desktop, 'rev-parse', sha + ':src/' + name)
  return { desktop: sha, core: pin('agentrq'), pro: pin('agentrq-pro') }
}
const upstream = name => git(join(desktop, 'src', name), 'rev-parse', 'origin/main')
const versions = { pins: pins('HEAD') }
if (!process.argv.includes('--pins-only')) {
  versions.main = pins('origin/main')
  versions.preview = { desktop: null, core: upstream('agentrq'), pro: upstream('agentrq-pro') }
}

// Fail on source drift. Only the disposable archives contain these timing hooks.
for (const [track, source] of Object.entries(versions)) {
  const root = archive(base, track, source)
  for (const file of ['entry.mjs', '../capture/vite.capture.mjs']) {
    copyFileSync(new URL(file, import.meta.url), join(root, file.split('/').at(-1)))
  }
  const mark = (file, pattern, name) => {
    const path = join(root, 'src', file)
    const code = readFileSync(path, 'utf8')
    assert.equal(code.match(pattern)?.length, 1, file)
    writeFileSync(path, code.replace(pattern, '$&;' + (file === 'App.vue' ? 'benchPhase(' : 'window.phase(') + name + ');'))
  }
  mark('composables/useAgentDraft.js', /draft\.value = (?:next|applyDraftFrame\(draft.value, event.payload\))$/gm, "'event-' + event.payload.seq")
  mark('views/TaskDetailView.vue', /task\.value = kept .* : tRes.task;/g, "'task-' + tRes.task.id")
  mark('views/TaskListView.vue', /tasks\.value = params.offset === 0 .*;/g, "'list'")
  mark('views/KanbanBoardView.vue', /fetched.forEach\(upsert\);/g, "'board'")
  mark('App.vue', /@click="isCollapsed = !isCollapsed/g, "'sidebar'")
  mark(track === 'preview' ? 'composables/useFoldedRows.js' : 'components/SidebarWorkspaces.vue',
    /(?:collapsedGroups|folded)\.value = next$/gm, "'forks'")
}
writeFileSync(join(base, 'sources.json'), JSON.stringify(versions, null, 2))
