import { test, expect, start, btn, view, clean, device, dialog } from './helpers'

test('Full screen keeps only Kitchen on view through rotation and rest, then restores the phone', async ({
  page: p,
  browserName,
}, info) => {
  await start(p, 'phone', 1512, 982)
  await btn(p, 'Side by side').click()
  const kitchen = p.locator('[data-device="2"]'),
    sam = p.locator('[data-device="0"]'),
    m = dialog(kitchen)
  await btn(kitchen.locator('nav'), 'Apps').click()
  await btn(m, 'Family Screen help').click()
  const supported = await p.evaluate(
    () => !!document.fullscreenEnabled && typeof HTMLElement.prototype.requestFullscreen === 'function',
  )
  await p.screenshot({ path: info.outputPath('before.png') })
  if (!supported) {
    expect(browserName).toBe('webkit')
    await expect(m).toContainText('browser’s full screen controls')
    await expect(btn(m, 'Full screen')).toHaveCount(0)
    await btn(m, 'Rest now').click()
    await expect(btn(kitchen, /^Wake/)).toBeVisible()
    await clean(p)
    return
  }
  const active = () => p.evaluate(() => document.fullscreenElement?.getAttribute('data-device') ?? 'off')
  const covers = async () => {
    await expect
      .poll(async () =>
        kitchen.locator('.viewport').evaluate((node) => {
          const rect = node.getBoundingClientRect()
          return Math.max(
            Math.abs(rect.left),
            Math.abs(rect.top),
            Math.abs(rect.width - innerWidth),
            Math.abs(rect.height - innerHeight),
          )
        }),
      )
      .toBeLessThan(2)
  }
  await btn(m, 'Full screen').click()
  await expect.poll(active).toBe('2')
  await expect(sam).toBeHidden()
  await expect(btn(m, 'Exit full screen')).toBeVisible()
  await covers()
  await p.screenshot({ path: info.outputPath('wide.png') })
  // Chromium won't resize a desktop window in full screen. Rotate its
  // emulated display without leaving the native Fullscreen API session.
  if (browserName === 'chromium') {
    const session = await p.context().newCDPSession(p)
    await session.send('Emulation.setDeviceMetricsOverride', {
      width: 834,
      height: 1194,
      screenWidth: 834,
      screenHeight: 1194,
      mobile: false,
      deviceScaleFactor: 1,
      screenOrientation: { type: 'portraitPrimary', angle: 0 },
    })
  } else await p.setViewportSize({ width: 834, height: 1194 })
  await expect.poll(() => p.evaluate(() => innerHeight > innerWidth)).toBe(true)
  await covers()
  await btn(m, 'Rest now').click()
  await expect(btn(kitchen, /^Wake/)).toBeVisible()
  await p.screenshot({ path: info.outputPath('tall.png') })
  await btn(kitchen, /^Wake/).click()
  await btn(kitchen, /^Rest screen/).click({ delay: 720 })
  await expect(m).toHaveAccessibleName('Keep it on this screen')
  await btn(m, 'Exit full screen').click()
  await expect.poll(active).toBe('off')
  await expect(sam).toBeVisible()
  await btn(m, 'Done').click()
  await clean(p)
})

test('Declined full screen leaves the current view intact and gives separate tablet pinning instructions', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperty(document, 'fullscreenEnabled', { value: true })
    HTMLElement.prototype.requestFullscreen = async () => {
      throw new DOMException('Blocked', 'NotAllowedError')
    }
  })
  await start(p, 'frame', 1194, 834)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Apps').click()
  await btn(m, 'Family Screen help').click()
  await btn(m, 'Full screen').click()
  await expect(m).toContainText('browser declined')
  await expect(btn(m, 'Exit full screen')).toHaveCount(0)
  await m.getByText('Keep the tablet in one app').click()
  await expect(m.getByText(/turn on App pinning/)).toBeVisible()
  await expect(m.getByText(/Display Auto-Lock to Never/)).toBeVisible()
  await expect(m).toContainText('Other tabs and websites may still be available')
  await btn(m, 'Done').click()
  await expect(btn(v, /^Rest screen/)).toBeVisible()
  await clean(p)
})

test('Keeping the screen awake is optional, handles a denied or released lock, and ends on a device change', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    let n = 0
    const requested = async (type: string) => {
      if (type !== 'screen') throw Error('wrong request')
      n++
      document.documentElement.dataset.requests = String(n)
      if (n === 1) throw new DOMException('Battery saver', 'NotAllowedError')
      const entry = Object.assign(new EventTarget(), {
        released: false,
        async release() {
          this.released = true
          document.documentElement.dataset.released = String(n)
          entry.dispatchEvent(new Event('release'))
        },
      })
      if (n === 2) window.addEventListener('powerSave', () => void entry.release(), { once: true })
      if (n === 4) await new Promise((r) => window.addEventListener('allow', r, { once: true }))
      return entry
    }
    Object.defineProperty(navigator, 'wakeLock', { value: { request: requested } })
  })
  await start(p, 'frame', 1280, 870)
  const v = view(p),
    m = dialog(v),
    flag = m.getByRole('switch', { name: 'Keep the display awake' }),
    root = p.locator('html')
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v, 'Family Screen help').click()
  await expect(root).not.toHaveAttribute('data-requests', /.*/)
  await flag.click()
  await expect(m).toContainText('declined')
  await expect(flag).not.toBeChecked()
  await flag.click()
  await expect(m).toContainText('Keeping this display awake')
  await p.evaluate(() => window.dispatchEvent(new Event('powerSave')))
  await expect(m).toContainText('released')
  await expect(flag).not.toBeChecked()
  await flag.click()
  await btn(m, 'Rest now').click()
  await expect(btn(v, /^Wake the Family Screen/)).toBeVisible()
  await expect(root).toHaveAttribute('data-requests', '3')
  await expect(root).toHaveAttribute('data-released', '2')
  await device(p, 0)
  await expect(root).toHaveAttribute('data-released', '3')
  await device(p, 2)
  await btn(v, /^Wake the Family Screen/).click()
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v, 'Family Screen help').click()
  await expect(flag).not.toBeChecked()
  await flag.click()
  await expect(m).toContainText('Asking the browser')
  await device(p, 0)
  await p.evaluate(() => window.dispatchEvent(new Event('allow')))
  await expect(root).toHaveAttribute('data-released', '4')
  await clean(p)
})

test('The guide on a browser without a wake lock still opens photos and puts the screen to rest', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'wakeLock', { value: undefined })
    Object.defineProperty(document, 'fullscreenEnabled', { value: false })
  })
  await start(p, 'frame', 820, 1180)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v, 'Family Screen help').click()
  await expect(m.getByRole('switch')).toBeDisabled()
  await expect(btn(m, 'Full screen')).toHaveCount(0)
  await expect(m).toContainText('browser’s full screen controls')
  await expect(m).toContainText('display settings')
  await btn(m, 'Photo frame').click()
  await expect(m.getByLabel('Grown-up code')).toBeVisible()
  await btn(m, 'Cancel').click()
  await btn(m, 'Rest now').click()
  await expect(btn(v, /^Wake the Family Screen/)).toBeVisible()
  await clean(p)
})
