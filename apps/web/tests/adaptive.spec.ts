import { test, expect, btn, view, dialog, clean } from './helpers'
import type { Page } from '@playwright/test'

async function resize(p: Page, width: number, height: number) {
  await p.setViewportSize({ width, height })
  await p.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  )
  await clean(p)
}

test.describe('Touch emulation', () => {
  test.beforeEach(async ({ page: p }) => {
    await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  })
  test.use({ hasTouch: true, isMobile: true, colorScheme: 'dark', reducedMotion: 'reduce' })

  test('A sideways phone opens with both entry paths in reach and keeps the welcome draft', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 844, height: 390 })
    await p.goto('/')
    const v = view(p),
      start = btn(v, 'Start a household'),
      explore = btn(v, 'Explore the Riveras')
    await expect(btn(p, 'Preview controls')).toBeVisible()
    await expect(explore).toBeVisible()
    await p.evaluate(async () => {
      await document.fonts.ready
    })
    for (const [width, height] of [
      [844, 390],
      [932, 430],
      [874, 402],
      [740, 315],
      [667, 375],
      [320, 568],
      [568, 320],
    ]) {
      await resize(p, width, height)
      await expect(start).toBeInViewport({ ratio: 1 })
      await expect(explore).toBeInViewport({ ratio: 1 })
      await expect(v.locator('.viewport')).toHaveAttribute('data-layout', 'phone')
    }
    const name = v.getByLabel('Household name')
    await name.fill('The Riveras')
    await start.tap()
    await expect(v.getByText('Who lives here?')).toBeVisible()
    await btn(v, 'Back').tap()
    await expect(name).toHaveValue('The Riveras')
    await explore.tap()
    await btn(p, 'Skip intro').tap()
    await expect(v.getByText('Dentist').first()).toBeVisible({ timeout: 18000 })
    await clean(p)
  })

  test('Compact phone, long names, empty Today, edit and keyboard with reduced motion', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await p.goto('/')
    const v = view(p),
      m = dialog(v)
    const family = 'The Riveras of Lakeside, Meadowbrook and Little Falls'
    const name = 'SamRiveraWithAnExceptionallyLongName'
    await expect(btn(p, 'Preview controls')).toBeVisible()
    await p.getByLabel('Household name').fill(family)
    await btn(v, 'Start a household').tap()
    await btn(v, 'You').tap()
    await v.getByLabel('Your name').fill(name)
    await btn(v, 'Add').tap()
    await clean(p)
    await btn(v, 'No pets').tap()
    await btn(v, "It's just me").tap()
    await btn(v, 'Not now').tap()
    await btn(v, 'Go to Today').tap()
    await expect(v.getByText('Nothing scheduled today.')).toBeVisible()
    await expect(v.locator('.viewport')).toHaveAttribute('data-layout', 'phone')
    await expect(v.locator('.viewport')).toHaveCSS('background-color', 'rgb(16, 23, 58)')
    await expect(v.locator('.today button').first()).toHaveCSS('transition-duration', '0s')
    await clean(p)
    await btn(v.locator('nav'), 'Household').tap()
    await expect(v.locator('h1').first()).toContainText(family)
    await clean(p)
    await btn(v, name).tap()
    await btn(v.locator('.entityPage'), 'Edit').tap()
    await clean(p)
    await m.getByLabel('Name', { exact: true }).fill('Sam')
    await btn(m, 'Save').tap()
    await expect(v.locator('.entityPage h1')).toContainText('Sam')
    await btn(v.locator('.entityBar'), 'Back').tap()
    await clean(p)
    await btn(v.locator('nav'), 'Today').tap()
    await btn(v, 'Add').tap()
    await btn(m, 'Add an event').tap()
    await m.getByLabel('Title').fill('Lakeside park')
    await resize(p, 568, 320)
    await expect(m.getByLabel('Title')).toHaveValue('Lakeside park')
    await btn(m, 'Add to today').tap()
    await resize(p, 320, 568)
    await expect(v).toContainText('Lakeside park')
    await p.reload()
    await expect(v).toContainText('Lakeside park')
    await expect(v).not.toContainText('Dentist')
    await clean(p)
  })

  test('Tablet portrait to landscape and split width preserve the active editor', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 834, height: 1194 })
    await p.goto('/')
    await btn(p, 'Explore the Riveras').tap()
    await btn(p, 'Skip intro').tap()
    const v = view(p),
      m = dialog(v)
    await expect(v.locator('nav')).toHaveClass('dock', { timeout: 15000 })
    await expect(v.locator('.viewport')).toHaveAttribute('data-layout', 'tablet')
    await btn(v, /Dentist/).tap()
    await expect(v.locator('.inspector')).toContainText('Dr. Lee')
    await resize(p, 1194, 834)
    await expect(v.locator('nav')).toHaveClass('rail')
    await expect(v.locator('.inspector')).toContainText('Dr. Lee')
    await btn(m, 'Close').tap()
    await btn(v, 'Add').tap()
    await btn(m, 'Add a to-do').tap()
    await m.getByLabel('Title').fill('Pack dry clothes')
    await resize(p, 507, 834)
    await expect(v.locator('.viewport')).toHaveAttribute('data-layout', 'phone')
    await expect(m.getByLabel('Title')).toHaveValue('Pack dry clothes')
    await resize(p, 834, 1194)
    await btn(m, 'Add to-do').tap()
    await expect(v.locator('.widget.todos')).toContainText('Pack dry clothes')
    await clean(p)
  })

  test('Kitchen portrait and landscape filters, tap targets, resting and waking', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 1280, height: 860 })
    await p.goto('/')
    await btn(p, 'Explore the Riveras').tap()
    await btn(p, 'Skip intro').tap()
    await p.getByLabel('Device', { exact: true }).selectOption('2')
    const v = view(p),
      nav = v.locator('nav')
    await expect(nav).toHaveClass('rail')
    await btn(v.locator('.filters'), 'Eli').tap()
    await expect(v).toContainText('Dentist')
    await expect(v).not.toContainText('Soccer')
    await resize(p, 800, 1280)
    await expect(nav).toHaveClass('dock')
    await expect(btn(v.locator('.filters'), 'Eli')).toHaveAttribute('aria-pressed', 'true')
    await expect(v).toContainText('Dentist')
    await expect(v).not.toContainText('Soccer')
    const sizes = await nav
      .locator('button')
      .evaluateAll((els) => els.map((b) => Math.min(b.clientHeight, b.clientWidth)))
    expect(Math.min(...sizes)).toBeGreaterThanOrEqual(44)
    await btn(nav, 'Week').tap()
    await expect(btn(v.locator('.screenWeek'), /Soccer/)).toBeVisible()
    await resize(p, 1280, 860)
    await btn(nav, 'Today').tap()
    await expect(btn(v.locator('.filters'), 'All')).toHaveAttribute('aria-pressed', 'true')
    await expect(v.getByText('Soccer')).toBeVisible()
    await btn(v, /^Rest screen/).tap()
    await expect(v.locator('.resting')).toBeVisible()
    await p.touchscreen.tap(610, 240)
    await expect(nav).toBeVisible()
    await clean(p)
  })
})
