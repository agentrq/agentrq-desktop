// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { createRequire } from 'node:module'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'

const require = createRequire(join(import.meta.dirname, '../agentrq/frontend/package.json'))
const { babelParse, parse } = require('vue/compiler-sfc')

// Read expressions without executing application code or making requests.
function* walk(node) {
  if (!node?.type) return
  yield node
  for (const child of Object.values(node)) {
    if (Array.isArray(child)) {
      for (const item of child) yield* walk(item)
    } else if (child?.type) yield* walk(child)
  }
}

const parameter = '{}'
export function calls(source, file) {
  const ast = babelParse(source, { sourceType: 'module' })
  const helpers = new Map()
  let constants = new Map([['API_BASE_URL', ['/api/v1']]])
  const results = new Set()
  // Resolve local path builders, optional suffixes and encoded parameters.
  function values(node, args = new Map(), depth = 0) {
    if (!node || depth > 12) return [parameter]
    const read = n => values(n, args, depth + 1)
    if (node.type === 'StringLiteral') return [node.value]
    if (node.name === 'query' || node.callee?.name === 'skillQuery') return ['?']
    if (node.type === 'Identifier') return args.get(node.name) ?? constants.get(node.name) ?? [parameter]
    if (node.type === 'ConditionalExpression') {
      const bound = args.get(node.test.name)
      return bound ? read(bound[0] ? node.consequent : node.alternate)
        : [...read(node.consequent), ...read(node.alternate)]
    }
    if (node.type === 'TemplateLiteral') {
      return node.expressions.reduce((prefixes, expr, i) =>
        prefixes.flatMap(prefix => read(expr).map(v => prefix + v + node.quasis[i + 1].value.cooked)),
      [node.quasis[0].value.cooked])
    }
    if (node.type === 'BinaryExpression' && node.operator === '+')
      return read(node.left).flatMap(a => read(node.right).map(b => a + b))
    if (node.type === 'CallExpression') {
      const helper = helpers.get(node.callee.name)
      if (helper) {
        const params = new Map(helper.params.map((p, i) =>
          [p.name ?? p.left?.name, node.arguments[i] ? read(node.arguments[i]) : ['']]))
        return values(helper.body, params, depth + 1)
      }
    }
    return [parameter]
  }
  const declarations = ast.program.body.flatMap(top => {
    const declaration = top.declaration ?? top
    return declaration.declarations ?? [declaration]
  })
  for (const item of declarations) {
    if (item.init?.type === 'ArrowFunctionExpression') helpers.set(item.id.name, item.init)
    if (item.id?.name !== 'API_BASE_URL' && ['TemplateLiteral', 'StringLiteral'].includes(item.init?.type))
      constants.set(item.id.name, values(item.init))
  }

  function record(name, call) {
    const [pathNode, second, third] = call.arguments
    const kind = call.callee.name
    let paths = values(pathNode)
    let options = second
    let method
    switch (kind) {
      case 'watchedFetch':
      case 'fetch':
      case 'apiFetch':
        // These generic transports are expanded at their call sites below.
        if (['hookJSON', 'ask'].includes(name)) return
        if (kind === 'apiFetch' && paths.every(p => !p.startsWith('/api/v1/'))) {
          if (['listPresets', 'createPreset', 'updatePreset', 'deletePreset', 'exportFile',
               'sendImport', 'lastImport', 'postImport', 'apiCall', 'post', 'webhookJSON'].includes(name)) return
          // Attachment URLs come from the server.
          if (file.endsWith('/TextFile.vue') || file.endsWith('/AttachmentPreview.vue')) return
          if (paths.includes(parameter)) results.add('unresolved URL in ' + name)
        }
        paths = paths.filter(p => p.startsWith('/api/') || (kind === 'apiFetch' && p.startsWith('/')))
        break
      case 'apiCall':
        if (paths.includes(parameter)) results.add('unresolved URL in ' + name)
        options = third
        break
      case 'hookJSON': paths = paths.map(p => '/hooks' + p); break
      case 'webhookJSON': break
      case 'postImport': case 'sendApproval': case 'sendImport': method = 'POST'; break
      case 'lastImport': case 'exportFile': method = 'GET'; break
      case 'listPresets': case 'createPreset': case 'updatePreset': case 'deletePreset':
        method = { listPresets:'GET', createPreset:'POST', updatePreset:'PUT', deletePreset:'DELETE' }[kind]
        if (['PUT','DELETE'].includes(method)) paths = paths.map(p => p + '/{}')
        break
      case 'ask': case 'settle':
        if (name === 'settle' || !file.endsWith('stripe/frontend/api.js')) return
        paths = paths.map(p => '/billing' + p)
        method = kind === 'ask' ? second?.value : 'POST'
        break
      case 'post': case 'answer':
        if (name === 'answer' || !file.endsWith('authn/frontend/api.js')) return
        if (kind === 'answer') paths = paths.map(p => '/organization-invitations' + p)
        method = 'POST'
        break
      default: return
    }
    const verb = options?.callee?.name === 'jsonInit' ? options.arguments[0]
      : options?.properties?.find(p => p.key?.name === 'method')?.value
    for (let [index, path] of paths.entries()) {
      if (!path.startsWith('/')) continue
      if (!path.startsWith('/api/')) path = '/api/v1' + path
      path = path.split('?')[0]
      const methods = method ? [method] : verb ? values(verb) : ['GET']
      // A conditional URL and verb use the same discriminator on hook uploads.
      const paired = pathNode?.type === 'ConditionalExpression' && verb?.type === 'ConditionalExpression'
        && pathNode.test.name && pathNode.test.name === verb.test.name
      for (const m of paired ? [methods[index]] : methods)
        results.add(m + ' ' + path + ' ' + name)
    }
  }
  for (const item of declarations) {
    const outer = constants
    constants = new Map(outer)
    for (const node of walk(item)) {
      if (node.type === 'VariableDeclarator' && node.init && node.id.name !== 'API_BASE_URL') {
        const paths = values(node.init)
        if (paths.some(p => p.startsWith('/'))) constants.set(node.id.name, paths)
      }
      if (node.type === 'CallExpression') record(item.id?.name ?? file.split('/').at(-1), node)
    }
    constants = outer
  }
  return results
}

export function frontend(root = join(import.meta.dirname, '..')) {
  const results = new Set()
  function scan(dir) {
    for (const item of readdirSync(dir, { withFileTypes: true })) {
      if (/^(admin|extension|test|node_modules)/i.test(item.name)) continue
      const file = join(dir, item.name)
      if (item.isDirectory()) { scan(file); continue }
      if (!/\.(vue|js|mjs)$/.test(file)) continue
      let source = readFileSync(file, 'utf8')
      if (!/API_BASE_URL|apiFetch|apiCall|\bfetch\s*\(|postImport/.test(source)) continue
      if (file.endsWith('.vue')) {
        const { script, scriptSetup } = parse(source).descriptor
        source = [script, scriptSetup].map(s => s?.content).join('\n')
      }
      for (const call of calls(source, file.replaceAll('\\','/'))) results.add(call)
    }
  }
  scan(join(root, 'agentrq/frontend/src'))
  const pro = join(root, 'agentrq-pro')
  for (const dir of readdirSync(pro, { withFileTypes: true })) {
    if (dir.isDirectory() && !dir.name.startsWith('.') && dir.name !== 'agentrq'
        && readdirSync(join(pro, dir.name)).includes('frontend')) scan(join(pro, dir.name, 'frontend'))
  }
  return [...results].sort()
}

// Keep each web caller beside its native constructor. Read the method and
// path from the implementation, so a stale doc comment cannot hide a mismatch.
export function nativeCalls(rust) {
  const results = []
  for (const fn of rust.split(/^\/\/\/ /m)) {
    const request = fn.match(/Request::new\(\s*Method::(\w+),\s*"([^"]+)"/)
    const callers = fn.split('\n', 1)[0].split(' — ')[1]
    if (!request || !callers) continue
    const [, method, path] = request
    for (const caller of callers.split(', ')) {
      results.push(method + ' ' + path.replace(/\{[^}]+\}/g, parameter) + ' ' + caller)
    }
  }
  return results
}

export function differences(kind, web, native) {
  const expected = new Set(web)
  const handled = new Set(native)
  return [
    ...[...expected].filter(x => !handled.has(x)).map(x => '+ ' + kind + ' ' + x),
    ...[...handled].filter(x => !expected.has(x)).map(x => '- ' + kind + ' ' + x),
  ]
}
