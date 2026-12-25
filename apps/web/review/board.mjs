// Use the controls and the same sample code as the ordinary Riveras.
const layouts = { byPerson: /^By person/, threeDays: /^Three days/, basics: /^Just the basics/ }
export async function boardJourney({ page, start, layout, scene, frame, button }) {
  const dialog = page.getByRole('dialog')
  const tap = (name, root = page) => button(root, name).first().click({ timeout: 6500 })
  const dismiss = () => tap('Dismiss', page.locator('.toast'))
  if (Object.hasOwn(layouts, scene)) {
    const weather = scene === 'threeDays'
    await start(weather ? 'forecast' : 'today')
    if (weather) await tap(/^(Close|Done)$/, dialog)
    await tap(/^Customize( Today)?$/)
    const live = layout === 'mac' && !frame
    await tap(layouts[scene], live ? dialog.getByRole('group', { name: 'Starter layouts' }) : dialog)
    if (frame) await dialog.getByLabel('Grown-up code').fill('2468')
    await tap(live ? 'Done' : 'Save', dialog)
    if (!live) await dismiss()
  } else if (scene === 'frameAllDay') {
    await start('calendarWeek')
    await tap('Thu 17', page.locator('.sevenDays'))
    await page.locator('.frameAllDay').waitFor()
  } else if (scene === 'dayList') {
    await start('day')
    await tap('Day options')
    if (await page.locator('.dayAsList').isVisible()) {
      // At the largest text size Day already uses the readable list.
      await tap('Previous day', dialog)
      await tap('Day options')
      await tap('Next day', dialog)
    } else await tap('Show as list', dialog)
    await page.locator('.dayAsList').getByText('Eli’s field trip', { exact: true }).first().waitFor()
  } else if (scene === 'dayEmpty') {
    await start('calendarMonth')
    const grid = page.locator('.calendar .monthGrid')
    await tap(/^Sunday, December 20/, grid)
    await tap(/^Sunday, December 20/, grid)
  } else if (scene === 'calendarAdd') {
    await start('calendar')
    await tap(layout === 'mac' ? 'Add to Monday' : 'Add', page.locator('.calendar'))
  } else if (scene === 'calendarWeather') {
    await start('forecast')
    await tap(/^(Close|Done)$/, dialog)
    await tap('Calendar')
    await tap('Week', page.locator('.calendar'))
  } else if (scene === 'agendaLater') {
    await start('calendar')
    const list = page.locator('.personalAgenda')
    await list.waitFor()
    // Each scroll extends the agenda until the final year is in view.
    await page.waitForFunction(() => {
      const items = document.querySelector('.personalAgenda')
      items.scrollTop = items.scrollHeight
      return !items.querySelector('.extendAgenda')
    })
    await list.locator('.later').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  } else if (scene === 'day') {
    await start(frame || layout === 'mac' ? 'calendarWeek' : 'calendar')
    await tap(frame ? 'Mon 14' : layout === 'mac' ? 'Day' : 'Thursday, December 17')
  } else if (scene === 'eventCalendar') {
    await start('newEvent')
    await tap('Another day', dialog)
    if (layout === 'mac') {
      await tap(/^Day: /, dialog)
      await page.getByRole('dialog', { name: 'Choose day' }).waitFor()
    } else await page.getByRole('group', { name: 'Choose event date' }).waitFor()
  } else if (scene === 'todoAbout') {
    await start('newTodo')
    await tap(/^What’s it about[?] /, dialog)
    await page.getByRole('dialog', { name: 'What’s it about?' }).waitFor()
  } else if (scene === 'firstDue') {
    await start('repeating')
    await tap('Every month', dialog)
    await tap('Not sure', dialog)
    await dialog.getByText('When should the first one be?').waitFor()
  } else if (scene === 'beforeTodo') {
    await start('todos')
    await tap(/^Take Biscuit to the groomer/, page.locator('.taskSections'))
    const detail =
      layout === 'mac' ? page.locator('.taskDetailPane:visible,.overlay .sheet:visible') : dialog
    await tap('More', detail)
    await tap('Add a to-do before this', detail)
  } else if (scene === 'repeating') {
    await start('newTodo')
    if (layout === 'mac') await dialog.getByLabel('When?').selectOption('repeats')
    else {
      await tap('Again and again', dialog)
      await dialog.getByLabel('Title', { exact: true }).focus()
    }
  } else if (scene === 'editTodo' || scene === 'booking') {
    await start('todos')
    await tap(/^Take Biscuit to the groomer/, page.locator('.taskSections'))
    await tap(
      scene === 'editTodo' ? 'Edit' : 'Book an appointment',
      layout === 'mac' ? page.locator('.taskDetailPane:visible,.overlay .sheet:visible') : dialog,
    )
  } else if (scene === 'todo' && layout !== 'mac') {
    await start('todos')
    await tap(/^Book Biscuit’s grooming/, page.locator('.taskSections'))
  } else if (scene === 'reminders') {
    await start('todos')
    await tap('Reminders')
  } else if (scene === 'reminderOffer') {
    await start('newTodo')
    await dialog.getByLabel('Title', { exact: true }).fill('Label storage bins')
    if (layout === 'mac') {
      await dialog.getByLabel('When?').selectOption('on')
      await tap(/^Due: /, dialog)
    } else await tap('By a day', dialog)
    await tap('Tuesday, December 29, 2026')
    await tap('Add to-do', dialog)
    await button(dialog, 'Preview reminders').waitFor()
    await dismiss()
  } else if (scene === 'beforeEvent') {
    await start('calendar')
    const trip = button(page, /Eli’s field trip/).first()
    // Leave the appointment visible with surrounding context behind the sheet.
    if (layout !== 'mac')
      await trip.evaluate((el) => el.scrollIntoView({ block: 'center', inline: 'nearest' }))
    await trip.click()
    await tap('Add a to-do before this', dialog)
  } else if (scene === 'todo' && layout === 'mac') {
    await start('today')
    await tap(/^Renew the Honda/, page.locator('.board'))
  } else if (frame && scene === 'newEvent') {
    await start('today')
    await tap('Add to Today’s schedule')
  } else if (frame && scene === 'who') {
    await start('today')
    await tap(/^Renew the Honda/, page.locator('.board'))
  } else if (frame && scene === 'rest') {
    await start('today')
    await tap(/^Rest screen/)
  } else if (scene === 'rewardReached' || (frame && ['ticked', 'code', 'give'].includes(scene))) {
    // A fresh tap on this screen can be undone without the code for five seconds.
    await start(scene === 'code' ? 'ticked' : 'chores')
    const eli = page.getByRole('region', { name: 'Eli’s chores' })
    await tap(/^Feed Biscuit.*Eli/, eli)
    if (scene === 'ticked') await dismiss()
    if (scene === 'rewardReached' || scene === 'give') {
      await tap(/^Make the bed.*Eli/, eli)
      if (scene === 'give') {
        await tap('Back to chores')
        await tap('Mark given', eli)
      }
    }
  } else return false
  return true
}
