// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

import { addOnNames, agentrqFromPro, excludeFile, externalJs, link } from '../scripts/link-addons.mjs'

let src
// The submodule's info/exclude, as git names it, in the temp folder.
const ignores = () => join(src, 'modules', 'agentrq', 'info', 'exclude')
const linkHere = () => link(src, { exclude: () => ignores() })

// A src folder as a checkout holds it: AgentRQ, and agentrq-pro with two
// add-ons with a frontend, one without, folders that are no add-on, and its
// own agentrq left empty.
function checkout() {
  mkdirSync(join(src, 'agentrq', 'frontend', 'addons'), { recursive: true })
  const pro = join(src, 'agentrq-pro')
  mkdirSync(join(pro, 'agentrq'), { recursive: true })
  writeFileSync(join(pro, 'go.mod'), 'module github.com/agentrq/agentrq-pro\n')
  for (const name of ['webhook', 'projects', 'gocore', 'scripts', 'qa', '.github']) mkdirSync(join(pro, name, 'frontend'), { recursive: true })
  for (const name of ['webhook', 'projects', 'scripts', '.github']) writeFileSync(join(pro, name, 'frontend', 'index.js'), '')
  writeFileSync(join(pro, 'README.md'), '')
  return pro
}

beforeEach(() => {
  src = mkdtempSync(join(tmpdir(), 'link-addons-'))
})

afterEach(() => {
  rmSync(src, { recursive: true, force: true })
})

describe('link-addons', () => {
  it('names the add-ons with a frontend, in order', () => {
    expect(addOnNames(checkout())).toEqual(['projects', 'webhook'])
  })

  it('writes an external.js that lists them, or none', () => {
    expect(externalJs(['projects', 'webhook'])).toBe(
      "// Written by agentrq-desktop's scripts/link-addons.mjs: agentrq-pro's add-ons built in.\n" +
        "import addon0 from './projects/index.js'\n" +
        "import addon1 from './webhook/index.js'\n" +
        'export default [addon0, addon1]\n',
    )
    expect(externalJs([])).toBe("// Written by agentrq-desktop's scripts/link-addons.mjs: agentrq-pro's add-ons built in.\nexport default []\n")
  })

  it("links each add-on's frontend into AgentRQ's, and has git there ignore the links", () => {
    const pro = checkout()
    expect(linkHere()).toEqual(['projects', 'webhook'])
    const addons = join(src, 'agentrq', 'frontend', 'addons')
    // Where each link leads: a junction on Windows holds the absolute path.
    expect(realpathSync(join(addons, 'projects'))).toBe(realpathSync(join(pro, 'projects', 'frontend')))
    expect(realpathSync(join(addons, 'webhook', 'index.js'))).toBe(realpathSync(join(pro, 'webhook', 'frontend', 'index.js')))
    expect(readFileSync(join(addons, 'external.js'), 'utf8')).toBe(externalJs(['projects', 'webhook']))
    expect(readFileSync(ignores(), 'utf8')).toBe('frontend/addons/projects\nfrontend/addons/webhook\n')
  })

  it('links again over its own links, drops a link to an add-on gone, and lists an ignore once', () => {
    const pro = checkout()
    const addons = join(src, 'agentrq', 'frontend', 'addons')
    writeFileSync(join(addons, 'index.js'), 'export default []\n')
    linkHere()
    symlinkSync('/elsewhere', join(addons, 'gone'))
    rmSync(join(pro, 'webhook'), { recursive: true })
    expect(linkHere()).toEqual(['projects'])
    expect(readdirSync(addons).sort()).toEqual(['external.js', 'index.js', 'projects'])
    expect(readFileSync(ignores(), 'utf8')).toBe('frontend/addons/projects\nfrontend/addons/webhook\n')
  })

  it('refuses agentrq-pro not checked out', () => {
    mkdirSync(join(src, 'agentrq-pro'))
    expect(() => linkHere()).toThrow('src/agentrq-pro is not checked out')
  })

  it("finds the submodule's info/exclude, wherever git keeps it", () => {
    const asked = []
    const git = (answer) => (args) => {
      asked.push(args)
      return `${answer}\n`
    }
    expect(excludeFile('/repo/src/agentrq', git('../../.git/modules/src/agentrq/info/exclude'))).toBe(
      join('/repo/src/agentrq', '../../.git/modules/src/agentrq/info/exclude'),
    )
    expect(excludeFile('/repo/src/agentrq', git('/repo/.git/modules/src/agentrq/info/exclude'))).toBe('/repo/.git/modules/src/agentrq/info/exclude')
    expect(asked[0]).toEqual(['-C', '/repo/src/agentrq', 'rev-parse', '--git-path', 'info/exclude'])
  })

  it('asks git itself by default', () => {
    expect(excludeFile(realpathSync('.'))).toMatch(/info[\\/]exclude$/)
  })
})

describe('agentrqFromPro', () => {
  // resolveId as Vite calls it, its this.resolve answering with what it was asked.
  const resolveWith = (plugin, source, importer) =>
    plugin.resolveId.call({ resolve: async (id, from, options) => ({ id, from, options }) }, source, importer)

  it("resolves an add-on's import of agentrq-pro's agentrq to src/agentrq", async () => {
    const plugin = agentrqFromPro('/repo/src/')
    expect(plugin.enforce).toBe('pre')
    const importer = '/repo/src/agentrq-pro/projects/frontend/views/Board.vue?vue&type=script'
    expect(await resolveWith(plugin, '../../../agentrq/frontend/src/composables/useToasts', importer)).toEqual({
      id: '/repo/src/agentrq/frontend/src/composables/useToasts',
      from: importer,
      options: { skipSelf: true },
    })
  })

  it('leaves every other import alone', async () => {
    const plugin = agentrqFromPro('/repo/src')
    const addOn = '/repo/src/agentrq-pro/projects/frontend/index.js'
    expect(await resolveWith(plugin, './views/Board.vue', addOn)).toBeNull()
    expect(await resolveWith(plugin, 'vue', addOn)).toBeNull()
    expect(await resolveWith(plugin, '../../agentrq/frontend/src/api.js', '/repo/src/agentrq/frontend/src/main.js')).toBeNull()
    expect(await resolveWith(plugin, './main.js', undefined)).toBeNull()
  })

  it('works on Windows paths, as Vite names them with forward slashes', async () => {
    const plugin = agentrqFromPro('C:\\a\\src', '\\')
    expect((await resolveWith(plugin, '../../agentrq/frontend/src/api.js', 'C:/a/src/agentrq-pro/webhook/frontend/index.js')).id).toBe(
      'C:/a/src/agentrq/frontend/src/api.js',
    )
  })
})
