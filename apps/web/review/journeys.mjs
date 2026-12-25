// Exercise the same controls a reviewer uses. The starting scene supplies
// the fixture and viewport, not the destination. No routes or clicks are
// injected into the app, and a missing control fails the capture.
const pages = {
  sam: 'Sam',
  eli: 'Eli',
  biscuit: 'Biscuit',
  honda: /^The Honda/,
  furnace: /^The furnace/,
  paws: /^Paws & Claws/,
}
const pet = {
  editBiscuit: ['Edit'],
  pictureBiscuit: ['Change picture'],
  fitBiscuit: ['Change picture', 'Choose a sample photo', 'Biscuit'],
  links: ['Choose a provider'],
  note: ['Add to page', 'Note'],
  history: ['More', 'History'],
  askAbout: ['Ask about Biscuit'],
}
const collections = {
  missingAddress: ['contacts', /^Missing an address/],
  bookMenu: ['contacts', 'Address book options'],
  removeContact: ['contact', 'More', 'Remove'],
  addressCheck: ['contact', 'Send address check'],
  collectionMenu: ['collection', 'More'],
  photoFilter: ['collection', 'Show'],
  photoSources: ['collection', 'Add photos'],
  sampleFiles: ['collection', 'Add photos', /^From files/],
  curate: ['collection', 'Add photos', /^Curate a folder/],
  curateFolder: ['collection', 'Add photos', /^Curate a folder/, /^All photos/],
  collection: ['photos', /^2026 holiday cards/],
  editCollection: ['collection', 'More', 'Edit'],
  shot: ['collection', 'Golden hour'],
  newCollection: ['photos', 'New collection'],
  addPhotos: ['collection', 'Add photos'],
  cardKit: ['collection', 'Export card kit'],
  contact: ['contacts', /^The Miller Family/],
  editContact: ['contact', 'More', 'Edit'],
  addContact: ['contacts', 'Add a household'],
  importCsv: ['contacts', 'Address book options', 'Import CSV'],
  exportCsv: ['contacts', 'Address book options', 'Export CSV'],
}
const settings = {
  devices: /^Devices$/,
  settingsCalendars: /^(Connected calendars|Calendars)$/,
  pair: 'Invite someone',
  screenSettings: 'Devices',
  recovery: /^Recovery code/,
  movingOut: 'Someone moving out',
  appSettings: /^Household apps/,
  weather: /^Weather/,
  about: /^About/,
}
const tabs = {
  home: 'Household',
  lists: /^Lists( \d+ items? to get)?$/,
  ask: 'Ask',
  apps: 'Apps',
  chores: 'Chores',
  contacts: 'Address book',
  photos: 'Photos',
}
export async function journey({ page, start, scene, frame, layout, button }) {
  const nav = page.locator('nav[aria-label="Main"]')
  const dialog = page.getByRole('dialog')
  const tap = async (name, root = page) => button(root, name).first().click({ timeout: 7000 })
  const follow = async (from, ...steps) => {
    await start(from)
    for (const label of steps) await tap(label)
  }
  if (scene === 'policy') {
    await start('add')
    await dialog.getByRole('searchbox').fill('auto insurance')
    await tap('Car insurance Insurer', dialog)
    await dialog.getByLabel('Name', { exact: true }).fill('Harbor Mutual')
    await tap('Next', dialog)
    await tap('The Honda', dialog.locator('.targets'))
    await tap('Add policy or contact details', dialog)
    await dialog
      .getByRole('region', { name: 'Policy or member number' })
      .getByRole('textbox', { name: 'Number', exact: true })
      .fill('RIV-4471')
    await tap('Add Harbor Mutual', dialog)
    await tap('Edit', page.locator('.entityPage'))
    await dialog.getByLabel('Claims number', { exact: true }).fill('555-0102')
    await tap('Next renewal Choose', dialog)
    await dialog.getByLabel('Next renewal year').selectOption('2027')
    await dialog.getByLabel('Next renewal month').selectOption('04')
    await tap('Save', dialog)
    await tap('Dismiss', page.locator('.toast'))
    await button(page, /Next renewal.*April 2027/).waitFor()
  } else if (scene === 'newPhone') await follow('devices', 'Set up a new phone of mine')
  else if (scene === 'biscuitService') await follow('biscuit', /^Log care/)
  else if (scene === 'hondaService') await follow('honda', /^Log maintenance/)
  else if (['editSam', 'editPaws', 'editHonda', 'editFurnace'].includes(scene))
    await follow(scene.slice(4).toLowerCase(), 'Edit')
  else if (['eliBirthday', 'biscuitBorn', 'hondaYear', 'hondaModel'].includes(scene)) {
    const [from, label] = {
      eliBirthday: ['eli', /^Birthday/],
      biscuitBorn: ['biscuit', /^Born/],
      hondaYear: ['honda', /^Year/],
      hondaModel: ['honda', /^Model/],
    }[scene]
    await start(from)
    const column = button(page.locator('.factGrid'), label).first()
    await column.evaluate((el) => el.scrollIntoView({ block: 'center', inline: 'nearest' }))
    await column.click()
  } else if (scene === 'hondaOil') await follow('honda', 'Add a detail', 'Oil change every')
  else if (scene === 'discardEvent') {
    await start('newEvent')
    await tap('Tomorrow', dialog)
    await tap('Cancel', dialog)
  } else if (scene === 'otherPhone') await follow('devices', /^Jo’s phone/)
  else if (scene === 'removePhone') await follow('otherPhone', 'Remove device')
  else if (scene === 'hub') await follow('hubStart', 'Devices')
  else if (scene === 'hubSettings') await follow('hub', /^Home hub/)
  else if (scene === 'hubPhotos') {
    await start('hubReady')
    if (layout === 'phone') await tap('Apps', nav)
    await tap(/^Photos( |$)/, page.locator('.appLibrary'))
  } else if (scene === 'hubLibrary') await follow('hubPhotos', /^Home library/)
  else if (scene === 'hubPhoto') await follow('hubLibrary', /^Golden hour,/)
  else if (scene === 'hubSelection') {
    await start('hubLibrary')
    const library = page.locator('.hubLibrary')
    await tap('Select', library)
    await tap(/^Golden hour,/, library)
    await tap(/^Biscuit,/, library)
  } else if (Object.hasOwn(pages, scene)) {
    await start('home')
    const area = { honda: /^Vehicles /, furnace: /^Home systems /, paws: /^Pets / }[scene]
    if (area && layout !== 'mac') await tap(area, page.locator('.areaGrid'))
    const root = page.locator(area ? '.areaRow' : '.home .cast')
    if (!area && !(await button(root, pages[scene]).count()))
      await tap(/^Show all \(/, page.locator('.familyPortraits'))
    await tap(pages[scene], root)
  } else if (Object.hasOwn(pet, scene)) await follow('biscuit', ...pet[scene])
  else if (scene === 'addressCheck' && layout === 'mac') await follow('contact', 'Copy address check')
  else if (layout === 'tablet' && (scene === 'importCsv' || scene === 'addContact')) {
    await start('contacts')
    if (await page.locator('.addressLibrary').count()) await tap('Add', page.locator('.contactList'))
    else if (scene === 'importCsv') await tap('Address book options')
    await tap(scene === 'importCsv' ? 'Import CSV' : 'Add a household')
  } else if (scene === 'removeContact' && layout === 'mac')
    await follow('contact', 'Address book options', 'Remove')
  else if (scene === 'addPhotos' && layout === 'mac')
    await follow('collection', 'Add photos', /^From Photos/)
  else if (scene === 'editContact' && layout === 'mac')
    await follow('contact', 'Address book options', 'Edit')
  else if (scene === 'photoGroups') {
    await start('collection')
    if (layout === 'mac') await page.getByLabel('Show', { exact: true }).selectOption('Group shots')
    else {
      await tap('Show')
      await tap('Group shots', dialog)
    }
  } else if (Object.hasOwn(collections, scene)) await follow(...collections[scene])
  else if (Object.hasOwn(settings, scene)) {
    await follow('settings', settings[scene])
    if (scene === 'screenSettings') await tap(/^Kitchen/)
    if (scene === 'weather') {
      await tap(/^Chicago, IL 60601/)
      await tap('Dismiss', page.locator('.toast'))
      if (layout !== 'mac') await tap(/^Weather/)
      await page.getByRole('searchbox', { name: 'Example city or postal code' }).waitFor()
    }
  } else if (Object.hasOwn(tabs, scene)) {
    const name = tabs[scene]
    if (layout === 'phone' && ['photos', 'contacts'].includes(scene)) await follow('home', name)
    else if (!frame && ['photos', 'contacts', 'lists', 'chores'].includes(scene)) {
      await start('apps')
      await tap(name, page.locator('.appLibrary'))
    } else {
      await start('today')
      await tap(name, nav)
    }
  } else if (scene === 'settings') await follow('today', 'Settings')
  else if (scene === 'customize') await follow('today', /^Customize( Today)?$/)
  else if (scene === 'shortcuts') {
    await start('apps')
    if (layout !== 'phone') {
      await tap('Shortcuts', page.locator('.appLibrary'))
      await tap('Edit shortcuts', dialog)
    }
  } else if (scene === 'event' || scene === 'eventOwn' || scene === 'editEvent') {
    const fromAgenda = scene === 'event' && layout === 'tablet'
    await start(fromAgenda ? 'calendar' : 'today')
    const name = scene === 'event' ? /Dentist/ : /Biscuit’s grooming/
    await tap(name, page.locator(fromAgenda ? '.personalAgenda' : '.board'))
    if (frame) await tap(name, page.locator('.frameDay'))
    if (scene === 'editEvent') await tap('Edit', dialog)
  } else if (scene === 'todos') await follow('today', 'All to-dos')
  else if (scene === 'calendar' || scene === 'calendarWeek' || scene === 'calendarMonth') {
    if (frame) {
      await start('today')
      await tap(scene === 'calendarWeek' ? 'Week' : 'Month', nav)
    } else {
      await start(scene === 'calendar' || layout === 'mac' ? 'today' : 'calendar')
      if (scene === 'calendar' || layout === 'mac') await tap('Calendar')
      if (scene !== 'calendar')
        await tap(scene === 'calendarMonth' ? 'Month' : 'Week', page.locator('.calendar'))
    }
  } else if (scene === 'groceries') await follow('lists', /^Groceries/)
  else if (scene === 'addList') await follow('lists', 'New list')
  else if (scene === 'listen' || scene === 'type')
    await follow(
      'groceries',
      !frame ? 'Voice entry' : scene === 'listen' ? 'Say it with voice entry' : /^Type/,
    )
  else if (scene === 'newReward') await follow('chores', 'New reward')
  else if (scene === 'newChore') {
    if (layout === 'mac') await follow('chores', 'New chore')
    else await follow('chores', 'Add', /^New chore/)
  } else if (scene === 'askDemo') {
    // The editable debug example and the visitor's recorded questions
    // are distinct. Check the preset, clear it and pick it again.
    await start('askDemo')
    const question = page.getByLabel('Question', { exact: true })
    const weekend = 'What’s on this weekend?'
    if ((await question.inputValue()) !== weekend) throw Error('Missing editable weekend question')
    await question.fill('')
    await tap(weekend)
    const setup = page.locator('.askSetup')
    if (await setup.isVisible()) await tap('Cancel', setup)
    if ((await question.inputValue()) !== weekend)
      throw Error('Weekend starter did not fill the composer')
    await question.blur()
  } else if (scene === 'askModel' || scene === 'askHelp') {
    await start('ask')
    if (await button(page, 'Chats').first().isVisible()) await tap('Chats')
    if (
      await button(page, /^Ask uses/)
        .first()
        .isVisible()
    )
      await tap(/^Ask uses/)
    else {
      // Mac has no history column until the first conversation.
      await page.getByLabel('Question', { exact: true }).fill('Who’s Biscuit’s vet?')
      await tap('Set up Ask')
      if (await button(page, 'Download options').isVisible()) await tap('Download options')
    }
    await dialog.getByText('How Ask works', { exact: true }).first().waitFor()
    if (scene === 'askHelp') await tap('How Ask works', dialog)
  } else if (scene === 'chats' && layout === 'phone') await follow('ask', 'Chats')
  else return false
  return true
}
