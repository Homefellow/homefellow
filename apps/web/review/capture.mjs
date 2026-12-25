import { openForReview, walkTo } from './walk.mjs'

// These views aren't screenshots in the gallery. The accessibility and
// rendered-contrast audits must nevertheless check the same set of pages.
export function entryViews(rows) {
  const views = [
    { id: 'review', width: 1440, height: 960, url: '/gallery/' },
    { id: 'landing', width: 1440, height: 960, url: '/' },
  ]
  const unpaired = rows.find((row) => !row.reference)
  if (unpaired)
    views.push({ id: 'review-gap', width: 390, height: 844, url: '/gallery/#' + unpaired.id })
  return views
}

// Each parallel page opens a fresh WASI household. Let the review share
// a machine with a simulator or test run without exhausting memory.
export function runWorkers(work, defaultCount = 4) {
  const count = Number(process.env.HF_GALLERY_WORKERS ?? defaultCount)
  if (!Number.isSafeInteger(count) || count < 1)
    throw Error('HF_GALLERY_WORKERS must be a positive integer')
  return Promise.all(Array.from({ length: count }, () => work()))
}

// The guided path and the gallery link must land in the same state in
// separate contexts. Share the clock, viewport and checks, not the route.
export async function capture(browser, host, r, direct = false, panel) {
  return withScene(browser, host, r, direct, async (page) => {
    // The archived Mac weather reference contains just the popover. Keep a
    // second Playwright capture from this very same view for inspection.
    if (panel)
      await panel(
        await page.locator('.mac .sheet:has(.forecastNow)').screenshot({ animations: 'disabled' }),
      )
    return page.screenshot({ animations: 'disabled', style: '.devTab{visibility:hidden}' })
  })
}

export async function withScene(browser, host, r, direct, inspect, initScript) {
  const page = await browser.newPage({
    viewport: { width: r.width, height: r.height },
    locale: 'en-US',
    timezoneId: 'America/Chicago',
    reducedMotion: 'reduce',
  })
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text())
  })
  page.on('request', (req) => {
    if (!req.url().startsWith(host + '/')) errors.push('Unexpected origin')
  })
  try {
    if (initScript) await page.addInitScript({ path: initScript })
    await page.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
    if (direct) await openForReview(page, new URL(r.url, host))
    else await walkTo(page, r, host)
    await page.mouse.move(2, 2)
    await waitForSetup(page, r.scene, r.url.includes('layout=mac'))
    if (r.device === 'laptop' && r.scene === 'askAbout')
      await page.locator('.sheet .macAskHead').getByText('Ask', { exact: true }).waitFor()
    if (r.device === 'laptop' && ['event', 'todo'].includes(r.scene))
      await page.locator('.detailPopover .sheet').waitFor()
    if (['framePhotos', 'hubFrame'].includes(r.scene))
      await page.getByRole('dialog', { name: 'Resting screen photos' }).waitFor()
    if (r.scene === 'framePhotoGate') await page.getByLabel('Grown-up code').waitFor()
    // Both routes prepare the photo files asynchronously. Capture the
    // usable export, never the interim sheet while the ZIP is assembling.
    if (r.scene === 'cardKit')
      await page
        .locator('.sheet')
        .getByRole('button', { name: 'Download card kit', exact: true })
        .and(page.locator(':enabled'))
        .waitFor()
    if (r.scene === 'editItem') await page.getByLabel('Item', { exact: true }).waitFor()
    if (r.scene === 'framePicker') await page.getByRole('dialog', { name: 'Add photos' }).waitFor()
    if (r.scene === 'photoRest') await page.locator('.restImage.photosOn').waitFor()
    if (r.scene === 'joinWhich') await page.getByText('Which one are you?').waitFor()
    if (r.scene === 'joinPicture') await page.getByText('A picture for you').waitFor()
    if (r.scene === 'joinCalendar') await page.getByText('Is this the same calendar?').waitFor()
    if (
      [
        'ask',
        'darkAsk',
        'askDemo',
        'askUntagged',
        'askAbout',
        'chats',
        'askModel',
        'askHelp',
        'askVoice',
        'voiceSettings',
        'listen',
      ].includes(r.scene)
    )
      await page.getByText('Checking this browser…').first().waitFor({ state: 'hidden' })
    await page.locator('.splash').waitFor({ state: 'hidden' })
    // Thumbnails below the gallery fold load only on scroll. The gallery
    // image check decodes the full inventory independently.
    if (r.url.startsWith('/gallery/')) await page.locator('#right img').waitFor()
    else
      await page.waitForFunction(
        () =>
          document.fonts.status === 'loaded' &&
          Array.from(document.images).every((i) => i.complete && i.naturalWidth > 0),
      )
    await page.evaluate(async () => {
      await document.fonts.ready
      // WebKit can know a JPEG's dimensions before it has pixels for the
      // first paint. Wait for the selected photo as well as its thumbnails.
      await Promise.all(
        Array.from(document.images)
          .filter((i) => i.currentSrc && i.loading !== 'lazy')
          .map((i) => i.decode()),
      )
      await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())))
    })
    const bad = await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          '.labError,[role=alert],.viewport,.content,.scroll,.sheetBody,.setup,.board',
        ),
      ]
        .filter(
          (el) =>
            el.matches('.labError,[role=alert]') ||
            el.scrollWidth > el.clientWidth + 2 ||
            (el.matches('.viewport') && (el.scrollLeft || el.scrollTop)),
        )
        .map((el) => el.className),
    )
    if (await page.getByText('This destination is unavailable.', { exact: true }).count())
      errors.push('This destination is unavailable.')
    if (bad.length || errors.length || (await page.getByText('Couldn’t open this screen').count()))
      throw Error(JSON.stringify({ bad, errors }))
    return await inspect(page)
  } catch (e) {
    throw Error(r.id + ' ' + e.message + ' ' + errors.join(', '))
  } finally {
    await page.close()
  }
}

// Some setup pages mount before the example worker has created the local
// household. Wait for the interactive state before inspecting or navigating.
export async function waitForSetup(page, scene, mac = false) {
  if (scene === 'waiting') await page.getByRole('button', { name: 'Resume local sync' }).waitFor()
  if (scene === 'copyArrived') await page.getByText('Your home is up to date.').waitFor()
  if (scene === 'overdue') await page.getByRole('button', { name: 'Carry on without it' }).waitFor()
  if (scene === 'copyGap') await page.locator('.copyGap').first().waitFor()
  if (scene === 'copyBackup') await page.getByText('Backup brought in.').waitFor()
  if (['join', 'recover'].includes(scene)) await page.locator('.setupPage .solid').waitFor()
  if (scene === 'joinFrame') {
    await page.getByRole('img', { name: 'Local pairing code' }).waitFor()
    await page.getByRole('button', { name: 'Scan with the other device' }).waitFor()
  }
  if (['calendars', 'familyCalendars'].includes(scene))
    await page
      .getByRole('group', { name: 'Owner of Family' })
      .getByRole('button', { name: 'Sam' })
      .waitFor()
  if (['invite', 'familyInvite'].includes(scene)) await page.getByText('Kitchen screen').waitFor()
  if (['familyWeek', 'week', 'firstWeek'].includes(scene)) {
    if (mac) await page.locator('.weekColumns h2').filter({ hasText: 'Riveras' }).waitFor()
    else await page.locator('.weekSample').waitFor()
  }
  if (scene === 'calendarReview') await page.locator('.setup.review button.solid:enabled').waitFor()
  if (['parentPicture', 'childPicture', 'petPicture'].includes(scene))
    await page.getByRole('dialog', { name: 'Edit face' }).waitFor()
}
