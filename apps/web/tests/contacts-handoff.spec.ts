import { test, expect, view, dialog, btn, start, clean, device } from './helpers'
import type { Page, Locator } from '@playwright/test'

// Keep every external action inside the test tab. The harness also rejects
// any request off the local origin.
async function capture(p: Page) {
  await p.addInitScript(() => {
    document.addEventListener(
      'click',
      (e) => {
        const anchor = e.target instanceof Element ? e.target.closest('a[href]') : null
        if (!anchor || !anchor.matches('.appLink')) return
        e.preventDefault()
        sessionStorage.setItem('chosenLink', anchor.getAttribute('href')!)
      },
      true,
    )
    Object.defineProperties(navigator, {
      canShare: {
        value: (data: ShareData) =>
          !!data.text || (!!data.files?.length && !sessionStorage.getItem('noFiles')),
      },
      share: {
        value: async (data: ShareData) => {
          const failure = sessionStorage.getItem('deny')
          if (failure) throw new DOMException('Test refusal', failure)
          const files = await Promise.all(
            (data.files || []).map(async (file) => ({ name: file.name, body: await file.text() })),
          )
          sessionStorage.setItem(
            'chosenShare',
            JSON.stringify({ keys: Object.keys(data), files, text: data.text }),
          )
        },
      },
    })
  })
}
const shared = (p: Page) => p.evaluate(() => JSON.parse(sessionStorage.getItem('chosenShare') || 'null'))
async function millers(v: Locator) {
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v.locator('.appLibrary'), 'Address book').click()
  await btn(v.locator('.contactList'), /^The Miller Family/).click()
}
test('A phone opens only the reviewed phone or email and only shares the visible envelope message', async ({
  page: p,
}) => {
  await capture(p)
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await millers(v)
  for (const [value, name, href] of [
    ['(555) 010-2231', 'Open phone app', 'tel:5550102231'],
    ['alex.miller@example.com', 'Open mail app', 'mailto:alex.miller@example.com'],
  ]) {
    await btn(v, value).click()
    const link = m.getByRole('link', { name })
    await expect(link).toHaveAttribute('href', href)
    await expect(m.getByRole('textbox')).toHaveValue(value)
    expect(await p.evaluate(() => sessionStorage.getItem('chosenLink'))).toBeNull()
    await link.click()
    expect(await p.evaluate(() => sessionStorage.getItem('chosenLink'))).toBe(href)
    await p.evaluate(() => sessionStorage.removeItem('chosenLink'))
    await btn(m, 'Close').click()
  }
  await btn(v, 'Send address check').click()
  await expect(m.getByRole('textbox')).toHaveValue(/Hi Alex & Priya,.*12 Oak St, Springfield, IL 62704$/)
  expect(await shared(p)).toBeNull()
  const text = await m.getByRole('textbox').inputValue()
  await btn(m, 'Share address check').click()
  await expect.poll(() => shared(p)).toEqual({ keys: ['text'], files: [], text })
  expect(text).not.toMatch(/555|example\.com|Leo|Maya|Family|2025/)
  await clean(p)
})
test('Cancelled or denied sharing leaves an address check available to copy', async ({ page: p }) => {
  await capture(p)
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v)
  await millers(v)
  await btn(v, 'Send address check').click()
  const send = btn(m, 'Share address check')
  await p.evaluate(() => sessionStorage.setItem('deny', 'AbortError'))
  await send.click()
  await expect(send).toBeEnabled()
  await expect(m).not.toContainText('Couldn’t open sharing')
  await p.evaluate(() => sessionStorage.setItem('deny', 'NotAllowedError'))
  await send.click()
  await expect(m).toContainText('Copy the text instead')
  await expect(btn(m, 'Copy')).toBeEnabled()
  await expect(m.getByRole('textbox')).toHaveValue(/12 Oak St/)
  expect(await shared(p)).toBeNull()
  await btn(m, 'Close').click()
  await clean(p)
})
test('Child export shares only the filtered CSV, keeps Download without file sharing and stays off Kitchen', async ({
  page: p,
}) => {
  await capture(p)
  await start(p, 'phone')
  await device(p, 3)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v.locator('.appLibrary'), 'Address book').click()
  const open = async () => {
    await btn(v, 'Address book options').click()
    await btn(m, 'Export CSV').click()
  }
  await open()
  await m.getByLabel('Tag').selectOption('family')
  await m.getByLabel('Addresses for').selectOption('minted')
  await m.getByLabel('Card list').selectOption('2026')
  expect(await shared(p)).toBeNull()
  await btn(m, 'Share CSV').click()
  await expect.poll(() => shared(p)).not.toBeNull()
  const payload = await shared(p)
  expect(payload.keys).toEqual(['files'])
  expect(payload.files).toHaveLength(1)
  expect(payload.files[0].name).toBe('address-book-minted.csv')
  expect(payload.files[0].body).toContain('12 Oak St')
  expect(payload.files[0].body).not.toMatch(/Coach Dana|Prefers a call|The Patels/)
  await btn(m, 'Close').click()
  await p.evaluate(() => sessionStorage.setItem('noFiles', '1'))
  await open()
  await expect(btn(m, 'Download CSV')).toBeEnabled()
  await expect(btn(m, 'Share CSV')).toHaveCount(0)
  await device(p, 2)
  await expect(btn(v, 'Address book')).toHaveCount(0)
  await expect(btn(v, 'Share CSV')).toHaveCount(0)
  await expect(v.locator('.appLink')).toHaveCount(0)
  await clean(p)
})
test('A new address invalidates the open handoff, and imported mail headers stay plain text', async ({
  page: p,
}) => {
  await capture(p)
  await start(p, 'phone', 1500, 960)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  for (const v of [sam, jo]) await millers(v)
  await btn(sam, 'Send address check').click()
  await expect(btn(dialog(sam), 'Share address check')).toBeVisible()
  await btn(jo, 'Edit household').click()
  await dialog(jo).getByLabel('Street', { exact: true }).fill('7 Pine Lane')
  const mailbox = 'sample@example.com?cc=else@example.com'
  await dialog(jo).getByLabel('Email', { exact: true }).fill(mailbox)
  await btn(dialog(jo), 'Save').click()
  await expect(dialog(sam)).toContainText('household changed')
  await expect(btn(dialog(sam), 'Share address check')).toHaveCount(0)
  await btn(dialog(sam), 'Close').click()
  await btn(sam, mailbox).click()
  await expect(dialog(sam).getByRole('link')).toHaveCount(0)
  await expect(dialog(sam).getByRole('textbox')).toHaveValue(mailbox)
  expect(await shared(p)).toBeNull()
  await clean(p)
})
