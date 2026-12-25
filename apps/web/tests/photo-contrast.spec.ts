import sharp from 'sharp'
import { test, expect, openScenario, view, clean } from './helpers'

function luminance([r, g, b]: number[]) {
  const linear = (x: number) => (x <= 10.315 ? x / 3294.6 : ((x / 255 + 0.055) / 1.055) ** 2.4)
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

for (const [layout, width, height, extra] of [
  ['phone', 390, 844, ''],
  ['tablet', 834, 1210, ''],
  ['tablet', 1210, 834, '&rotate=1'],
  ['mac', 1520, 920, '&size=mac'],
  ['frame', 1280, 800, ''],
  ['frame', 800, 1280, '&rotate=1'],
] as const)
  test(
    layout + ' at ' + width + ' keeps Today captions legible on a white photo',
    async ({ page: p }) => {
      await p.setViewportSize({ width, height })
      await openScenario(p, '/?scene=today&fit=1&theme=light&layout=' + layout + extra)
      const photo = view(p).locator('button.photoButton')
      await expect(photo).toBeVisible()
      await photo.scrollIntoViewIfNeeded()
      // Keep the actual size, type and shading, but stand in for the
      // brightest possible picture. Sample the ground beneath the glyphs.
      await p.addStyleTag({
        content: `
 .photoButton { background:white!important }
 .photoButton > :not(.shade) { visibility:hidden!important }
 .photoButton .shade * { -webkit-text-fill-color:transparent!important }
 `,
      })
      const labels = photo.locator('.shade strong,.shade small')
      await expect(labels).toHaveCount(layout === 'frame' ? 1 : 2)
      for (const label of await labels.all()) {
        const ink = await label.evaluate((el) => getComputedStyle(el).color.match(/\d+/g)?.map(Number))
        expect(ink).toHaveLength(3)
        await expect(label).toBeInViewport({ ratio: 0.95 })
        const { data, info } = await sharp(await label.screenshot({ animations: 'disabled' }))
          .removeAlpha()
          .raw()
          .toBuffer({ resolveWithObject: true })
        // Require the full central area of every line, skipping
        // fractional edges outside the label box.
        let brightest = 0
        for (let y = 2; y < info.height - 2; y++)
          for (let x = 2; x < info.width - 2; x++) {
            const i = (y * info.width + x) * 3
            brightest = Math.max(brightest, luminance([...data.subarray(i, i + 3)]))
          }
        expect(brightest).toBeGreaterThan(0)
        const ratio = (luminance(ink!) + 0.05) / (brightest + 0.05)
        expect(ratio, await label.innerText()).toBeGreaterThanOrEqual(4.5)
      }
      await clean(p)
    },
  )
