// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

const { checks, retired, run } = gallery
const $ = selector => document.querySelector(selector)
const node = (tag, text = '') => Object.assign(document.createElement(tag), { textContent: text })
const select = $('select'), opacity = $('[type=range]')
const buttons = [...document.querySelectorAll('button')]
const entries = Object.values(checks)
const current = () => Object.hasOwn(checks, location.hash.slice(1))
  ? checks[location.hash.slice(1)] : checks.F020
let mode = 0
let pairs = []

function link(text, href) {
  const a = node('a', text)
  if (href.startsWith('#') || href.startsWith('https://github.com/')) a.href = href
  return a
}

function name(row) {
  return row.fixture.startsWith('fixture_') ? row.part : row.fixture.replaceAll('_', ' ')
}

function filter() {
  const q = $('#query').value.trim().toLowerCase()
  const rows = entries.filter(r => [r.id, r.fixture, r.source, r.part].join(' ').toLowerCase().includes(q))
  rows.sort((a, b) => Number(b.id.toLowerCase() === q) - Number(a.id.toLowerCase() === q))
  $('#count').textContent = rows.length + ' of ' + entries.length + ' active checks'
  $('nav').replaceChildren(...rows.map(row => {
    const a = link(row.id + '  ' + name(row), '#' + row.id)
    if (row === current()) a.setAttribute('aria-current', 'page')
    return a
  }))
}

function showPair() {
  const pair = pairs[select.selectedIndex]
  $('#stage').replaceChildren()
  $('#inputs').textContent = ''
  $('#controls').style.display = pair ? 'flex' : 'none'
  if (!pair) {
    $('#result').textContent = 'Missing reference and native pair for this run'
    return
  }
  buttons.forEach((button, i) => button.setAttribute('aria-pressed', mode === i))
  opacity.hidden = mode !== 1
  function figure(label, indexes) {
    const figure = node('figure')
    const frame = node('div')
    frame.className = 'frame'
    for (const i of indexes) {
      const img = node('img')
      img.src = pair.paths[i]
      img.alt = pair.paths[i]
      img.style.width = pair.width / devicePixelRatio + 'px'
      img.style.height = pair.height / devicePixelRatio + 'px'
      if (i === 1 && mode === 1) img.style.opacity = opacity.value / 100
      frame.append(img)
    }
    figure.append(node('figcaption', label), frame)
    $('#stage').append(figure)
  }
  if (mode === 0) {
    figure('Desktop reference', [0])
    figure('GPUI', [1])
  } else if (mode === 1) figure('GPUI at ' + opacity.value + '%', [0, 1])
  else figure('Changed pixels in pink', [2])
  $('#result').textContent = pair.changed + ' / ' + pair.width * pair.height +
    ' pixels differ · maximum channel delta ' + pair.max + ' / 255'
  const s = pair.sample
  $('#inputs').textContent = [pair.width + ' × ' + pair.height + ' device px', '1:1',
    s.label, s.clock, 'pointer ' + s.pointer, 'focus ' + (s.focus ?? 'none')].join(' · ')
}

function render() {
  filter()
  $('nav [aria-current]')?.scrollIntoView({ block: 'nearest' })
  $('main').scrollTop = 0
  const r = current()
  $('h1').textContent = r.id + ' · ' + name(r)
  $('#description').textContent = r.cases
  const previous = select.value
  pairs = run.cases.filter(c => c.ids.includes(r.id))
  select.replaceChildren(...pairs.map(c => new Option(c.key.replaceAll('-', ' · ') + '×', c.key)))
  if (pairs.some(c => c.key === previous)) select.value = previous
  showPair()
  const meta = $('#meta')
  meta.replaceChildren()
  const source = node('p')
  source.append(link('Checklist source', r.source_url), ' · ', r.change, ' · ',
    r.pin ? link('Desktop source', r.pin.url) : 'No pinned fixture', ' · ', node('code', r.part))
  meta.append(source)
  if (r.pin && (r.pin.cases !== r.cases || r.pin.screens !== r.screens)) {
    meta.append(node('p', 'Desktop register · ' + r.pin.cases + ' · ' + r.pin.screens))
  }
  function links(label, ids) {
    if (!ids.length) return
    const group = node('div')
    group.className = 'links'
    group.append(node('small', label))
    for (const id of ids) {
      const a = link(id, '#' + id)
      a.title = checks[id].fixture
      group.append(a)
    }
    meta.append(group)
  }
  links('Owners', r.owners.filter(id => id !== r.id))
  links('Generated checks', r.children)
  links('Provider candidates', r.providers)
  if (r.providers.length) {
    const picker = node('select')
    picker.setAttribute('aria-label', 'Provider source')
    picker.add(new Option('Provider absent', ''))
    for (const id of r.providers) {
      const provider = checks[id]
      picker.add(new Option(id + ' · ' + provider.fixture + (provider.pin ? '' : ' (checklist only)'), id))
    }
    const output = node('article')
    picker.onchange = () => {
      const provider = checks[picker.value]
      if (provider) output.replaceChildren(link(provider.id, '#' + provider.id), ' · ', provider.cases)
      else output.textContent = 'No selection · ' + r.cases
    }
    picker.onchange()
    meta.append(picker, output)
  }
  const selections = (run.providerCases ?? []).filter(c => Object.hasOwn(c.resolved, r.id))
  if (selections.length) {
    meta.append(node('h2', 'Pinned provider selection'))
    meta.append(node('small', 'Fixture server responses · registry only · visual evidence tracked separately'))
    for (const { sample, resolved } of selections) {
      const item = node('article', sample.state + ' (' + (sample.addons.join(', ') || 'no add-ons') + ') · ')
      const choices = resolved[r.id]
      if (!choices.length) item.append('Absent')
      for (const { id, tab } of choices) item.append(link(id, '#' + id), tab ? ' ' + tab + ' ' : ' ')
      meta.append(item)
    }
  }
  links('Supplies', r.supplies)
  links('Consuming screens', r.consumers.filter(id => id !== r.id))
  const owners = [...new Set([r.id, ...r.owners])].map(id => checks[id])
  function details(label, rows, display) {
    if (!rows.length) return
    const section = node('details')
    section.append(node('summary', label + ' · ' + rows.length))
    for (const row of rows) section.append(display(row))
    meta.append(section)
  }
  if (r.site) {
    const site = node('article')
    site.append(link(r.site.tag + ' at ' + r.site.line + ':' + r.site.column, r.site.source_url),
      ' ', node('code', [...JSON.parse(r.site.conditions), ...JSON.parse(r.site.attributes)].join(' ')))
    meta.append(site)
  }
  details('Desktop routes', r.pinnedRoutes, row => node('article', Object.values(row).join(' · ')))
  details('Checklist routes', r.routes, row => node('article', Object.values(row).join(' · ')))
  details('Template sites', owners.flatMap(o => o.elements), e => {
    const el = node('article')
    el.append(link(e.owner + ' · ' + e.tag + ' ' + e.line + ':' + e.column, e.source_url),
      ' ', JSON.parse(e.conditions).join(' · '), ' ', JSON.parse(e.attributes).join(' '))
    return el
  })
  details('Prop combinations', owners.flatMap(o => o.props),
    p => node('article', p.owner + ' · ' + p.boolean_inputs + ' · ' + p.declarations))
  details('Checks consumed here', r.usedBy, id => {
    const el = node('article')
    el.append(link(id + ' · ' + checks[id].fixture, '#' + id))
    return el
  })
  details('Step 01 observations', r.observations, row => node('article', Object.values(row).join(' · ')))
  details('Fixture inputs', pairs.length ? pairs.map(pair => pair.sample) : [r.input],
    input => node('article', JSON.stringify(input)))
  meta.append(node('small', 'Checklist review · ' + ['reference', 'native', 'visual', 'interaction',
    'accessibility', 'Linux', 'macOS', 'Windows'].map(k => k + ' ' + r[k]).join(' · ')))
}

$('#platform').textContent = [run.os, run.arch, run.engine, run.version].join(' · ')
$('#pins').textContent = Object.entries(run.pins).map(([k,v]) => k + ' ' + v.slice(0, 8)).join(' · ')
$('#history').textContent = 'Retired · ' + Object.keys(retired).join(' ')
$('#query').oninput = filter
buttons.forEach((button, i) => button.onclick = () => { mode = i; showPair() })
select.onchange = opacity.oninput = window.onresize = showPair
window.onhashchange = render
render()
