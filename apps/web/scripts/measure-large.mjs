// Run separately so the 2,060-event fixture never inflates first-use timings.
import { strict as assert } from 'node:assert'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { chromium, webkit } from '@playwright/test'

const local = process.env.PREVIEW
  ? null
  : spawn(process.execPath, ['scripts/serve.mjs'], {
      env: { ...process.env, PORT: '0', BUILD_DIR: 'dist', HF_ASK_GGUF: '' },
    })
try {
  local?.stderr.pipe(process.stderr)
  const origin =
    process.env.PREVIEW ||
    'http://127.0.0.1:' + (await once(local.stdout, 'data'))[0].toString().trim().split(' ').pop()
  for (const engine of [chromium, webkit]) {
    const browser = await engine.launch()
    try {
      const p = await browser.newPage({
        viewport: { width: 1440, height: 960 },
        locale: 'en-US',
        timezoneId: 'America/Chicago',
      })
      const errors = []
      p.on('pageerror', (e) => {
        console.error(e.message)
        errors.push(e.message)
      })
      p.on('console', (m) => {
        if (m.type() === 'error') errors.push(m.text().slice(0, 180))
      })
      p.on('request', (req) => {
        const u = new URL(req.url())
        if (
          /^https?:/.test(u.protocol) &&
          (u.origin !== new URL(origin).origin ||
            req.method() !== 'GET' ||
            u.pathname.startsWith('/ask/'))
        )
          errors.push('Unexpected request ' + u.pathname)
      })
      await p.addInitScript(() => {
        let last = 0
        window.longest = 0
        window.stages = []
        const frame = (t) => {
          const stage = document.querySelector('.splash small')?.textContent
          if (stage && window.stages.at(-1)?.name !== stage)
            window.stages.push({ name: stage, at: Math.round(t) })
          if (last) window.longest = Math.max(window.longest, t - last)
          last = t
          requestAnimationFrame(frame)
        }
        requestAnimationFrame(frame)
      })
      await p.goto(new URL('/?layout=mac&fit=1&scene=perfSeed&preview=1', origin).href)
      p.setDefaultTimeout(12000)
      const timed = async () =>
        p.evaluate(async () => {
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
          return Math.round(performance.now())
        })
      const device = p.locator('.device:visible')
      const button = (root, name) => root.getByRole('button', { name, exact: true })
      const nav = device.locator('nav')
      const result = await p.waitForFunction(
        () => {
          const error = document.querySelector('.labError')
          if (error) return 'Failed to prepare household. ' + error.innerText
          const main = document.querySelector('.device')
          if (!main) return false
          if (main.textContent.includes('Couldn’t open this screen')) return main.innerText.slice(0, 360)
          return main.textContent.includes('Dentist') ? 'ok' : false
        },
        undefined,
        { timeout: 180000 },
      )
      assert.equal(await result.jsonValue(), 'ok', errors.join(' '))
      console.log(engine.name(), 'larger household loaded')
      const ready = await timed()
      const seedGap = await p.evaluate(() => {
        const t = window.longest
        window.longest = 0
        return Math.round(t)
      })
      await button(nav, 'Planner').click()
      await device.locator('.timeBlock').first().waitFor()
      const week = await timed()
      const rows = await device.locator('.timeBlock').count()
      assert.ok(rows >= 65, 'Week should include the extra calendars')
      await button(device, 'Month').click()
      await device.locator('.monthGrid').waitFor()
      const month = await timed()
      await button(device, 'Next month').click()
      await device.getByText('January 2027', { exact: true }).waitFor()
      const next = await timed()
      await button(nav, 'Today').click()
      // A full card offers the number of rows beyond its visible limit.
      await device
        .locator('.widget.todos')
        .getByRole('button', { name: /^(All to-dos|[0-9]+ more)$/ })
        .click()
      await device.locator('.todoRow').filter({ hasText: 'Practice to-do 40' }).first().waitFor()
      assert.equal(await device.locator('.todoRow').filter({ hasText: 'Practice to-do' }).count(), 40)
      const todos = await timed()
      await button(nav, 'Household').click()
      await device.getByText('Gran', { exact: true }).first().waitFor()
      await device.getByText('Ada', { exact: true }).first().waitFor()
      const home = await timed()
      const gap = await p.evaluate(() => Math.round(window.longest))
      const stages = await p.evaluate(() => window.stages)
      // A faster first copy still has to contain the whole shared week.
      // Read the data again on Jo and Kitchen, then write in both directions.
      await button(p, 'Preview controls').click()
      const select = p.getByLabel('Device', { exact: true })
      await select.selectOption('1')
      await button(nav, 'Planner').click()
      await device.locator('.timeBlock').first().waitFor()
      assert.equal(await device.locator('.timeBlock').count(), rows, 'Jo sees the same timed events')
      await button(nav, 'Today').click()
      const field = device.getByRole('textbox', { name: 'Add to Groceries' })
      await field.fill('Rye crackers')
      await field.press('Enter')
      await select.selectOption('2')
      await button(nav, 'Week').click()
      await device.locator('.weekEvent').first().waitFor()
      const kitchenEvents = await device.locator('.weekEvent').count()
      assert.ok(kitchenEvents >= rows, 'Kitchen has the timed events and any all-day events')
      await device.locator('.weekTask').filter({ hasText: 'Practice to-do' }).first().waitFor()
      const crackers = device.getByRole('checkbox', { name: 'Rye crackers', exact: true })
      await nav.getByRole('button', { name: /^Lists/ }).click()
      await crackers.click()
      for (const id of ['0', '1']) {
        await select.selectOption(id)
        await button(nav, 'Apps').click()
        await button(device.locator('.appLibrary'), 'Lists').click()
        if (!(await device.locator('.shopping').count()))
          await device
            .locator('.listIndex')
            .getByRole('button', { name: /^Groceries/ })
            .click()
        const checked = device.locator('.checkedRows').getByRole('checkbox', {
          name: 'Rye crackers',
          exact: true,
        })
        await checked.waitFor()
        assert.ok(await checked.isChecked(), 'The checkmark should arrive on both phones')
      }
      assert.deepEqual(errors, [])
      console.log(
        engine.name(),
        JSON.stringify({
          weekEvents: rows,
          kitchenEvents,
          stages,
          ready,
          seedGap,
          week: week - ready,
          month: month - week,
          nextMonth: next - month,
          todos: todos - next,
          home: home - todos,
          interactionGap: gap,
        }),
      )
    } finally {
      await browser.close()
    }
  }
} finally {
  local?.kill()
}
