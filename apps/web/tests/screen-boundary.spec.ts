import { test, expect, btn, dialog, view, start, clean, device, explore, listsTab } from './helpers'

test('A personal tablet recalled to Family Screen loses private content and shortcuts until it returns to personal use', async ({
  page: p,
}) => {
  test.setTimeout(75000)
  await start(p, 'mac', 1410, 920)
  const v = view(p),
    nav = v.locator('nav'),
    m = dialog(v),
    detail = v.locator('.settingsDetail')
  await btn(nav, 'Settings').click()
  await btn(v, 'Invite someone').click()
  await btn(detail, 'Jo').click()
  await detail.getByLabel('Device type').selectOption('tablet')
  await detail.getByLabel('Device name').fill('Travel tablet')
  await btn(detail, 'Join local device').click()
  await btn(detail, 'Open this device').click()
  const travelTablet = 4
  const checkTablet = async (layout: 'mac' | 'frame') => {
    await expect(p.getByLabel('Device', { exact: true })).toHaveValue(String(travelTablet))
    await expect(p.locator('.pane:visible')).toHaveCount(1)
    await expect(v).toHaveAttribute('data-device', String(travelTablet))
    await expect(v.locator('.viewport')).toHaveAttribute('data-layout', layout)
  }
  await checkTablet('mac')
  await btn(nav, 'Edit shortcuts').click()
  await btn(m, 'Photos').click()
  await btn(m, 'Lists').click()
  await btn(m, 'Close').click()
  await btn(nav, 'Apps').click()
  const order = v.locator('.appTiles strong')
  await expect(order.first()).toHaveText('Photos')
  await btn(v.locator('.appLinks'), 'Birthday gifts').click()
  const gift = v.getByLabel('Add to Birthday gifts', { exact: true })
  const question = v.getByLabel('Question', { exact: true })
  const giftDraft = 'Surprise picnic'
  const askDraft = 'Which day is the surprise?'
  await gift.fill(giftDraft)
  await btn(nav, 'Ask').click()
  await question.fill(askDraft)
  await expect(question).toHaveValue(askDraft)
  await btn(nav, 'Apps').click()
  await expect(gift).toHaveValue(giftDraft)
  await device(p, 0)
  await btn(v, 'Devices').click()
  await btn(v, /^Travel tablet/).click()
  await m.getByRole('switch', { name: 'Family Screen' }).check()

  const checkSharedPane = async () => {
    await checkTablet('frame')
    await expect(nav).not.toContainText(/Ask|Household|Photos|Address book|Planner|Settings/)
    await expect(gift.or(question), 'private editor on Family Screen').toHaveCount(0)
    // A live edit can differ from the HTML default. Shared events may use the same words.
    const exposed = await v.evaluate(
      (pane, drafts) => {
        const values = [pane.textContent ?? '']
        const fields = pane.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('input, textarea')
        for (const field of fields) values.push(field.value, field.defaultValue)
        return drafts.filter((draft) =>
          values.some((value) => value.toLowerCase().includes(draft.toLowerCase())),
        )
      },
      [giftDraft, askDraft],
    )
    expect(exposed, 'personal draft on Family Screen').toEqual([])
  }
  await device(p, travelTablet)
  await expect(btn(nav, 'Back to the app')).toBeVisible()
  await expect(v.locator('.appLibrary,.shopping,.ask,.contactList')).toHaveCount(0)
  await checkSharedPane()
  for (const key of ['Meta+k', 'Control+,', 'Control+9', 'Meta+4']) {
    await p.keyboard.press(key)
    await expect(v.locator('.appLibrary,.settingsPage,.home,.collectionList,.thread')).toHaveCount(0)
    await checkSharedPane()
  }
  await btn(nav, 'Apps').click()
  const personalApps = /Photos|Address book|Shortcuts|Ask|Edit shortcuts/
  await expect(m).not.toContainText(personalApps)
  await expect(btn(m, 'Lists')).toBeVisible()
  await checkSharedPane()
  await btn(m, 'Close').click()
  await expect(m).toHaveCount(0)
  await checkSharedPane()
  await btn(nav, listsTab).click()
  await expect(v.locator('.frameLists')).toContainText('Groceries')
  await expect(v).not.toContainText('Birthday gifts')
  await checkSharedPane()
  await btn(v, 'Type it').click()
  const entry = m.getByRole('textbox', { name: 'Add to groceries', exact: true })
  await expect(entry).toBeVisible()
  expect(await entry.inputValue(), 'shared list entry opened with a draft').toBe('')
  await checkSharedPane()
  await entry.fill('Orange juice')
  await expect(entry).toHaveValue('Orange juice')
  await checkSharedPane()

  await device(p, 0)
  await m.getByRole('switch', { name: 'Show Lists' }).uncheck()
  const checkWithoutLists = async () => {
    await expect(v.getByLabel('Add to groceries', { exact: true })).toHaveCount(0)
    await expect(btn(nav, listsTab)).toHaveCount(0)
    await expect(v.locator('.widget.groceries')).toHaveCount(0)
    await checkSharedPane()
  }
  await device(p, travelTablet)
  await expect(m).toHaveCount(0)
  await expect(btn(nav, 'Today')).toHaveAttribute('aria-current', 'page')
  await checkWithoutLists()
  await btn(nav, 'Apps').click()
  await expect(m).toBeVisible()
  await expect(btn(m, 'Lists')).toHaveCount(0)
  await expect(m).not.toContainText(personalApps)
  await checkWithoutLists()
  await btn(m, 'Close').click()
  await expect(m).toHaveCount(0)
  await checkWithoutLists()

  await btn(nav, 'Back to the app').click()
  await checkTablet('mac')
  await expect(btn(nav, 'Back to the app')).toHaveCount(0)
  await btn(nav, 'Apps').click()
  await expect(order.first()).toHaveText('Photos')
  await expect(btn(v.locator('.appLinks'), 'Birthday gifts')).toBeVisible()
  await btn(v.locator('.appLinks'), 'Birthday gifts').click()
  await expect(gift).toHaveValue(giftDraft)
  await btn(nav, 'Ask').click()
  await expect(question).toHaveValue(askDraft)
  await clean(p)
})

test('The screen code countdown accounts for background time and survives a reload without exposing the album', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1360, height: 900 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await p.getByLabel('Layout', { exact: true }).selectOption('frame')
  await explore(p)
  const v = view(p),
    m = dialog(v)
  const open = async () => {
    await btn(v.locator('nav'), 'Apps').click()
    await btn(m, 'Family Screen help').click()
    await btn(m, 'Photo frame').click()
    await expect(m).not.toContainText('Kitchen frame')
  }
  const code = m.getByLabel('Grown-up code')
  const enter = async (pin: string) => {
    await code.fill(pin)
    await btn(m, 'Open photo frame').click()
  }
  await open()
  for (let n = 0; n < 4; n++) {
    await enter('1111')
    await expect(m).toContainText('That’s not it')
    await expect(code).toHaveValue('')
  }
  await enter('1111')
  await expect(code).toBeDisabled()
  await expect(m).toContainText(/Try again in (60|59) seconds/)
  await p.clock.fastForward('00:32')
  await expect(m).toContainText(/Try again in 2[0-9] seconds/)
  await expect(m).not.toContainText('Kitchen frame')
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  await p.reload()
  await device(p, 2)
  await open()
  await enter('2468')
  await expect(code).toBeDisabled()
  await expect(m).not.toContainText('Kitchen frame')
  await p.clock.fastForward('00:31')
  await expect(code).toBeEnabled()
  await enter('2468')
  await expect(btn(m, 'Kitchen frame')).toBeVisible()
  await clean(p)
})
