import tokens from '../../../assets/design/tokens.json' with { type: 'json' }
import { test, expect, start, view } from './helpers'

test('Small Mac initials stay legible in every person colour and both appearances', async ({
  page: p,
}) => {
  await start(p, 'mac')
  for (const colorScheme of ['light', 'dark'] as const) {
    await p.emulateMedia({ colorScheme, reducedMotion: 'reduce' })
    const area = view(p).locator('.viewport.mac')
    await expect(area).toHaveCSS('color-scheme', colorScheme)
    const scores = await area.evaluate((root, people) => {
      const ctx = document.createElement('canvas').getContext('2d')!
      function luminance(color: string) {
        // Resolve both rgb() and color(srgb ...) with the browser's parser.
        ctx.fillStyle = color
        ctx.fillRect(0, 0, 1, 1)
        const [r, g, b] = Array.from(ctx.getImageData(0, 0, 1, 1).data, (byte) => {
          const x = byte / 255
          return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4
        })
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
      }
      const face = document.createElement('span')
      face.className = 'face ownColour'
      face.textContent = 'S'
      face.style.backgroundColor = 'var(--face-wash)'
      root.append(face)
      const ratios = Object.entries(people).map(([name, pair]) => {
        face.style.setProperty('--tint-light', pair.light)
        face.style.setProperty('--tint-dark', pair.dark)
        const style = getComputedStyle(face)
        const fg = luminance(style.color)
        const bg = luminance(style.backgroundColor)
        return { name, ratio: (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05) }
      })
      face.remove()
      return ratios
    }, tokens.person)
    expect(scores.length).toBeGreaterThanOrEqual(10)
    for (const { name, ratio } of scores) {
      expect.soft(ratio, colorScheme + ' ' + name).toBeGreaterThanOrEqual(4.5)
    }
  }
})
