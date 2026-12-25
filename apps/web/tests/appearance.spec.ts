import { test, expect, btn, view, start, dialog, clean } from './helpers'

for (const [layout, heading, tap] of [
  ['phone', 15, 44],
  ['tablet', 15, 44],
  ['mac', 13, 32],
] as const) {
  test(
    layout + ' follows system appearance, keeps personal colors in a sheet and respects reduced motion',
    async ({ page: p }) => {
      await p.emulateMedia({ colorScheme: 'light', reducedMotion: 'reduce' })
      await start(p, layout)
      const v = view(p),
        panel = v.locator('.viewport'),
        home = v.locator('.home')
      await btn(v.locator('nav'), 'Household').click()
      const title = home.locator('h1').first()
      await expect(title).toContainText('Riveras')
      await expect(panel).toHaveCSS('background-color', 'rgb(245, 240, 228)')
      await expect(title).toHaveCSS('color', 'rgb(20, 32, 58)')
      await expect(title).toHaveCSS('font-family', /^Gloock/)
      await p.evaluate(() => document.fonts.ready)
      expect(
        await p.evaluate(() =>
          [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family),
        ),
      ).toEqual(expect.arrayContaining(['Gloock', 'Onest']))
      await p.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' })
      await expect(panel).toHaveCSS('background-color', 'rgb(16, 23, 58)')
      await expect(title).toHaveCSS('color', 'rgb(255, 246, 229)')
      const colours = await panel.evaluate((el) => {
        const s = document.createElement('span')
        el.append(s)
        const values = ['--sub', '--hint', '--row', '--sheet', '--sun', '--danger'].map((token) => {
          s.style.color = 'var(' + token + ')'
          const channels = getComputedStyle(s)
            .color.match(/[\d.]+/g)!
            .map(Number)
          return [...channels.slice(0, 3), Math.round((channels[3] ?? 1) * 255)]
        })
        s.remove()
        return values
      })
      expect(colours).toEqual([
        [255, 246, 229, 173],
        [255, 246, 229, 115],
        [28, 42, 74, 255],
        [20, 32, 58, 255],
        [255, 215, 102, 255],
        [240, 138, 128, 255],
      ])
      const group = home.locator('.sectionTitle').first()
      await expect(group).toHaveCSS('font-family', /^Onest/)
      await expect(group).toHaveCSS('font-size', heading + 'px')
      const add = btn(home.locator('.pageHeader'), 'Add')
      expect(await add.evaluate((el) => (el as HTMLElement).offsetHeight)).toBeGreaterThanOrEqual(tap)
      await add.click()
      const m = dialog(v)
      await expect(btn(m, /^Someone who helps/)).toBeVisible()
      expect(
        await m.evaluate((el) => el.getAnimations({ subtree: true }).map((a) => a.playState)),
      ).not.toContain('running')
      await expect(m).toHaveCSS('color', 'rgb(255, 246, 229)')
      await p.getByLabel('Appearance', { exact: true }).selectOption('light')
      await expect(panel).toHaveCSS('background-color', 'rgb(245, 240, 228)')
      await expect(m).toHaveCSS('color', 'rgb(20, 32, 58)')
      await p.getByLabel('Appearance', { exact: true }).selectOption('system')
      await expect(m).toHaveCSS('color', 'rgb(255, 246, 229)')
      await clean(p)
    },
  )
}
