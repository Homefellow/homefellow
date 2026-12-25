import { open } from '../client'
import { riveras } from '../riveras'
import { cpuThreads } from './inference'
import * as model from './model.js'
import release from './release.json'
const el = (id) => document.getElementById(id)
const status = (text) => (el('status').textContent = text)
const report = []
const controls = ['threads', 'mode', 'prefix', 'run', 'download']
let controller,
  available = false,
  temporary = false,
  hasGPU = false
const predicted = cpuThreads(navigator)
for (let i = 1; i <= Math.min(8, navigator.hardwareConcurrency || 4); i++)
  el('threads').add(
    new Option(i === predicted ? i + ' · suggested' : String(i), i, false, i === predicted),
  )
function render() {
  const fresh = model.modelState() === 'new',
    extra = model.extraBytes()
  const size = (fresh ? model.modelBytes : 0) + extra
  const busy = !!controller
  for (const key of controls) el(key).disabled = busy
  el('run').disabled = busy || fresh
  el('download').hidden = !size || !available
  el('download').disabled = busy || model.connectionBlocked()
  el('download').textContent = fresh
    ? (temporary ? 'Download for this tab · ' : 'Download Ask · ') + (size / 1e9).toFixed(1) + ' GB'
    : 'Get faster startup · ' + Math.round(extra / 1e6) + ' MB'
  el('stop').hidden = !busy
  el('prefix').disabled = busy || !model.hasTools()
  if (!model.hasTools()) el('prefix').value = '0'
  el('hint').textContent = !hasGPU
    ? 'No hardware WebGPU adapter was detected. CPU testing is available.'
    : el('mode').value === '0'
      ? ''
      : 'Experimental. Layer counts are requests. The engine may fall back to the CPU.'
}
async function perform(work) {
  if (controller) return
  controller = new AbortController()
  render()
  try {
    await work(controller)
  } catch (error) {
    status(controller.signal.aborted ? 'Stopped.' : error.message)
  } finally {
    controller = undefined
    document.querySelector('progress').hidden = true
    render()
  }
}
el('mode').onchange = render
el('stop').onclick = () => controller?.abort('user')
el('download').onclick = () =>
  perform(async (c) => {
    const progress = document.querySelector('progress')
    await model.prepareModel(
      c,
      false,
      (n, total, checking) => {
        progress.hidden = false
        progress.max = total
        progress.value = n
        status((checking ? 'Verifying' : 'Downloading') + ' · ' + Math.floor((n / total) * 100) + '%')
      },
      temporary,
    )
    if (model.hasTools()) el('prefix').value = '1'
    status('Ready to run. Each comparison uses the same local model.')
  })
const seconds = (ms) => (ms === null ? '—' : (ms / 1000).toFixed(1) + ' s')
function show(row) {
  report.push(row)
  el('empty').hidden = true
  el('export').disabled = false
  const card = document.createElement('article')
  const title = document.createElement('b')
  title.textContent =
    row.engine +
    ' · ' +
    row.threads +
    ' CPU thread' +
    (row.threads === 1 ? '' : 's') +
    ' · ' +
    row.cached +
    ' tokens reused'
  const items = document.createElement('dl')
  for (const [name, value] of [
    ['Model open', seconds(row.openMs)],
    ['First text', seconds(row.firstTextMs)],
    ['Total', seconds(row.elapsedMs)],
    ['Tokens/sec', row.tokensPerSecond?.toFixed(1) ?? '—'],
  ]) {
    const group = document.createElement('div')
    const label = document.createElement('dt'),
      data = document.createElement('dd')
    label.textContent = name
    data.textContent = value
    group.append(label, data)
    items.append(group)
  }
  card.append(title, items)
  el('results').prepend(card)
}
el('run').onclick = () =>
  perform(async (controller) => {
    const signal = controller.signal
    const output = el('answer')
    output.hidden = true
    status('Preparing the Riveras…')
    const { call } = await open()
    const today = '2026-12-18'
    riveras(call, today)
    const desc = call('ask_describe', { today })
    const { chat, turn, question } = call('ask_begin', { question: 'What breed is Biscuit?' })
    const row = {
      model: release.sha256,
      runtime: release.runtime,
      engine: el('mode').selectedOptions[0].textContent,
      requestedThreads: Number(el('threads').value),
      usePrefix: el('prefix').value === '1',
      firstTextMs: null,
      rounds: [],
      tools: [],
    }
    signal.throwIfAborted()
    const start = performance.now()
    const elapsed = () => Math.round(performance.now() - start)
    const answer = await model.ask(
      desc,
      question,
      signal,
      status,
      (name, args) => {
        row.tools.push(name)
        return call('ask_tool', { chat, turn, today, name, arguments: args })
      },
      (text) => {
        if (text && row.firstTextMs === null) row.firstTextMs = elapsed()
        output.hidden = !text
        output.textContent = text
      },
      {
        threads: row.requestedThreads,
        gpuLayers: Number(el('mode').value),
        usePrefix: row.usePrefix,
        loaded(ms, threads, compat) {
          Object.assign(row, { openMs: Math.round(ms), threads, compat })
        },
        timed({ cache_n, prompt_n, prompt_ms, predicted_n, predicted_ms, predicted_per_second }) {
          row.rounds.push({
            cache_n,
            prompt_n,
            prompt_ms,
            predicted_n,
            predicted_ms,
            predicted_per_second,
          })
          row.elapsedMs = elapsed()
        },
      },
    )
    row.elapsedMs ??= elapsed()
    row.cached = row.rounds[0]?.cache_n ?? 0
    row.tokensPerSecond = row.rounds.at(-1)?.predicted_per_second
    call('ask_answer', { chat, turn, text: answer })
    output.hidden = false
    output.textContent = answer
    status(
      'Finished · ' +
        (row.tools.join(', ') || 'No lookup requested') +
        '. Compare the answer as well as the timing.',
    )
    show(row)
  })
el('export').onclick = () => {
  const a = document.createElement('a')
  a.href = URL.createObjectURL(new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' }))
  a.download = 'ask-runs.json'
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
}
async function init() {
  await model.checkModel()
  temporary = !model.canSave()
  try {
    const { quota, usage } = await navigator.storage.estimate()
    if (model.modelState() === 'new' && quota - usage < model.modelBytes + model.extraBytes())
      temporary = true
  } catch {}
  available = await fetch('/ask/available.json')
    .then((r) => r.json())
    .then((r) => r.available)
    .catch(() => false)
  try {
    const gpu = await navigator.gpu?.requestAdapter()
    hasGPU = !!gpu && !gpu.info?.isFallbackAdapter && !gpu.isFallbackAdapter
  } catch {}
  for (const item of el('mode').options) if (item.value !== '0') item.disabled = !hasGPU
  if (model.hasTools()) el('prefix').value = '1'
  status(
    model.modelState() === 'new'
      ? available
        ? temporary
          ? 'Use an unmetered connection. Closing this tab discards the model.'
          : 'Download once on an unmetered connection.'
        : 'No model file available on this preview.'
      : 'Using the local model.',
  )
  render()
}
window.addEventListener('pagehide', () => controller?.abort('away'))
for (const source of ['online', 'offline']) window.addEventListener(source, render)
navigator.connection?.addEventListener('change', render)
init().catch((e) => status(e.message))
