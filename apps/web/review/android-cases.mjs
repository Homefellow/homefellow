// Approved debug screenshots. Device sizes are CSS pixels and the original
// screen density. The archived source stays outside the web client.
import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'

const profiles = {
  small: [360, 640, 2, 'phone'],
  phone: [390, 844, 3, 'phone'],
  tablet: [834, 1194, 2, 'tablet'],
  wide: [1194, 834, 2, 'tablet'],
  wall: [800, 1280, 1.5, 'frame'],
  kitchen: [1280, 800, 1.5, 'frame'],
}
const sources = (name) => JSON.parse(readFileSync(new URL(name, import.meta.url)))
const approved = { ...sources('./android-personal.json'), ...sources('./android.json') }

// Where the native archive shows a menu, selected day or additional panel,
// open it from the same surrounding screen. Keep these paths independent of
// the gallery's generic links, which may go straight to the next detail.
const paths = {
  'welcome-final': ['welcome'],
  todayV1: ['today'],
  search: ['today', 'Search'],
  'search-biscuit': ['todaySearch'],
  homeFamily: ['home', 'Show all (5)'],
  homeBoth: ['homeKitchen', 'Home systems'],
  homeSearch: ['home', 'Search Household'],
  homeRail: ['home', 'Expand sidebar'],
  askRail: ['ask', 'Expand sidebar'],
  agenda: ['calendar', 'Agenda'],
  nextWeek: ['calendarWeek', 'Next week'],
  'biscuit-add': ['biscuit', 'Add to page'],
  'wide-day': ['calendar', 'Day'],
  'wide-create': ['today', 'Add'],
  'wide-add': ['today', 'Add', 'Add to Home'],
  'wide-calendarAdd': ['calendarWeek', 'Next week', 'Add'],
  'wide-newEvent': ['calendarWeek', 'Next week', 'Add', 'New event'],
  'phone-todo': ['today', 'Swim bag'],
  'tablet-event': ['today', 'Dentist'],
  'wide-event': ['calendarWeek', 'Dentist'],
  'frame-event': ['today', 'Dentist'],
  'frame-eventOwn': ['today', 'Grooming'],
  'frame-eventBusy': ['eventBusy', 'Close'],
}

export const cases = Object.entries(approved)
  .map(([id, digest]) => {
    assert.match(id, /^[a-z]+-[A-Za-z0-9-]+$/)
    assert.match(digest, /^[a-f0-9]{64}$/)
    const split = id.indexOf('-')
    const device = id.slice(0, split),
      name = id.slice(split + 1)
    const [width, height, scale, layout] = profiles[device]
    const [scene, ...steps] = paths[id] ?? paths[layout + '-' + name] ?? paths[name] ?? [name]
    const url = '/?' + new URLSearchParams({ preview: '1', layout, fit: '1', scene })
    return { id, device, name, scene, steps, url, width, height, layout, scale, digest }
  })
  .sort((a, b) => Object.keys(profiles).indexOf(a.device) - Object.keys(profiles).indexOf(b.device))
assert.equal(cases.length, 153)
assert.equal(new Set(cases.map((r) => r.digest)).size, cases.length)
for (const device of ['kitchen', 'wall'])
  assert.equal(cases.filter((row) => row.device === device).length, 33)

export async function position(page, r) {
  page.setDefaultTimeout(7000)
  const pane = page.locator('.pane:visible').first()
  const button = (name, where = pane) =>
    where.getByRole('button', { name, exact: typeof name === 'string' })
  for (const step of r.steps) {
    if (step === 'Home systems') {
      const systems = pane.getByRole('region', { name: step, exact: true })
      await systems.locator('.areaToggle').tap()
      await button('Smoke alarms', systems).waitFor()
      await button('Oven').waitFor()
    } else if (step === 'Swim bag') {
      await button(/Pack Eli/, pane.locator('.widget.todos')).tap()
      await pane.getByRole('dialog').getByText('Pack Eli’s swim bag', { exact: true }).waitFor()
    } else if (step === 'Dentist' || step === 'Grooming') {
      const scope = r.scene === 'today' ? pane : pane.locator('.gridBody')
      await button(step === 'Dentist' ? /Dentist/ : /Biscuit’s grooming/, scope)
        .first()
        .tap()
    } else if (step === 'New event') {
      await button(/^New event/, pane.getByRole('dialog')).tap()
      await pane.getByRole('dialog').getByLabel('Title', { exact: true }).waitFor()
    } else if (step === 'Add') {
      await button(step, pane.locator(r.scene === 'today' ? '.boardHeader' : '.calendar')).tap()
    } else await button(step).tap()
  }
  if (r.layout === 'frame' && r.name.startsWith('event')) {
    await pane.locator('.frameDay').waitFor()
    if (r.name === 'eventBusy') assert.equal(await pane.getByText('Dentist', { exact: true }).count(), 0)
  }
  if (r.name === 'search' || r.name === 'homeSearch') await pane.getByRole('searchbox').waitFor()
  if (r.name === 'homeFamily') await button('Show less').waitFor()
  if (r.name.endsWith('Rail')) await button('Collapse sidebar').waitFor()
  if (r.steps.length)
    await page.evaluate(async () => {
      await document.fonts.ready
      await Promise.all(
        Array.from(document.images)
          .filter((i) => i.currentSrc)
          .map((i) => i.decode()),
      )
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
    })
  assert.equal(await page.locator('.labError:visible,[role=alert]:visible').count(), 0)
  return page.screenshot({ animations: 'disabled', style: '.devTab{visibility:hidden}' })
}
