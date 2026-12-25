import { openScenario, test, expect, view, start, btn, clean, dialog, listsTab } from './helpers'

test('Tablet Apps resumes album order and a list draft. Its expanded sidebar also shows a total', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1252)
  const v = view(p),
    nav = v.locator('nav'),
    apps = btn(nav, 'Apps'),
    library = v.locator('.appLibrary')
  await expect(btn(nav, listsTab)).toHaveCount(0)
  await apps.click()
  await btn(library, 'Photos').click()
  await btn(v, /^Summer at the lake/).click()
  await btn(v, 'Newest').click()
  await btn(nav, 'Household').click()
  await apps.click()
  await expect(apps).toHaveAttribute('aria-current', 'page')
  await expect(v.locator('.photoCollection h1')).toHaveText('Summer at the lake')
  await expect(btn(v, 'Newest')).toHaveAttribute('aria-pressed', 'true')
  await apps.click()
  await btn(library, 'Lists').click()
  await btn(v, /^Packing for the lake/).click()
  const entry = v.getByRole('textbox', { name: 'Add to Packing for the lake' })
  await entry.fill('Two more towels')
  await btn(nav, 'Today').click()
  await apps.click()
  await expect(entry).toHaveValue('Two more towels')
  await btn(p, 'Rotate').click()
  await btn(nav, 'Expand sidebar').click()
  await expect(btn(nav, listsTab)).toHaveAccessibleName(/^Lists \d+ items to get$/)
  await expect(btn(nav, listsTab)).toHaveAttribute('aria-current', 'page')
  await btn(nav, 'Photos').click()
  await expect(btn(v, 'Newest')).toHaveAttribute('aria-pressed', 'true')
  await btn(nav, listsTab).click()
  await expect(entry).toHaveValue('Two more towels')
  await clean(p)
})

test('Apps tracks its anchor through rotation, editing and cancelling a shortcut', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1252)
  const v = view(p),
    nav = v.locator('nav'),
    m = dialog(v),
    apps = btn(nav, 'Apps')
  await apps.click()
  const shortcuts = btn(v, 'Shortcuts')
  await shortcuts.click()
  const before = await m.boundingBox(),
    anchor = await shortcuts.boundingBox()
  expect(before!.y).toBeGreaterThanOrEqual(anchor!.y + anchor!.height)
  await btn(m, 'Edit shortcuts').click()
  await expect(btn(m, 'Lists')).toHaveAccessibleDescription('Shortcut 1')
  await expect(btn(m, 'Chores')).toHaveAccessibleDescription('Shortcut 2')
  await btn(m, 'Photos').click()
  await expect(m).toContainText('Which shortcut should Photos replace?')
  await expect.poll(async () => Math.abs((await m.boundingBox())!.y - before!.y)).toBeLessThan(2)
  await p.keyboard.press('Escape')
  await expect(btn(m, 'Cancel')).toBeVisible()
  await btn(m, 'Cancel').click()
  await btn(p, 'Rotate').click()
  await expect(nav).toHaveClass('rail')
  await expect
    .poll(
      async () =>
        (await m.boundingBox())!.x - (await nav.boundingBox())!.x - (await nav.boundingBox())!.width,
    )
    .toBeGreaterThan(0)
  await btn(m, 'Close').click()
  await expect(btn(nav, 'Photos')).toHaveCount(0)
  await expect(btn(nav, listsTab)).toHaveCount(0)
  await btn(nav, 'Expand sidebar').click()
  await expect(btn(nav, listsTab)).toBeVisible()
  await expect(btn(nav, 'Photos')).toBeVisible()
  await btn(nav, 'Collapse sidebar').click()
  await expect(btn(nav, 'Photos')).toHaveCount(0)
  await clean(p)
})

test('An iPad in a short window can search the library by contact alias or name', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 650, height: 320 })
  await openScenario(p, '/?scene=today&layout=tablet&fit=1')
  const v = view(p),
    nav = v.locator('nav'),
    m = dialog(v)
  await btn(nav, 'Apps').click()
  const library = v.locator('.appLibrary')
  const search = library.getByRole('searchbox', { name: 'Search apps and lists' })
  await search.fill('clothes')
  await expect(library.getByRole('status')).toContainText('No matching apps or lists')
  await search.fill('contacts')
  await expect(btn(library, 'Address book')).toBeVisible()
  await expect(btn(library, 'Chores')).toHaveCount(0)
  await btn(library, 'Shortcuts').click()
  await btn(m, 'Edit shortcuts').click()
  await expect(m.getByRole('searchbox')).toHaveCount(0)
  await btn(m, 'Cancel').click()
  await btn(m, 'Close').click()
  await expect(search).toHaveValue('contacts')
  await btn(nav, 'Apps').click()
  await expect(search).toHaveValue('')
  await search.fill('book')
  await btn(library, 'Address book').click()
  // Once the rail takes its space only one pane fits. Browse the same
  // address list, then return to the original detail without a push.
  const detail = v.locator('.contactPage h1')
  await expect(detail).toHaveText('Aunt Sarah')
  await expect(btn(v, 'Browse Address book')).toBeInViewport()
  await btn(v, 'Browse Address book').click()
  await expect(v.locator('.contactList')).toBeVisible()
  await expect(btn(v.locator('.contactList'), /^Coach Dana/)).toBeVisible()
  await btn(v, 'Show selection').click()
  await expect(detail).toBeVisible()
  await expect(detail).toHaveText('Aunt Sarah')
  await clean(p)
})

test('The iPad Today toolbar searches the whole household, restores results and respects task updates', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1252)
  const v = view(p),
    query = v.getByRole('searchbox', { name: 'Search' }),
    m = dialog(v)
  await btn(v.locator('.peopleFilters'), 'Sam').click()
  await p.keyboard.press('Control+f')
  await expect(query).toBeFocused()
  await query.fill('Biscuit')
  const results = v.locator('.placeResults')
  await expect(btn(results, /^Book Biscuit/)).toBeVisible()
  await btn(results, 'Biscuit Cocker spaniel').click()
  await expect(v.locator('.entityPage h1')).toHaveText('Biscuit')
  await btn(v.locator('.entityBar'), 'Back').click()
  await expect(query).toHaveValue('Biscuit')
  await p.keyboard.press('Meta+f')
  await expect(query).toBeFocused()
  await p.keyboard.insertText('Soccer')
  await expect(query).toHaveValue('Soccer')
  await expect(btn(results, /Soccer/)).toHaveCount(1)
  await btn(results, 'Soccer Today, 5 pm').click()
  await expect(m).toContainText('Every week on Monday')
  await expect(m).toContainText('Monday, December 14, 5 to 6 pm')
  await p.keyboard.press('Escape')
  await query.fill('stamps')
  await btn(results, /^Buy stamps/).click()
  await btn(m, 'Done').click()
  await expect(results).toContainText('Nothing matches “stamps”.')
  await btn(v, 'Clear search').click()
  await expect(query).toBeFocused()
  await expect(btn(v.locator('.peopleFilters'), 'Sam')).toHaveAttribute('aria-pressed', 'true')
  await expect(v.locator('.widget.todos')).not.toContainText('Book Biscuit')
  await clean(p)
})

test('Home and Today keep independent queries across rotation. The vet’s number opens a local example', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1252)
  const v = view(p),
    query = v.getByRole('searchbox', { name: 'Search' }),
    m = dialog(v),
    nav = v.locator('nav')
  await query.fill('Dentist')
  await btn(nav, 'Household').click()
  await expect(query).toHaveValue('')
  await p.keyboard.press('Meta+f')
  await expect(query).toBeFocused()
  await query.fill('the vet')
  await btn(p, 'Rotate').click()
  await expect(query).toHaveValue('the vet')
  await btn(v, 'Call Paws & Claws, (312) 555-0142').click()
  await expect(m).toContainText('No call')
  await expect(m).toContainText('(312) 555-0142')
  await expect(m.getByRole('link', { name: 'Open phone app' })).toHaveAttribute('href', 'tel:3125550142')
  await btn(m, 'Close').click()
  await btn(v, /^Paws & Claws Biscuit/).click()
  await expect(v.locator('.entityPage h1')).toHaveText('Paws & Claws')
  await btn(v.locator('.entityBar'), 'Back').click()
  await expect(query).toHaveValue('the vet')
  await p.keyboard.press('Escape')
  await expect(query).toHaveValue('')
  await expect(v.locator('.cast')).toBeVisible()
  await btn(nav, 'Today').click()
  await expect(query).toHaveValue('Dentist')
  await expect(btn(v, /^Dentist Today/)).toBeVisible()
  await btn(nav, 'Household').click()
  await expect(query).toHaveValue('')
  await clean(p)
})

for (const layout of ['phone', 'tablet'] as const)
  test(
    layout + ' searches from To-dos and Today, and goes back to a separate query in each place',
    async ({ page: p }) => {
      await start(p, layout, 1512, 1252)
      const v = view(p),
        m = dialog(v)
      const find = v.getByRole('searchbox')
      await btn(v, 'All to-dos').click()
      if (layout === 'phone') await btn(v.locator('.taskIndex'), 'Search').click()
      await find.fill('the vet')
      await btn(v, /^Paws & Claws Biscuit/).click()
      await expect(v.locator('.entityPage h1')).toHaveText('Paws & Claws')
      await btn(v.locator('.entityBar'), 'Back').click()
      await expect(find).toHaveValue('the vet')
      await find.fill('Dentist')
      await btn(v, 'Dentist Today, 9 am').click()
      await expect(m).toContainText('Dr. Lee')
      await p.keyboard.press('Escape')
      await p.keyboard.press('Escape')
      await expect(v.locator('.taskSections')).toContainText('Buy stamps')
      await btn(v.locator('.taskIndex .pageHeader'), 'Back').click()
      await expect(v.locator('.calendar')).toBeVisible()
      await btn(v.locator('nav'), 'Today').click()
      if (layout === 'phone') await btn(v.locator('.boardHeader'), 'Search').click()
      await expect(find).toHaveValue('')
      await find.fill('Biscuit')
      await btn(v, 'Biscuit Cocker spaniel').click()
      await btn(v.locator('.entityBar'), 'Back').click()
      await expect(find).toHaveValue('Biscuit')
      await p.keyboard.press('Escape')
      await expect(v.locator('.widget.todos')).toBeVisible()
      await clean(p)
    },
  )

for (const layout of ['phone', 'tablet', 'mac'] as const)
  test(
    layout + ' opens a fresh Today search link without changing the URL to include a query',
    async ({ page: p }) => {
      await p.setViewportSize({
        width: layout === 'phone' ? 375 : layout === 'tablet' ? 834 : 1450,
        height: layout === 'phone' ? 667 : 985,
      })
      await openScenario(p, '/?scene=todaySearch&layout=' + layout + '&fit=1')
      const v = view(p),
        find = v.getByRole('searchbox')
      await expect(find).toHaveValue('Biscuit', { timeout: 15000 })
      await expect(btn(v, 'Biscuit Cocker spaniel')).toBeVisible()
      await find.fill('Family test query')
      await expect(v.locator('.placeResults')).toContainText('Nothing matches')
      expect(decodeURIComponent(p.url())).not.toContain('Family')
      await clean(p)
    },
  )

test('A newly opened wide To-dos list selects once, supports adjacent results and returns through Planner to Today', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1252)
  await btn(p, 'Rotate').click()
  const v = view(p),
    m = dialog(v),
    rows = v.locator('.taskSections button[data-origin]')
  await btn(v, 'All to-dos').click()
  await expect(rows.first()).toHaveAttribute('aria-current', 'true')
  await expect(m.locator('h1')).toHaveText("Renew the Honda's registration")
  await btn(m, 'Close').click()
  await expect(rows.first()).toBeFocused()
  await p.keyboard.press('ArrowDown')
  await expect(rows.nth(1)).toBeFocused()
  await expect(m).toHaveCount(0)
  await p.keyboard.press('Enter')
  await expect(m.locator('h1')).toHaveText('Book Biscuit’s grooming')
  await p.keyboard.press('Control+f')
  const query = v.getByRole('searchbox', { name: 'Search' })
  await expect(query).toBeFocused()
  await query.fill('Biscuit')
  const results = v.locator('.placeResults')
  await btn(results, /^Book Biscuit/).click()
  await p.keyboard.press('ArrowDown')
  await expect(m.locator('h1')).toHaveText('Take Biscuit to the groomer')
  await p.keyboard.press('ArrowDown')
  await expect(m.locator('h1')).toHaveText('Biscuit’s grooming')
  await expect(m).toHaveCount(1)
  await expect(btn(results, /^Biscuit’s grooming/)).toHaveAttribute('aria-current', 'true')
  await btn(v.locator('.taskIndex .pageHeader'), 'Back').click()
  await expect(m).toHaveCount(0)
  await expect(v.locator('.calendar')).toBeVisible()
  await btn(v.locator('nav'), 'Today').click()
  await expect(v.locator('.widget.todos')).toBeVisible()
  await clean(p)
})
