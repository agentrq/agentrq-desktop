// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

/**
 * Builds agentrq-pro's add-ons into the renderer, as agentrq-pro's
 * scripts/link.sh builds them into its own web app: each add-on's frontend is
 * linked in as src/agentrq/frontend/addons/<name>, and external.js there lists
 * them. The renderer then holds every add-on, but shows only those the server
 * it is connected to has on, as the server's admin set them: on a server
 * without add-ons, none.
 *
 * Only the frontends: src/agentrq's backend, which the verify scripts build,
 * stays AgentRQ's own.
 *
 * The add-ons import AgentRQ's files through agentrq-pro's own agentrq
 * submodule, which is not checked out here: agentrqFromPro() resolves those
 * imports to src/agentrq, the files the renderer is built from, at the same
 * release (Follow agentrq pins both), so the app holds one copy of each. Their
 * bare imports are Vue, Vue Router and Pinia, which the renderer's config
 * already resolves to the frontend's.
 *
 *   node scripts/link-addons.mjs
 */
import { execFileSync } from 'node:child_process'
import * as nodeFs from 'node:fs'
import { isAbsolute, join, posix, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

/** Top folders of agentrq-pro that are not add-ons. */
const NOT_ADD_ONS = new Set(['agentrq', 'node_modules', 'scripts', 'coverage', 'qa'])

/** The add-ons with a frontend in agentrq-pro at `pro`, by name. */
export function addOnNames(pro, fs = nodeFs) {
  return fs
    .readdirSync(pro, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith('.') && !NOT_ADD_ONS.has(e.name))
    .map((e) => e.name)
    .filter((name) => fs.existsSync(join(pro, name, 'frontend', 'index.js')))
    .sort()
}

/** external.js listing these add-ons. */
export function externalJs(names) {
  const lines = ["// Written by agentrq-desktop's scripts/link-addons.mjs: agentrq-pro's add-ons built in."]
  names.forEach((name, i) => lines.push(`import addon${i} from './${name}/index.js'`))
  lines.push(`export default [${names.map((_, i) => `addon${i}`).join(', ')}]`)
  return `${lines.join('\n')}\n`
}

/** The file git in the checkout at `dir` reads its local ignores from. */
export function excludeFile(dir, git = (args) => execFileSync('git', args, { encoding: 'utf8' })) {
  const path = git(['-C', dir, 'rev-parse', '--git-path', 'info/exclude']).trim()
  return isAbsolute(path) ? path : join(dir, path)
}

/**
 * Links the add-ons of src/agentrq-pro into src/agentrq's frontend, `src`
 * being the folder that holds both, and returns their names. A link to an
 * add-on no longer there is removed, and git in src/agentrq ignores the links
 * as agentrq-pro's link.sh has it do: src/agentrq is never changed here.
 */
export function link(src, { fs = nodeFs, exclude = excludeFile } = {}) {
  const pro = join(src, 'agentrq-pro')
  if (!fs.existsSync(join(pro, 'go.mod'))) {
    throw new Error('src/agentrq-pro is not checked out: run git submodule update --init src/agentrq-pro')
  }
  const addons = join(src, 'agentrq', 'frontend', 'addons')
  const names = addOnNames(pro, fs)
  for (const entry of fs.readdirSync(addons, { withFileTypes: true })) {
    if (entry.isSymbolicLink()) fs.unlinkSync(join(addons, entry.name))
  }
  // A junction on Windows, which needs no administrator; elsewhere the type
  // is ignored.
  for (const name of names) fs.symlinkSync(`../../../agentrq-pro/${name}/frontend`, join(addons, name), 'junction')
  fs.writeFileSync(join(addons, 'external.js'), externalJs(names))

  const ignores = exclude(join(src, 'agentrq'))
  const listed = fs.existsSync(ignores) ? fs.readFileSync(ignores, 'utf8').split('\n') : []
  const missing = names.map((name) => `frontend/addons/${name}`).filter((line) => !listed.includes(line))
  if (missing.length > 0) {
    fs.mkdirSync(join(ignores, '..'), { recursive: true })
    fs.appendFileSync(ignores, `${missing.join('\n')}\n`)
  }
  return names
}

/**
 * The Vite plugin that resolves an add-on's import of agentrq-pro's own
 * agentrq (`../../agentrq/frontend/src/…`) to the same file in src/agentrq.
 * Vite names modules with forward slashes on every platform.
 */
export function agentrqFromPro(src, pathSep = sep) {
  const root = posix.join(src.split(pathSep).join('/'), '/')
  const pro = `${root}agentrq-pro/`
  const nested = `${pro}agentrq/`
  return {
    name: 'agentrq-from-pro',
    enforce: 'pre',
    resolveId(source, importer) {
      if (!importer?.startsWith(pro) || !source.startsWith('.')) return null
      const path = posix.join(posix.dirname(importer), source)
      if (!path.startsWith(nested)) return null
      return this.resolve(`${root}agentrq/${path.slice(nested.length)}`, importer, { skipSelf: true })
    },
  }
}

/* c8 ignore start: the command line around link(), run before the renderer builds */
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const names = link(fileURLToPath(new URL('../../', import.meta.url)))
  console.log(`link-addons: ${names.join(', ') || 'none'}`)
}
/* c8 ignore stop */
