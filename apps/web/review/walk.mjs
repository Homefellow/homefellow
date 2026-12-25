import { boardJourney } from './board.mjs'
import { entryJourney } from './entry.mjs'
import { journey } from './journeys.mjs'

// Initial navigation may compile the WASM and enroll four devices in a
// fresh browser. Wait for the actual household before looking for a control.
// The shorter action timeout still applies once the app is interactive.
export async function openForReview(page, url) {
  await page.goto(url.href, { waitUntil: 'domcontentloaded', timeout: 45000 })
  if (url.pathname === '/')
    await page.locator('.stage[aria-busy="false"]').waitFor({ state: 'attached', timeout: 45000 })
}

// These paths start earlier in the same temporary household and drive real
// controls. The gallery's reopen link goes directly to the equivalent state.
const setup = ['welcome', 'naming', 'meetEmpty', 'typingName', 'meet', 'week', 'emptyToday']
const familySetup = [
  'familySetup',
  'parentPicture',
  'childPicture',
  'petPicture',
  'familyWeek',
  'familyCalendars',
  'calendarReview',
  'familyInvite',
]
const create = ['quickAdd', 'newEvent', 'newTodo']
const householdQueries = {
  searchFurnace: ['basement filter'],
  airFilter: ['air filter', /^Air filter Choose/],
  catalogHealth: ['medical insurance', 'Health insurance Insurer'],
  catalogCompany: ['Aetna', 'Aetna Insurance company'],
  catalogDoctor: ['pediatrics', 'Pediatrician Doctor'],
  catalogVet: ['vet', 'Vet'],
  catalogFridge: ['fridge', 'Fridge'],
  catalogCar: ['car', 'Car'],
  catalogPilot: ['pilot', /^Honda Pilot/],
}
const home = [...Object.keys(householdQueries), 'homeSearch', 'searchVet', 'pilot', 'add', 'carYear']
export async function walkTo(page, row, host) {
  const url = new URL(row.url, host)
  const scene = row.scene.startsWith('dark') ? url.searchParams.get('scene') : row.scene
  delete row.via
  const layout = url.searchParams.get('layout')
  const frame = layout === 'frame'
  page.setDefaultTimeout(15000)
  const button = (root, name) => root.getByRole('button', { name, exact: typeof name === 'string' })
  const start = async (name) => {
    if (name) {
      if (name !== url.searchParams.get('scene')) row.via = name
      url.searchParams.set('scene', name)
    }
    await openForReview(page, url)
  }
  if (scene === 'boardChores' || scene === 'boardDraft') {
    await start('today')
    if (scene === 'boardDraft') {
      await page.locator('.widget.groceries').getByLabel('Add to Groceries').fill('Apricots')
    } else {
      await page.locator('.widget.chores').evaluate((el) => el.scrollIntoView({ block: 'center' }))
    }
    return
  }
  if (scene === 'todaySearch') {
    await start('today')
    await page.locator('.board').waitFor()
    if (layout === 'mac') await page.keyboard.press('Meta+f')
    else if (layout === 'phone') await button(page.locator('.boardHeader'), 'Search').click()
    await page.getByRole('searchbox').fill('Biscuit')
    return
  }
  if (scene === 'today' || scene === 'todayChild' || scene === 'handoff') {
    await start('welcome')
    await button(page, 'Explore the Riveras').click()
    await button(page, 'Skip intro').click()
    await page.locator('.board').waitFor()
    if (scene === 'today') return
    await button(page, 'Preview controls').click()
    if (scene === 'todayChild') await page.getByLabel('Device', { exact: true }).selectOption('3')
    else await button(page, 'Share into Homefellow').click()
    await button(page, 'Hide controls').click()
    if (scene === 'handoff') await button(page, /Sample households/).waitFor()
    return
  }
  if (
    frame &&
    ['help', 'framePhotoGate', 'framePhotos', 'framePicker', 'photoRest', 'hubFrame'].includes(scene)
  ) {
    await start(scene === 'hubFrame' ? 'hubFrameStart' : 'today')
    await page.locator('.clock').click({ delay: 800 })
    const dialog = page.getByRole('dialog')
    const photos = button(dialog, 'Photo frame')
    await photos.waitFor()
    if (scene === 'help') return
    await photos.click()
    const pin = dialog.getByLabel('Grown-up code')
    await pin.waitFor()
    if (scene === 'framePhotoGate') return
    await pin.fill('2468')
    await button(dialog, 'Open photo frame').click()
    if (scene === 'framePicker' || scene === 'photoRest') await button(dialog, 'Add photos').click()
    if (scene === 'photoRest') {
      await button(dialog, 'Skipping stones').click()
      await button(dialog, 'Add 1 photo').click()
      await button(dialog, 'Done').click()
      await button(page, /^Rest screen/).click()
    }
    return
  }
  if (scene === 'forecast') {
    await start('weatherToday')
    await button(page, /Sample weather for Chicago/).click()
    return
  }
  if (await entryJourney({ page, scene, start, button })) return
  if (await boardJourney({ page, scene, layout, frame, start, button })) return
  if (await journey({ page, scene, layout, frame, start, button })) return
  if (['joinWhich', 'joinPicture', 'joinCalendar'].includes(scene)) {
    await start('welcome')
    await button(page, 'I have an invite').click()
    await button(page, 'A grown-up').click()
    await button(page, 'Accept local invite').click()
    await page.getByText('Which one are you?').waitFor()
    if (scene === 'joinWhich') return
    if (scene === 'joinPicture') {
      await button(page, 'Someone else').click()
      await page.getByRole('textbox', { name: 'Name' }).fill('Alex')
      await button(page, 'Add me').click()
      await page.getByText('A picture for you').waitFor()
    } else {
      await button(page, 'Jo').click()
      await button(page, 'Next').click()
      await button(page, 'Try a sample calendar').click()
      await page.getByText('Is this the same calendar?').waitFor()
    }
    return
  }
  if (scene === 'waiting' || scene === 'copyArrived') {
    await start('waiting')
    await page.locator('.waitingForCopy').waitFor()
    if (scene === 'copyArrived') await button(page, 'Resume local sync').click()
    return
  }
  if (['overdue', 'copyGap', 'copyBackup'].includes(scene)) {
    await start('overdue')
    await button(page, 'Carry on without it').waitFor()
    if (scene === 'copyGap') await button(page, 'Carry on without it').click()
    if (scene === 'copyBackup') await button(page, 'Bring in this backup').click()
    return
  }
  if (['removed', 'restored'].includes(scene)) {
    await start()
    await page.locator('.removedBackdrop').waitFor()
    return
  }
  if (['openCsv', 'savePhotos'].includes(scene)) {
    await start('handoff')
    const sheet = page.getByRole('dialog')
    await button(sheet, scene === 'openCsv' ? /Sample households/ : /Three sample photos/).click()
    if (scene === 'openCsv') await sheet.getByText(/new · .* to update/).waitFor()
    else await button(sheet, 'New collection').waitFor()
    return
  }
  if (['privateList', 'listOptions', 'deleteList'].includes(scene)) {
    await start('lists')
    await button(page.locator('.listIndex'), /^Birthday gifts/).click()
    if (scene !== 'privateList') await button(page.locator('.shopping'), 'More').click()
    if (scene === 'deleteList') await button(page.getByRole('dialog'), 'Delete list').click()
    return
  }
  if (scene === 'packingList' || scene === 'renamedList') {
    await start('lists')
    const form = page.getByRole('dialog')
    await button(page, 'New list').click()
    await form.getByLabel('Name', { exact: true }).fill('Packing')
    await button(form, 'Add list').click()
    await button(page.locator('.toast'), 'Dismiss').click()
    if (scene === 'renamedList') {
      await button(page.locator('.shopping'), 'More').click()
      await button(form, 'Edit list').click()
      await form.getByLabel('Name', { exact: true }).fill('Packing checklist')
      await button(form, 'Save').click()
      await button(page.locator('.toast'), 'Dismiss').click()
    }
    return
  }
  if (['groceryDraft', 'groceryEdit', 'groceryCheck', 'groceryUndo'].includes(scene)) {
    await start('groceries')
    const detail = page.locator('.shopping')
    if (scene === 'groceryDraft') {
      await detail.getByLabel('Add to Groceries').fill('Pears')
      return
    }
    await detail.getByRole('checkbox', { name: 'Cheddar', exact: true }).press('Shift+F10')
    await button(page.getByRole('dialog'), 'Edit').click()
    const form =
      layout === 'mac' ? page.getByRole('dialog') : detail.getByRole('form', { name: 'Edit item' })
    await form.getByLabel('Item', { exact: true }).fill('Pears ripe')
    await button(form, 'Save').click()
    if (scene === 'groceryEdit') return
    await detail.getByRole('checkbox', { name: 'Pears ripe' }).click()
    await detail.locator('.striking').waitFor({ state: 'hidden' })
    if (scene === 'groceryUndo') {
      await button(detail, 'Undo').click()
      await button(page.locator('.toast'), 'Dismiss').click()
    }
    return
  }
  if (['tickedItems', 'itemMenu', 'editItem', 'shareList', 'editList', 'listSwipe'].includes(scene)) {
    await start('groceries')
    const detail = page.locator('.shopping')
    await detail.waitFor()
    if (scene === 'tickedItems') {
      if (layout === 'mac')
        await detail.locator('.checkedRows').evaluate((el) => (el.scrollTop = el.scrollHeight))
      else await button(detail, /^4 ticked off$/).click()
    } else if (scene === 'shareList') await button(detail, 'Share').click()
    else if (scene === 'editList') {
      await button(detail, 'More').click()
      await button(page.getByRole('dialog'), 'Edit list').click()
    } else {
      const item = detail.locator('.listRow button.grow').first()
      if (scene === 'listSwipe' && layout !== 'mac') {
        const b = await item.boundingBox()
        await page.mouse.move(b.x + b.width * 0.85, b.y + b.height / 2)
        await page.mouse.down()
        await page.mouse.move(b.x + b.width * 0.23, b.y + b.height / 2, { steps: 10 })
        await page.mouse.up()
        await button(detail, 'Edit Cheddar').waitFor()
        await button(detail, 'Remove Cheddar').waitFor()
      } else {
        await item.click({ button: 'right' })
        if (scene === 'editItem') await button(page.getByRole('dialog'), 'Edit').click()
      }
    }
    return
  }
  if (scene === 'askVoice' || scene === 'voiceSettings') {
    await start('ask')
    await button(page, 'Voice').click()
    if (scene === 'voiceSettings') await button(page, 'Voice settings').click()
    return
  }
  if (['join', 'recover', 'joinFrame'].includes(scene)) {
    await start('welcome')
    await button(
      page,
      {
        join: 'I have an invite',
        recover: 'Use a recovery code',
        joinFrame: 'Make this a family screen',
      }[scene],
    ).click()
    await page.locator('.setup.' + scene).waitFor()
    return
  }
  if (
    setup.includes(scene) ||
    familySetup.includes(scene) ||
    scene === 'calendars' ||
    scene === 'invite'
  ) {
    await start('welcome')
    await page.locator('.setup.welcome').waitFor()
    if (scene === 'welcome') return
    await page.getByLabel('Household name').fill('The Riveras')
    if (scene === 'naming') return
    await button(page, 'Start a household').click()
    if (scene === 'meetEmpty') return
    if (layout !== 'mac') await button(page, 'You').click()
    await page.getByLabel('Your name').fill('Sam')
    if (scene === 'typingName') return
    await button(page, 'Add').click()
    if (scene === 'meet') return
    if (familySetup.includes(scene)) {
      const dialog = page.getByRole('dialog', { name: 'Edit face' })
      const cast = page.locator('.familyRow .cast')
      async function portrait(name, face) {
        await button(cast, name).click()
        if (name === 'Biscuit') await dialog.getByLabel('Kind of pet').selectOption('dog')
        if (name === 'Jo') await button(dialog, 'All faces').click()
        await button(page.getByRole('dialog'), face).click()
        await button(dialog, 'Done').click()
      }
      await portrait('Sam You', 'Dark curly hair, a full beard and a red jumper')
      for (const [name, label, face] of [
        ['Jo', 'Add a grown-up', 'Long red hair, freckles and a navy jumper'],
        ['Eli', 'Add a child', 'Curly brown hair and a mustard jumper'],
        ['Nora', 'Add a child'],
        ['Biscuit', 'Add a pet', 'A brown-and-white spaniel'],
      ]) {
        await button(cast, label).click()
        await page.getByRole('textbox', { name: label, exact: true }).fill(name)
        await button(page, 'Add').click()
        if (face) await portrait(name, face)
      }
      if (scene.endsWith('Picture')) {
        await button(
          cast,
          scene === 'parentPicture' ? 'Sam You' : scene === 'childPicture' ? 'Eli' : 'Biscuit',
        ).click()
        return
      }
      if (scene === 'familySetup') {
        await page
          .locator('.setup,.setupBody')
          .evaluateAll((nodes) => nodes.forEach((node) => node.scrollTo(0, 0)))
        return
      }
      await button(page, "That's everyone").click()
      await page.locator('.setup.week').waitFor()
      if (scene === 'familyWeek') return
      if (scene === 'calendarReview' || scene === 'familyCalendars') {
        await button(page, 'Try a sample calendar').click()
        await page.getByLabel('Work', { exact: true }).selectOption('busy_only')
        if (scene === 'familyCalendars') {
          await page
            .locator('.setup,.setupBody')
            .evaluateAll((nodes) => nodes.forEach((node) => node.scrollTo(0, 0)))
          return
        }
        await button(page, 'Continue').click()
      } else await button(page, 'Not now').click()
      return
    }
    await button(page, "It's just me").click()
    await page.locator('.setup.week').waitFor()
    if (scene === 'week') return
    if (scene === 'calendars') {
      await button(page, 'Try a sample calendar').click()
      return
    }
    await button(page, 'Not now').click()
    if (scene === 'invite') return
    await button(page, layout === 'mac' ? 'Enter your home' : 'Go to Today').click()
    await page.getByText('What’s coming up first?').waitFor()
    return
  }
  if (!frame && scene === 'homeMore') {
    await start('home')
    await button(page.locator('.home'), 'More questions').click()
    return
  }
  if (!frame && scene === 'homeGone') {
    await start('honda')
    await button(page.locator('.entityPage'), 'More').click()
    const dialog = page.getByRole('dialog')
    await button(dialog, 'No longer here…').click()
    await button(dialog, 'Sold').click()
    await button(dialog, 'Save').click()
    await button(page, /The Honda Sold/).waitFor()
    const notice = page.locator('.toast')
    await button(notice, 'Undo').waitFor()
    await button(notice, 'Dismiss').click()
    await button(page, /The Honda Sold/).evaluate((el) => el.scrollIntoView({ block: 'start' }))
    return
  }
  const areaNames = {
    homeKitchen: 'Kitchen',
    homeSystems: 'Home systems',
    homeVehicles: 'Vehicles',
    homePets: 'Pets',
    homeServices: 'Home services',
    homeUtilities: 'Utilities',
    homeCare: 'Family care',
    homeInsurance: 'Insurance',
  }
  if (!frame && Object.hasOwn(areaNames, scene)) {
    await start('home')
    if (layout !== 'mac')
      await button(page.locator('.areaGrid'), new RegExp('^' + areaNames[scene] + ' ')).click()
    return
  }
  const first =
    !frame && home.includes(scene)
      ? 'home'
      : (!frame && create.includes(scene)) || scene === 'filter'
        ? 'today'
        : undefined
  await start(first)
  await page.locator('.device').waitFor({ timeout: 18000 })
  if (scene === 'filter') await button(page.locator('.boardHeader'), 'Eli').click()
  if (first === 'home') {
    const header = page.locator('.home .pageHeader')
    if (scene === 'homeSearch' || Object.hasOwn(householdQueries, scene)) {
      if (layout !== 'tablet') await button(header, 'Search').click()
      const [query, select] = householdQueries[scene] ?? ['the vet']
      await page.locator('.home').getByRole('searchbox').fill(query)
      if (select) await button(page.locator('.placeResults'), select).click()
    } else {
      await button(header, 'Add').click()
      if (scene === 'add') return
      const sheet = page.getByRole('dialog')
      await sheet.getByRole('searchbox').fill(scene === 'searchVet' ? 'vet' : 'Pilot')
      if (scene === 'carYear') await button(sheet, 'Honda Pilot Car').click()
    }
  }
  if (!frame && create.includes(scene)) {
    await button(page.locator('.boardHeader'), 'Add').click()
    if (scene !== 'quickAdd')
      await button(
        page.getByRole('dialog'),
        scene === 'newEvent' ? 'Add an event' : 'Add a to-do',
      ).click()
  }
}
