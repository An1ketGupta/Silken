'use strict'
// Whatever comes from GitHub is text by strangers: it goes through textContent, never through innerHTML.
const $ = id => document.getElementById(id)
const first = new URLSearchParams(location.hash.slice(1)).get('key')
if (first) { sessionStorage.key_ = first; history.replaceState(null, '', '#overview') }
const KEY = sessionStorage.key_ || ''

let S = null, open = null, busy = false, step = 0
const view = { kind: 'all', show: 'open', sort: 'new', find: '', chart: 'day' }
const drafts = new Map()

function h(tag, props, ...kids) {
  const e = document.createElement(tag)
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v)
    else if (k === 'value' || k === 'checked' || k === 'disabled') e[k] = v
    else e.setAttribute(k === 'cls' ? 'class' : k, v === true ? '' : v)
  }
  e.append(...kids.flat(3).filter(k => k != null && k !== false))
  return e
}
function s(tag, props, ...kids) {
  const e = document.createElementNS('http://www.w3.org/2000/svg', tag)
  for (const [k, v] of Object.entries(props || {})) if (v != null) e.setAttribute(k === 'cls' ? 'class' : k, v)
  e.append(...kids.flat(3).filter(k => k != null && k !== false))
  return e
}
const num = n => n.toLocaleString('en')
const count = (n, one, many = one + 's') => `${num(n)} ${n === 1 ? one : many}`
const day = (t, long) => new Date(t.length === 10 ? t + 'T00:00' : t).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: long ? 'numeric' : undefined })
const iso = d => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const shift = (t, n) => { const d = new Date(t + 'T00:00'); d.setDate(d.getDate() + n); return iso(d) }
function ago(t) {
  const m = Math.floor((Date.now() - new Date(t)) / 60000)
  return m < 1 ? 'just now' : m < 60 ? `${m} min ago` : m < 1440 ? count(Math.floor(m / 60), 'hour') + ' ago' : m < 43200 ? count(Math.floor(m / 1440), 'day') + ' ago' : 'on ' + day(t, true)
}
const web = (url, ...text) => /^https:\/\//.test(url) ? h('a', { href: url, target: '_blank', rel: 'noopener noreferrer' }, ...text) : h('span', null, ...text)
const tag = (text, cls = '') => h('span', { cls: 'tag ' + cls }, text)
const card = (title, ...kids) => h('section', { cls: 'card' }, h('h3', null, title), ...kids)
const quiet = (...t) => h('p', { cls: 'quiet' }, ...t)
const failed = part => h('p', { cls: 'quiet' }, S.errors[part] || 'GitHub gave no answer.')

let hush
function say(text) { $('said').textContent = text; clearTimeout(hush); hush = setTimeout(() => $('said').textContent = '', 6000) }

async function ask(path, body) {
  let r
  try { r = await fetch(path, { method: body ? 'POST' : 'GET', headers: { 'X-Key': KEY }, body: body && JSON.stringify(body) }) }
  catch { throw Error('The admin window was closed. Start it again.') }
  const data = await r.json().catch(() => ({}))
  if (!r.ok) throw Error(data.error || `Error ${r.status}`)
  return data
}

async function load(fresh) {
  $('refresh').disabled = true
  try { S = await ask('/api/state' + (fresh ? '?fresh' : '')); draw(); if (fresh && open) pick(open.number, true) }
  catch (e) { S ? say(e.message) : $('main').replaceChildren(h('p', { cls: 'note bad' }, e.message)) }
  finally { $('refresh').disabled = false }
}

// ---- Charts

/** The width inside a card, so that a chart's text keeps its size. */
const room = () => { const m = $('main'), c = getComputedStyle(m); return Math.max(240, m.clientWidth - parseFloat(c.paddingLeft) - parseFloat(c.paddingRight) - 42) }

/** `points` have a label, a title and one number for each series. */
function chart(kind, points, series, about) {
  const box = h('div'), many = series.length > 1, W = room(), H = 220, L = 40, R = many || kind === 'bars' ? 12 : 44, T = 14, B = 26
  const most = Math.max(1, ...points.flatMap(p => p.v))
  const size = 10 ** Math.floor(Math.log10(most)), tick = Math.max(1, [.2, .25, .5, 1, 2, 5].map(x => x * size).find(x => Number.isInteger(x) && most / x <= 4) || Math.ceil(most / 4))
  const top = Math.ceil(most / tick) * tick
  const band = (W - L - R) / points.length, x = i => L + band * (i + .5), y = v => T + (H - T - B) * (1 - v / top)
  const lines = [], marks = [], cls = ['one', 'two']
  for (let v = 0; v <= top; v += tick) lines.push(s('line', { cls: 'grid', x1: L, x2: W - R, y1: y(v), y2: y(v) }), s('text', { x: L - 8, y: y(v) + 4, 'text-anchor': 'end' }, num(v)))
  const every = Math.ceil(points.length / Math.max(2, Math.floor(W / 100)))
  points.forEach((p, i) => { if ((points.length - 1 - i) % every === 0) lines.push(s('text', { x: x(i), y: H - 6, 'text-anchor': 'middle' }, p.label)) })
  const bars = []
  if (kind === 'bars') points.forEach((p, i) => {
    const w = Math.min(24, Math.max(2, band - 2)), v = p.v[0], r = Math.min(4, w / 2, y(0) - y(v))
    bars.push(s('path', { cls: 'bar one', d: v ? `M${x(i) - w / 2} ${y(0)}V${y(v) + r}q0 ${-r} ${r} ${-r}h${w - 2 * r}q${r} 0 ${r} ${r}V${y(0)}z` : '' }))
  })
  else series.forEach((_, n) => marks.push(s('path', { cls: 'path ' + cls[n], d: 'M' + points.map((p, i) => `${x(i)} ${y(p.v[n])}`).join('L') })))
  const end = points.length - 1
  if (!many && kind !== 'bars') marks.push(s('text', { cls: 'last', x: x(end) + 9, y: y(points[end].v[0]) + 4 }, num(points[end].v[0])))
  const cross = s('line', { cls: 'cross', y1: T, y2: H - B, visibility: 'hidden' })
  const dots = kind === 'bars' ? [] : series.map((_, n) => s('circle', { cls: 'dot ' + cls[n], r: 5, cx: x(end), cy: y(points[end].v[n]) }))
  const svg = s('svg', { cls: 'chart', viewBox: `0 0 ${W} ${H}`, role: 'img', tabindex: 0, 'aria-label': `${about}. The numbers are in the table below; the arrow keys move through the chart.` }, lines, kind === 'bars' ? null : cross, bars, marks, dots)
  let at = -1
  const show = (i, px, py) => {
    at = i
    const p = points[i], tip = $('tip')
    bars.forEach((b, n) => b.classList.toggle('at', n === i))
    cross.setAttribute('x1', x(i)); cross.setAttribute('x2', x(i)); cross.setAttribute('visibility', 'visible')
    dots.forEach((d, n) => { d.setAttribute('cx', x(i)); d.setAttribute('cy', y(p.v[n])) })
    tip.replaceChildren(...series.map((name, n) => h('div', null, many && h('span', { cls: 'key ' + cls[n] }), h('b', null, num(p.v[n])), ' ' + name)), h('div', { cls: 'quiet' }, p.title))
    tip.hidden = false
    tip.style.left = Math.max(8, Math.min(px + 14, innerWidth - tip.offsetWidth - 8)) + 'px'
    tip.style.top = Math.max(8, py - tip.offsetHeight - 12) + 'px'
  }
  const hide = () => { at = -1; $('tip').hidden = true; cross.setAttribute('visibility', 'hidden'); bars.forEach(b => b.classList.remove('at')); dots.forEach((d, n) => { d.setAttribute('cx', x(end)); d.setAttribute('cy', y(points[end].v[n])) }) }
  const spot = (cx, cy) => new DOMPoint(cx, cy).matrixTransform(svg.getScreenCTM())
  svg.addEventListener('pointermove', e => { const q = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM().inverse()); show(Math.max(0, Math.min(end, Math.floor((q.x - L) / band))), e.clientX, e.clientY) })
  svg.addEventListener('pointerleave', hide)
  svg.addEventListener('blur', hide)
  svg.addEventListener('keydown', e => {
    const to = { ArrowLeft: at < 0 ? end : at - 1, ArrowRight: at + 1, Home: 0, End: end }[e.key]
    if (e.key === 'Escape') return hide()
    if (to == null) return
    e.preventDefault()
    const i = Math.max(0, Math.min(end, to)), q = spot(x(i), y(Math.max(...points[i].v)))
    show(i, q.x, q.y)
  })
  if (many) box.append(h('div', { cls: 'legend' }, series.map((name, n) => h('span', null, h('span', { cls: 'key ' + cls[n] }), name))))
  box.append(svg, h('details', null, h('summary', null, 'Show as a table'), table(['When', ...series.map(n => ({ n }))], points.toReversed().map(p => [p.title, ...p.v]))))
  return box
}

/** A heading that is an object belongs to a column of numbers. */
function table(heads, rows) {
  const n = heads.map(x => x.n ? 'n' : null)
  return h('div', { cls: 'scroll' }, h('table', null, h('thead', null, h('tr', null, heads.map((x, i) => h('th', { cls: n[i], scope: 'col' }, x.n || x)))),
    h('tbody', null, rows.map(r => h('tr', null, r.map((c, i) => h('td', { cls: n[i] }, typeof c === 'number' ? num(c) : c)))))))
}

function tabs(label, options, now, choose) {
  return h('div', { cls: 'tabs', role: 'group', 'aria-label': label }, options.map(([id, text]) => h('button', { type: 'button', 'data-tab': `${label}:${id}`, 'aria-pressed': String(id === now), onclick: () => choose(id) }, text)))
}

// ---- Text by others

function rich(text) {
  const out = h('div', { cls: 'text' })
  const links = t => {
    const parts = []; let from = 0
    for (const m of t.matchAll(/!\[([^\]]*)\]\((https:\/\/[^\s)]+)\)|<img\b[^>]*?\bsrc="(https:\/\/[^"]+)"[^>]*>|\[([^\]]+)\]\((https:\/\/[^\s)]+)\)|https?:\/\/[^\s<>)"'`]+[^\s<>)"'`.,;:!?]/g)) {
      parts.push(t.slice(from, m.index))
      const picture = m[2] || m[3]
      // The real address is shown when the text hides it.
      parts.push(picture ? web(picture, 'Picture' + (m[1] ? `: ${m[1]}` : '')) : m[5] ? h('span', null, web(m[5], m[4]), h('span', { cls: 'quiet' }, ` (${new URL(m[5]).host})`)) : web(m[0], m[0]))
      from = m.index + m[0].length
    }
    return [...parts, t.slice(from)]
  }
  text.replace(/\r/g, '').split(/^```.*$/m).forEach((part, i) => {
    if (!part.trim()) return
    if (i % 2) return out.append(h('pre', { tabindex: 0 }, part.replace(/^\n|\n$/g, '')))
    for (const p of part.split(/\n{2,}|\n(?=#{1,6} )/)) {
      const head = p.trim().match(/^#{1,6} (.*)\n?([^]*)$/)
      if (head) out.append(h('h4', null, head[1]))
      const rest = head ? head[2].trim() : p.trim()
      if (rest) out.append(rest === '_No response_' ? quiet('No answer') : h('p', null, links(rest)))
    }
  })
  return out.childNodes.length ? out : quiet('No text')
}

// ---- Sections

const issues = () => S.issues ? S.issues.list : []
const open_ = kind => issues().filter(i => i.open && i.kind === kind)
const KINDS = { problem: 'Problem', idea: 'Idea', other: 'Other' }
const STAGES = [['new', 'New'], ['planned', 'Planned'], ['building', 'Building'], ['done', 'Done'], ['declined', 'Declined']]
const total = () => S.versions && S.versions.reduce((n, v) => n + v.count, 0)

function facts(i) {
  return h('span', { cls: 'row' }, i.waiting && tag('Waiting for you', 'wait'), i.priority && tag(i.priority[0].toUpperCase() + i.priority.slice(1), i.priority), tag(KINDS[i.kind]), i.crash && tag('Crash report'), !i.open && tag('Closed'),
    h('span', { cls: 'quiet small' }, `#${i.number}, ${i.author}, ${ago(i.created)}`), i.votes > 0 && h('span', { cls: 'quiet small' }, `👍 ${i.votes}`))
}
const lines = (list, none) => h('div', { cls: 'list' }, list.length ? h('ul', null, list.map(i => h('li', null, h('a', { href: `#inbox/${i.number}`, 'data-tab': `issue:${i.number}`, 'aria-current': open && open.number === i.number ? 'true' : null }, h('strong', null, i.title), facts(i))))) : h('p', { cls: 'empty' }, none))

function growth(n, now) {
  if (now == null) return 'Not known now'
  const before = S.since[n]
  return before == null ? 'First visit' : now === before ? 'No change since your last visit' : now > before ? `${num(now - before)} more since your last visit` : `${num(before - now)} fewer since your last visit`
}

function overview() {
  const time = S.since.time, tile = (to, label, value, since) => h('a', { href: to }, h('span', null, label), h('span', { cls: 'value' }, value == null ? '–' : num(value)), h('span', { cls: 'since' }, since))
  const fresh = kind => !S.issues ? 'Not known now' : !time ? 'First visit' : (n => n ? `${num(n)} new since your last visit` : 'None new since your last visit')(issues().filter(i => i.kind === kind && i.created > time).length)
  const waiting = issues().filter(i => i.waiting)
  return [
    h('h2', null, 'Overview'),
    h('div', { cls: 'tiles' }, tile('#downloads', 'Downloads', total(), growth('downloads', total())), tile('#inbox', 'Open problems', S.issues && open_('problem').length, fresh('problem')),
      tile('#ideas', 'Open ideas', S.issues && open_('idea').length, fresh('idea')), tile('#audience', 'Stars', S.repo && S.repo.stars, growth('stars', S.repo && S.repo.stars))),
    card('Waiting for your reply', S.issues ? lines(waiting.slice(0, 8), 'Nobody is waiting for you.') : failed('issues'), waiting.length > 8 && h('p', null, h('a', { href: '#inbox' }, `All ${num(waiting.length)}`))),
    card('New downloads per day', downloads('day')),
  ]
}

function inbox() {
  const words = view.find.toLowerCase().split(/\s+/).filter(Boolean), rank = { high: 0, medium: 1, low: 3 }
  const found = issues().filter(i => (view.kind === 'all' || i.kind === view.kind) && (view.show === 'all' || (view.show === 'waiting' ? i.waiting : i.open === (view.show === 'open'))) &&
    words.every(w => `#${i.number} ${i.title} ${i.body} ${i.author} ${i.labels.join(' ')}`.toLowerCase().includes(w)))
  const sorts = { new: (a, b) => b.number - a.number, active: (a, b) => b.updated.localeCompare(a.updated), votes: (a, b) => b.votes - a.votes || b.number - a.number, priority: (a, b) => (rank[a.priority] ?? 2) - (rank[b.priority] ?? 2) || b.number - a.number }
  found.sort(sorts[view.sort])
  const n = k => issues().filter(i => i.open && (k === 'all' || i.kind === k)).length
  const set = k => v => { view[k] = v; draw() }
  const none = !issues().length ? 'Nobody has reported or suggested anything yet.' : 'Nothing fits. Change the search or the filters.'
  return [
    h('h2', null, 'Inbox'),
    !S.issues ? failed('issues') : [
      h('div', { cls: 'row' }, tabs('Kind', [['all', `All ${n('all')}`], ['problem', `Problems ${n('problem')}`], ['idea', `Ideas ${n('idea')}`], ['other', `Other ${n('other')}`]], view.kind, set('kind')),
        tabs('Show', [['open', 'Open'], ['waiting', 'Waiting for you'], ['closed', 'Closed'], ['all', 'Any']], view.show, set('show')),
        h('input', { type: 'search', id: 'find', placeholder: 'Search', 'aria-label': 'Search problems and ideas', value: view.find, oninput: e => { view.find = e.target.value; draw() } }),
        h('select', { id: 'sort', 'aria-label': 'Order', onchange: e => set('sort')(e.target.value) }, [['new', 'Newest first'], ['active', 'Latest activity'], ['votes', 'Most votes'], ['priority', 'Priority']].map(([v, t]) => h('option', { value: v, selected: v === view.sort }, t)))),
      S.issues.more && h('p', { cls: 'note' }, 'Only the newest 1,000 are here.'),
      h('div', { cls: 'inbox ' + (open ? 'picked' : 'alone') }, h('div', { cls: 'side' }, lines(found, none)), open && h('div', { cls: 'card' }, detail())),
    ],
  ]
}

function pickOne(id, label, options, now, apply) {
  // Applied by a button, because the arrow keys alone already change a list.
  const button = h('button', { type: 'button', disabled: true, onclick: () => apply(list.value) }, 'Apply')
  const list = h('select', { id, disabled: !S.token || busy, onchange: () => button.disabled = list.value === now }, options.map(([v, t]) => h('option', { value: v, selected: v === now }, t)))
  return h('div', { cls: 'row' }, h('label', { for: id }, label), list, button)
}

function detail() {
  const back = h('a', { cls: 'back', href: '#inbox' }, 'Back to the list')
  if (open.error) return h('div', { cls: 'issue' }, back, h('p', { cls: 'note bad' }, open.error))
  if (!open.issue) return h('div', { cls: 'issue' }, back, quiet('Asking GitHub…'))
  const i = open.issue, off = !S.token || busy, n = i.number
  const reply = h('textarea', { id: 'reply', 'aria-label': 'Your reply', placeholder: 'Your reply. Everyone can read it on GitHub.', disabled: off, value: drafts.get(n) || '', oninput: e => { drafts.set(n, e.target.value); send.disabled = !e.target.value.trim() } })
  const send = h('button', { cls: 'main', type: 'button', disabled: off || !(drafts.get(n) || '').trim(), onclick: () => act(n, { do: 'reply', value: reply.value }, 'Your reply is on GitHub.') }, 'Reply')
  const said = (author, team, at, body) => h('div', { cls: 'said' }, h('p', { cls: 'quiet small' }, h('b', null, author), team && ' (you or your team)', `, ${ago(at)}`), rich(body))
  return h('div', { cls: 'issue' }, back,
    h('div', null, h('h2', null, i.title), facts(i)),
    (i.app || i.windows) && h('p', null, i.app && `${S.name} ${i.app}`, i.app && i.windows && ', ', i.windows && `Windows ${i.windows.replace(/^windows\s*/i, '')}`),
    said(i.author, false, i.created, i.body), open.comments.map(c => said(c.author, c.team, c.at, c.body)),
    h('div', { cls: 'act' }, !S.token && h('p', { cls: 'quiet' }, 'To reply or change anything here, add a token: ', h('code', null, S.command + ' --token')), reply,
      h('div', { cls: 'row' }, send, i.open ? [
        h('button', { type: 'button', disabled: off, onclick: () => act(n, { do: 'state', value: 'completed' }, 'Closed as done.') }, 'Close as done'),
        h('button', { type: 'button', disabled: off, onclick: () => act(n, { do: 'state', value: 'not_planned' }, 'Closed as not planned.') }, 'Close as not planned'),
      ] : h('button', { type: 'button', disabled: off, onclick: () => act(n, { do: 'state', value: 'open' }, 'Open again.') }, 'Reopen'), web(i.url, 'Open on GitHub')),
      pickOne('priority', 'Priority', [['', 'None'], ['high', 'High'], ['medium', 'Medium'], ['low', 'Low']], i.priority || '', v => act(n, { do: 'priority', value: v || null }, 'Priority changed.')),
      i.kind === 'idea' && pickOne('stage', 'Stage', STAGES.map(([v, t]) => [v, v === 'done' || v === 'declined' ? `${t} (closes it)` : t]), i.stage, v => act(n, { do: 'stage', value: v }, 'Stage changed.')),
      h('fieldset', { disabled: off }, h('legend', null, 'Labels'), S.labels.map(l => h('label', null, h('input', { type: 'checkbox', id: 'label-' + l, checked: i.labels.includes(l), onchange: e => act(n, { do: 'label', value: l, on: e.target.checked }, 'Labels changed.') }), ' ' + l)))))
}

async function pick(number, keep) {
  const mine = ++step
  if (!keep || !open) open = { number }
  draw()
  try { const got = await ask(`/api/issue/${number}`); if (mine === step) open = { number, ...got } }
  catch (e) { if (mine === step) open = { number, error: e.message } }
  if (mine === step) draw()
}

async function act(number, what, done) {
  if (busy) return
  busy = true; step++; draw()
  try {
    const got = await ask(`/api/issue/${number}`, what)
    if (what.do === 'reply') drafts.delete(number)
    S.issues.list = S.issues.list.map(i => i.number === number ? got.issue : i)
    if (open && open.number === number) open = { number, ...got }
    say(done)
  } catch (e) { say(e.message) }
  finally { busy = false; draw() }
}

function ideas() {
  const all = issues().filter(i => i.kind === 'idea').sort((a, b) => b.votes - a.votes || b.number - a.number)
  return [
    h('h2', null, 'Ideas'), quiet('Most votes first. A vote is a 👍 on the idea on GitHub. Open an idea to change its stage.'),
    !S.issues ? failed('issues') : h('div', { cls: 'board' }, STAGES.map(([id, name]) => {
      const list = all.filter(i => i.stage === id)
      return h('section', { 'aria-label': name }, h('h3', null, name, h('span', { cls: 'quiet' }, num(list.length))),
        list.slice(0, 30).map(i => h('a', { href: `#inbox/${i.number}` }, h('span', null, i.title), h('span', { cls: 'quiet small' }, `👍 ${num(i.votes)}, ${count(i.comments, 'comment')}`))), list.length > 30 && quiet(`${num(list.length - 30)} more are in the inbox.`))
    })),
  ]
}

const monday = t => { const d = new Date(t + 'T00:00'); return shift(t, -((d.getDay() + 6) % 7)) }
function downloads(kind) {
  const g = S.growth, counted = g.filter(d => d.new != null)
  if (!g.length) return failed('releases')
  if (kind === 'total') {
    const by = new Map(g.map(d => [d.day, d.total])), points = []
    let v = g[0].total
    for (let d = g[0].day; d <= g.at(-1).day; d = shift(d, 1)) { const known = by.has(d); v = known ? by.get(d) : v; points.push({ label: day(d), title: day(d, true) + (known ? '' : ', not counted that day'), v: [v] }) }
    return chart('line', points.slice(-180), ['downloads'], 'All downloads so far')
  }
  if (!counted.length) return quiet(`The first count was on ${day(g[0].day, true)}, with ${count(g[0].total, 'download')}. GitHub doesn't say when those were, so the chart starts tomorrow.`)
  const sums = new Map(), late = new Map(), key = kind === 'week' ? monday : d => d
  for (const d of counted) { sums.set(key(d.day), (sums.get(key(d.day)) || 0) + d.new); if (d.days > 1) late.set(d.day, d.days) }
  const points = []
  for (let d = key(counted[0].day); d <= g.at(-1).day; d = shift(d, kind === 'week' ? 7 : 1)) {
    const title = kind === 'week' ? `Week from ${day(d, true)}` : day(d, true) + (late.has(d) ? `, from ${late.get(d)} days` : sums.has(d) ? '' : ', not counted that day')
    points.push({ label: day(d), title, v: [sums.get(d) || 0] })
  }
  return chart('bars', points.slice(kind === 'week' ? -26 : -30), ['new downloads'], kind === 'week' ? 'New downloads per week' : 'New downloads per day')
}

function downloadsPage() {
  const late = S.growth.some(d => d.days > 1)
  return [
    h('h2', null, 'Downloads'),
    h('div', { cls: 'card' }, h('p', { cls: 'quiet' }, 'All downloads of the setup program'), h('p', { cls: 'tiles-hero' }, total() == null ? '–' : num(total())), quiet('Repeats, bots and your own downloads count too, so this isn\'t the number of people.')),
    h('section', { cls: 'card' }, h('div', { cls: 'row apart' }, h('h3', null, 'Over time'), tabs('Chart', [['day', 'New per day'], ['week', 'New per week'], ['total', 'Total']], view.chart, v => { view.chart = v; draw() })), h('br'), downloads(view.chart),
      late && h('p', { cls: 'quiet small' }, 'After days without a count, the downloads of all of them stand on the next one. To count every day: ', h('code', null, S.command + ' --daily'))),
    card('By version', !S.versions ? failed('releases') : S.versions.length ? table(['Version', 'Published', { n: 'Downloads' }], S.versions.map(v => [h('span', null, web(v.url, v.version), v.pre && ' (pre-release)'), day(v.published, true), v.count])) : quiet('Nothing is released yet.')),
  ]
}

function audience() {
  const v = S.views.slice(-60), points = []
  if (v.length) { const by = new Map(v.map(d => [d.day, d])); for (let d = v[0].day; d <= v.at(-1).day; d = shift(d, 1)) { const x = by.get(d); points.push({ label: day(d), title: day(d, true) + (x ? '' : ', not noted'), v: x ? [x.views, x.people] : [0, 0] }) } }
  const people = list => list.length ? h('ul', null, list.map(p => h('li', null, web(p.url || `https://github.com/${encodeURIComponent(p.who)}`, p.who), h('span', { cls: 'quiet' }, `, ${ago(p.at)}`)))) : quiet('None yet.')
  return [
    h('h2', null, 'Audience'), quiet('Visitors of the page on GitHub, not users of the app. GitHub gives numbers, never names.'),
    card('Visits per day', S.fortnight && h('p', { cls: 'quiet' }, `In the last 14 days: ${count(S.fortnight.count, 'view')} by ${count(S.fortnight.uniques, 'visitor')}.`), points.length ? chart('line', points, ['views', 'visitors'], 'Views and visitors per day') : failed('views')),
    h('div', { cls: 'pair' }, card('Where they come from, last 14 days', !S.referrers ? failed('referrers') : S.referrers.length ? table(['Site', { n: 'Views' }, { n: 'Visitors' }], S.referrers.map(r => [r.referrer, r.count, r.uniques])) : quiet('GitHub knows of none yet.')),
      card('What they read, last 14 days', !S.paths ? failed('paths') : S.paths.length ? table(['Page', { n: 'Views' }, { n: 'Visitors' }], S.paths.map(p => [p.path, p.count, p.uniques])) : quiet('Nothing yet.'))),
    h('div', { cls: 'pair' }, card(`Newest stars${S.repo ? `, ${num(S.repo.stars)} in all` : ''}`, S.stars ? people(S.stars) : failed('stars')), card(`Newest forks${S.repo ? `, ${num(S.repo.forks)} in all` : ''}`, S.forks ? people(S.forks) : failed('forks'))),
  ]
}

function health() {
  const ok = { success: ['Passed', 'good'], failure: ['Failed', 'wrong'], cancelled: ['Cancelled', ''], timed_out: ['Took too long', 'wrong'], in_progress: ['Running', ''], queued: ['Waiting', ''] }
  return [
    h('h2', null, 'Project health'),
    card('Security', !S.security ? failed('security') : [
      S.security.on ? h('p', null, 'People can report security problems in private.') : h('p', { cls: 'note' }, 'Private security reports are off, though the help and the privacy policy send people there. ', web(S.security.url, 'Turn them on')),
      S.security.reports == null ? quiet('To see the reports here, add a token: ', h('code', null, S.command + ' --token')) : S.security.reports.length ? table(['Report', 'State', 'When'], S.security.reports.map(r => [web(r.url, r.title), r.state, ago(r.at)])) : quiet('No open reports.')]),
    card('Latest builds', !S.builds ? failed('builds') : S.builds.length ? table(['What', 'Result', 'On', 'When'], S.builds.map(b => { const [t, c] = ok[b.result] || [b.result, '']; return [web(b.url, b.name), h('span', { cls: c }, t), b.on, ago(b.at)] })) : quiet('None yet.')),
    card('Open pull requests', !S.pulls ? failed('pulls') : S.pulls.length ? table(['Change', 'By', 'When'], S.pulls.map(p => [web(p.url, `#${p.number} ${p.title}`), p.author + (p.draft ? ' (draft)' : ''), ago(p.at)])) : quiet('None.')),
    card('Releases', !S.versions ? failed('releases') : S.versions.length ? table(['Version', 'Published'], S.versions.map(v => [web(v.url, v.version), day(v.published, true)])) : quiet('None yet.')),
    S.expires && quiet(`The token works until ${day(S.expires.slice(0, 10), true)}. After that, make a new one with `, h('code', null, S.command + ' --token'), '.'),
  ]
}

const PAGES = { overview: ['Overview', overview], inbox: ['Inbox', inbox], ideas: ['Ideas', ideas], downloads: ['Downloads', downloadsPage], audience: ['Audience', audience], health: ['Project health', health] }
const here = () => { const [p, n] = location.hash.slice(1).split('/'); return [PAGES[p] ? p : 'overview', /^\d+$/.test(n) ? +n : null] }

function draw() {
  if (!S) return
  const [page] = here(), on = document.activeElement, spot = on && (on.id ? '#' + CSS.escape(on.id) : on.dataset.tab && `[data-tab="${CSS.escape(on.dataset.tab)}"]`), caret = on && on.id && (on.id === 'find' || on.id === 'reply') ? [on.selectionStart, on.selectionEnd] : null
  const waiting = issues().filter(i => i.waiting).length
  document.title = `${S.name} admin`
  $('name').textContent = `${S.name} admin`
  $('asked').textContent = `Asked GitHub ${ago(S.asked)}`
  $('nav').replaceChildren(...Object.entries(PAGES).map(([id, [name]]) => h('a', { href: '#' + id, 'data-tab': 'nav:' + id, 'aria-current': id === page ? 'page' : null }, name, id === 'inbox' && waiting > 0 && h('span', { 'aria-label': `${waiting} waiting for you` }, num(waiting)))))
  $('tip').hidden = true
  const missing = !S.token && h('p', { cls: 'note' }, 'Without a token you see what everyone sees. For visitors, security reports, replies and labels, run ', h('code', null, S.command + ' --token'), ' and start this page again.')
  // One reason often stops several parts.
  const wrong = S.token ? [...new Set(Object.values(S.errors))].map(t => h('p', { cls: 'note bad' }, t)) : []
  $('main').replaceChildren(...[missing, wrong, PAGES[page][1]()].flat(3).filter(Boolean))
  if (spot && !document.activeElement?.matches(spot)) { const e = document.querySelector(spot); if (e) { e.focus({ preventScroll: true }); if (caret) e.setSelectionRange(...caret) } }
}

function go() {
  const [page, n] = here()
  if (page === 'inbox' && n) { if (!open || open.number !== n) return pick(n) }
  else { open = null; step++ }
  draw()
  if (!open) scrollTo(0, 0)
}
addEventListener('hashchange', go)
let wide = innerWidth, later
addEventListener('resize', () => { if (innerWidth !== wide) { wide = innerWidth; clearTimeout(later); later = setTimeout(draw, 150) } })
$('refresh').addEventListener('click', () => load(true))
load().then(() => { if (S && here()[1]) go() })
