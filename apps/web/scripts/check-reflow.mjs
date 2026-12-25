// Visit the setup links and the personal Screen menu at standard and enlarged sizes.
// This checks geometry. A clean run still needs visual and assistive-tech review.
import { waitForSetup } from '../review/capture.mjs'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdirSync, writeFileSync } from 'node:fs'
import { chromium, webkit } from '@playwright/test'
import assert from 'node:assert/strict'

const samples = [
  ['compact', 'phone', 320, 568, 'largest'],
  ['portrait', 'tablet', 834, 1210, 'largest'],
  ['landscape', 'phone', 667, 375, 'largest'],
  ['wide', 'tablet', 1210, 834, 'largest'],
  ['large', 'phone', 375, 667, 'large'],
  ['phone', 'phone', 390, 844, 'standard'],
  ['tablet', 'tablet', 834, 1210, 'standard'],
]
const args = process.argv.slice(2)
const cases =
  args.length === 0
    ? samples.slice(0, 2)
    : args.includes('--all')
      ? samples
      : samples.filter(([id]) => args.includes(id))
assert.ok(cases.length, 'Choose ' + samples.map(([name]) => name).join(', ') + ' or --all')
const setup = [
  'welcome',
  'naming',
  'meetEmpty',
  'typingName',
  'meet',
  'familySetup',
  'parentPicture',
  'childPicture',
  'petPicture',
  'familyWeek',
  'familyCalendars',
  'calendarReview',
  'familyInvite',
  'firstWeek',
  'invite',
  'join',
  'recover',
  'joinFrame',
  'waiting',
  'copyArrived',
  'overdue',
  'copyGap',
  'copyBackup',
  'calendars',
]
const out = '.build/reflow'
mkdirSync(out, { recursive: true })

async function inspect(p, text) {
  return p.evaluate(async (size) => {
    await document.fonts.ready
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
    const issues = new Set()
    const label = (el) =>
      el.tagName.toLowerCase() +
      Array.from(el.classList)
        .map((c) => '.' + c)
        .join('')
    const v = document.querySelector('.pane:not([style*="display: none"]) .viewport')
    if (!v || (v.dataset.text ?? 'standard') !== size) return ['Unexpected text size']
    const layer = v.querySelector('.sheet') || v
    if (document.querySelector('.labError') || v.querySelector('[role=alert]'))
      issues.add('Error banner')
    // On a phone, small editable fields can trigger zoom on focus and move
    // the commit button out of view. Keep pinch zoom under the user's control.
    for (const el of v.querySelectorAll(
      'input:not([type=checkbox],[type=radio],[type=file],[type=range],[type=hidden]),select,textarea',
    )) {
      if (!el.clientHeight || el.closest('[inert]')) continue
      const font = getComputedStyle(el).fontSize
      if (parseFloat(font) < 16) issues.add(label(el.parentElement) + ' > ' + label(el) + ' at ' + font)
    }
    // Short numbers can wrap on individual digits without overflowing the page.
    for (const el of layer.querySelectorAll('.dayNumber,.dateLeaf')) {
      if (!el.clientWidth || el.closest('[inert]')) continue
      if (el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)
        issues.add(label(el) + ' date overflow')
      const digits = Array.from(el.childNodes).find(
        (node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim().length > 1,
      )
      if (!digits) continue
      const range = document.createRange()
      range.selectNodeContents(digits)
      if (range.getClientRects().length > 1) issues.add(label(el) + ' wrapped digits')
    }
    // Carousels intentionally scroll across. Pages and open sheets must fit.
    for (const el of [
      v,
      ...v.querySelectorAll(
        '.scroll,.content,.sheet,.sheetBody,.setup,.calendarPaper,.agendaList,.board,.settingsSections,.settingsDetail',
      ),
    ]) {
      if (!el.clientWidth || el.closest('[inert]')) continue
      if (el.scrollWidth > el.clientWidth + 2)
        issues.add(label(el) + ' horizontal overflow ' + (el.scrollWidth - el.clientWidth))
      if (el.matches('.sheetBody,.settingsSections') && el.clientHeight < 72)
        issues.add(label(el) + ' only ' + el.clientHeight + 'px of vertical space')
    }
    for (const el of layer.querySelectorAll('button,label,span,p,small,h1,h2,h3,strong')) {
      if (!el.clientWidth || el.closest('nav,.srOnly,[aria-hidden=true],[inert]')) continue
      const fs = parseFloat(getComputedStyle(el).fontSize)
      if (fs < 15 || el.clientWidth >= 3.35 * fs || el.clientHeight <= 3.2 * fs) continue
      // A short column of individual letters usually means an action took up
      // all the space in a row. Check direct labels, excluding their children.
      if (
        Array.from(el.childNodes).some(
          (n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim().length >= 3,
        )
      ) {
        issues.add(
          label(el.parentElement) +
            ' > ' +
            label(el) +
            ' narrow label (' +
            el.clientWidth +
            'px at ' +
            fs +
            'px)',
        )
      }
    }
    for (const el of layer.querySelectorAll(
      '.compactDay,.widget,.agendaEvent,.sheetBody,.settingsPage > header,.setupPage',
    )) {
      if (!el.clientWidth || el.closest('[inert]')) continue
      for (const child of el.children) {
        if (
          getComputedStyle(child).position === 'static' &&
          child.clientHeight > el.clientHeight + 6 &&
          getComputedStyle(el).overflowY === 'visible'
        )
          issues.add(label(child) + ' taller than ' + label(el))
      }
    }
    return [...issues]
  }, text)
}

const results = []
async function exercise(browser, engine, base, [id, layout, width, height, text]) {
  const p = await browser.newPage({
    viewport: { width, height },
    timezoneId: 'America/Chicago',
    isMobile: true,
    hasTouch: true,
    reducedMotion: 'reduce',
  })
  const errors = []
  p.on('pageerror', (e) => errors.push(e.message))
  p.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text().slice(0, 140))
  })
  p.on('request', (r) => {
    const url = new URL(r.url())
    if (url.protocol.startsWith('http') && url.origin !== base) errors.push('Cross-origin request')
  })
  const record = async (scene) => {
    const issues = [...(await inspect(p, text)), ...errors.splice(0)]
    results.push({ engine, id, scene, issues })
    if (issues.length) {
      console.log(engine, id, scene, issues.join(', '))
      await p.screenshot({ path: out + '/' + engine + '-' + id + '-' + scene + '.png' })
    }
  }
  const open = async (scene) => {
    const query = new URLSearchParams({ scene, layout, text, fit: '1', preview: '1' })
    await p.goto(base + '/?' + query)
    await p.locator('.splash').waitFor({ state: 'hidden' })
    await p.locator('.device,.setup').first().waitFor()
    await waitForSetup(p, scene)
  }
  try {
    for (const scene of setup) {
      await open(scene)
      await record(scene)
    }
    await open('today')
    const show = p.getByRole('button', { name: 'Preview controls', exact: true })
    const hide = p.getByRole('button', { name: 'Hide controls', exact: true })
    const screen = p.locator('.dev select[aria-label="Screen"]')
    await show.click()
    const names = await screen
      .locator('option')
      .evaluateAll((options) => options.map((o) => o.value).filter(Boolean))
    assert.ok(names.length, 'Missing personal screen presets')
    for (const scene of names) {
      assert.match(scene, /^\w+$/)
      await screen.selectOption(scene)
      await hide.click()
      await record(scene)
      // The phone intentionally hides the floating preview handle over a
      // conversation. Use the same shortcut as a keyboard visitor there.
      if ((await p.locator('.phone .askPage[data-active]').isVisible()) && !(await show.isVisible())) {
        await p.keyboard.press('Control+Shift+l')
        await hide.waitFor()
        const controls = p.getByRole('button', { name: 'Preview', exact: true })
        if ((await controls.getAttribute('aria-expanded')) === 'false') await controls.click()
      } else await show.click()
    }
    console.log(engine, id, setup.length, 'setup and', names.length, 'personal views')
  } finally {
    await p.close()
  }
}

const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...process.env, PORT: '0' } })
server.stderr.pipe(process.stderr)
try {
  const base =
    'http://127.0.0.1:' + (await once(server.stdout, 'data'))[0].toString().trim().split(' ').pop()
  for (const engine of [chromium, webkit]) {
    const browser = await engine.launch()
    try {
      for (const example of cases) await exercise(browser, engine.name(), base, example)
    } finally {
      await browser.close()
    }
  }
  const flagged = results.filter((r) => r.issues.length)
  console.log(results.length, 'views checked,', flagged.length, 'flagged for review')
  if (flagged.length) throw Error('Check ' + out + '/report.json and the corresponding images')
} finally {
  writeFileSync(out + '/report.json', JSON.stringify(results, null, 2))
  server.kill()
}
