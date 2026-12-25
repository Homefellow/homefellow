import { test, expect, start, btn, view, dialog, device, scene, clean } from './helpers'

test('The calendar editor moves a source event while the other phone adds a family note', async ({
  page: p,
}) => {
  await start(p, 'phone', 1460, 940)
  const v = view(p),
    m = dialog(v)
  await btn(v, /Dentist/).click()
  await btn(m, 'Edit in Family').click()
  await expect(m).toContainText('Family example calendar')
  const notes = m.getByLabel('Calendar notes')
  await expect(notes).toHaveValue('Bring the retainer case.')
  await m.getByLabel('Title', { exact: true }).fill('Dental check')
  await m.getByLabel('Place', { exact: true }).fill('West clinic')
  await m.getByLabel('Starts', { exact: true }).fill('10:30')
  await expect(m.getByLabel('Ends', { exact: true })).toHaveValue('11:30')
  await btn(m, 'Tomorrow').click()
  await notes.fill(
    'Spare case. Call 312-555-0118. See https://example.org/map. Email office@example.org.',
  )
  await btn(m, 'Cancel').click()
  await btn(m, 'Keep editing').click()
  await device(p, 1)
  await btn(v, /Dentist/).click()
  await expect(btn(m, /Edit/)).toHaveCount(0)
  await btn(m, 'Add a note').click()
  await m.getByLabel('Note', { exact: true }).fill('Pack a book')
  await btn(m, 'Save').click()
  await device(p, 0)
  await btn(m, 'Save').click()
  await expect(v.getByRole('status')).toContainText('Updated in Family')
  await device(p, 1)
  await expect(m).toContainText('Dental check')
  await expect(m).toContainText('Tuesday, December 15, 10:30 to 11:30 am')
  await expect(m).toContainText('West clinic')
  await expect(btn(m, /Pack a book/)).toContainText('Jo, December 14')
  await expect(btn(m, 'Eli')).toBeVisible()
  for (const [target, label] of [
    ['312-555-0118', 'Call'],
    ['https://example.org/map', 'Open link'],
    ['office@example.org', 'Email'],
  ]) {
    await btn(m, target).click()
    await expect(m).toHaveAccessibleName(label)
    await expect(m).toContainText(target)
    await expect(btn(m, 'Copy')).toBeVisible()
    if (label === 'Open link') {
      await expect(btn(m, 'Open example.org')).toBeVisible()
      await expect(m.locator('a[href]')).toHaveCount(0)
    } else {
      await expect(m.getByRole('link')).toHaveAttribute(
        'href',
        label === 'Call' ? 'tel:3125550118' : 'mailto:office@example.org',
      )
    }
    await btn(m, 'Close').click()
  }
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await scene(p, 'calendar')
  await expect(btn(v, /Dental check/)).toHaveCount(1)
  await expect(btn(v, /Dinner with Gran/)).toHaveCount(1)
  await expect(btn(v, /Dentist/)).toHaveCount(0)
  await clean(p)
})

test('Moving the example sender locks an open editor and carries edits and removals across privacy changes', async ({
  page: p,
}) => {
  test.setTimeout(80_000)
  await start(p, 'phone', 1460, 940)
  const v = view(p),
    m = dialog(v)
  async function settings() {
    await btn(v, 'Settings').click()
    await btn(v, 'Connected calendars').click()
  }
  async function closeSettings() {
    await btn(m, 'Done').click()
    await btn(v, 'Done').click()
  }
  await btn(v, /Dentist/).click()
  await btn(m, 'Edit in Family').click()
  await m.getByLabel('Title', { exact: true }).fill('Dental check')
  await btn(m, 'Save').click()
  await btn(v, /Dental check/).click()
  await btn(m, 'Edit in Family').click()
  await m.getByLabel('Title', { exact: true }).fill('Outdated name')
  await device(p, 1)
  await settings()
  await btn(m, 'Link to Family').click()
  await btn(m, 'Keep Family up to date from this device').click()
  await btn(m, 'Use this device').click()
  await closeSettings()
  await expect(btn(v, /Dental check/)).toHaveCount(1)
  await device(p, 0)
  await expect(m).toContainText('no longer available to edit')
  await expect(btn(m, 'Save')).toHaveCount(0)
  await btn(m, 'Close').click()
  await expect(m).toContainText('Jo’s phone')
  await expect(btn(m, /Edit/)).toHaveCount(0)
  await device(p, 1)
  await btn(v, /Dental check/).click()
  await btn(m, 'Edit in Family').click()
  await btn(m, 'Remove from Family').click()
  await btn(m, 'Cancel').click()
  await expect(m.getByLabel('Title', { exact: true })).toHaveValue('Dental check')
  await btn(m, 'Remove from Family').click()
  await btn(m, 'Remove').click()
  await expect(btn(v, /Dental check/)).toHaveCount(0)
  await device(p, 0)
  await expect(m).toContainText('no longer here')
  await btn(m, 'Close').click()
  await device(p, 1)
  await settings()
  await m.getByLabel('Share Family').selectOption('busy_only')
  await m.getByLabel('Share Family').selectOption('everything')
  await closeSettings()
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await settings()
  await btn(m, 'Keep Family up to date from this device').click()
  await btn(m, 'Use this device').click()
  await closeSettings()
  await scene(p, 'calendar')
  await expect(btn(v, /Dental check|Dentist|Outdated name/)).toHaveCount(0)
  await expect(btn(v, /Dinner with Gran/)).toHaveCount(1)
  await expect(btn(v, /Parent-teacher evening/)).toHaveCount(1)
  await clean(p)
})

test('An example series keeps its first date and changes on all phones from a later occurrence', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1480, 1030)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Planner').click()
  await btn(v.locator('.personalAgenda'), /Soccer/)
    .nth(2)
    .click()
  await btn(m, 'Edit in Kids').click()
  await expect(m).toContainText('Changes apply to the whole series.')
  await expect(btn(m, 'Today')).toHaveAttribute('aria-pressed', 'true')
  await m.getByLabel('Title', { exact: true }).fill('Evening practice')
  await m.getByLabel('Starts', { exact: true }).fill('18:00')
  await btn(m, 'Save').click()
  await device(p, 1)
  await scene(p, 'calendar')
  const events = btn(v.locator('.personalAgenda'), /Evening practice/)
  await expect(events.nth(2)).toContainText('6 to 7 pm')
  await expect(events.first()).toContainText('Nora')
  await expect(btn(v, /Soccer/)).toHaveCount(0)
  await events.first().click()
  await expect(btn(m, /Edit/)).toHaveCount(0)
  await expect(m).toContainText('Monday, December 14')
  await clean(p)
})

test('The Mac reopens a long calendar note in full and re-saves the complete source on a rename', async ({
  page: p,
}) => {
  await start(p)
  const v = view(p),
    m = dialog(v)
  await btn(v, /Dentist/)
    .first()
    .click()
  await btn(m, 'Edit in Family').click()
  const note = 'Retainer case. '.repeat(275) + 'Last line.'
  const notes = m.getByLabel('Calendar notes')
  await notes.fill(note)
  await btn(m, 'Save').click()
  await p.reload()
  await btn(v, /Dentist/)
    .first()
    .click()
  await expect(m).toContainText('The rest is in the source calendar.')
  await expect(m).not.toContainText('Last line.')
  await btn(m, 'Edit in Family').click()
  await expect(notes).toHaveValue(note)
  await m.getByLabel('Title', { exact: true }).fill('Dental check')
  await btn(m, 'Save').click()
  await btn(v, /Dental check/)
    .first()
    .click()
  await btn(m, 'Edit in Family').click()
  await expect(notes).toHaveValue(note)
  await clean(p)
})
test('A sender with a shortened source note can move the event without replacing the original text', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  const takeOver = async (index: number) => {
    await device(p, index)
    await btn(v, 'Settings').click()
    await btn(v, 'Connected calendars').click()
    if (index) await btn(m, 'Link to Family').click()
    await btn(m, 'Keep Family up to date from this device').click()
    await btn(m, 'Use this device').click()
    await btn(m, 'Done').click()
    await btn(v, 'Done').click()
  }
  const full = 'Bring a spare case. '.repeat(201) + 'Original ending.'
  await btn(v, /Dentist/).click()
  await btn(m, 'Edit in Family').click()
  await m.getByLabel('Calendar notes').fill(full)
  await btn(m, 'Save').click()
  await takeOver(1)
  await btn(v, /Dentist/).click()
  await btn(m, 'Edit in Family').click()
  await expect(m).toContainText('Only part of the calendar notes')
  await expect(m.getByLabel('Calendar notes')).toHaveCount(0)
  await m.getByLabel('Starts', { exact: true }).fill('11:00')
  await btn(m, 'Save').click()
  await takeOver(0)
  await btn(v, /Dentist/).click()
  await expect(m).toContainText('11 am to 12 pm')
  await btn(m, 'Edit in Family').click()
  await expect(m.getByLabel('Calendar notes')).toHaveValue(full)
  await clean(p)
})
