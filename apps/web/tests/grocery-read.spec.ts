import { test, expect, view, btn, clean, start, device } from './helpers'

for (const layout of ['phone', 'tablet', 'mac', 'frame']) {
  test(
    layout +
      ' can still open Lists after Today fails to read Groceries, with the original items and access',
    async ({ page: p }, info) => {
      // Ask the real core for a missing list on the single, unnamed read used by
      // the card. Discovery and opening the selected list by id run unchanged.
      await p.addInitScript(() => {
        const encode = TextEncoder.prototype.encode
        TextEncoder.prototype.encode = function (input) {
          if (input?.startsWith('{"op":"list",')) {
            const request = JSON.parse(input)
            if (!request.args.list) {
              request.args.list = '0'.repeat(32)
              input = JSON.stringify(request)
            }
          }
          return encode.call(this, input)
        }
      })
      await start(p, layout, 1450, 1200, true)
      await btn(p, 'Explore the Riveras').click()
      await btn(p, 'Skip intro').click()
      const v = view(p),
        card = v.locator('.widget.groceries'),
        retry = btn(card, 'Open Groceries')
      await expect(retry).toBeVisible({ timeout: 12000 })
      await expect(card.getByRole('checkbox')).toHaveCount(0)
      await expect(v.getByText('Dentist').first()).toBeVisible()
      await retry.scrollIntoViewIfNeeded()
      await expect(retry).toBeInViewport()
      await v.screenshot({ path: info.outputPath('fallback.png') })
      await retry.click()
      if (layout === 'phone') await btn(v, /^Groceries/).click()
      const apples = v.getByRole('checkbox', { name: 'Apples', exact: true })
      await expect(apples).toBeVisible()
      await expect(apples).not.toBeChecked()
      if (layout === 'frame') {
        await expect(v.locator('.frameLists')).toBeVisible()
        await expect(v).not.toContainText('Birthday gifts')
        await expect(btn(v, 'New list')).toHaveCount(0)
      }
      const drawer = v.getByRole('button', { name: /^\d+ ticked off$/, expanded: false })
      await apples.click()
      if (await drawer.isVisible()) await drawer.click()
      await expect(apples).toBeChecked()
      await device(p, 1)
      if (layout === 'frame') await p.getByLabel('Layout', { exact: true }).selectOption('mac')
      await btn(v, 'Open Groceries').click()
      if (layout === 'phone') await btn(v, /^Groceries/).click()
      if (await drawer.isVisible()) await drawer.click()
      await expect(apples).toBeChecked()
      await clean(p)
    },
  )
}
