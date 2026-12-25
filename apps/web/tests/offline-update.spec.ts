import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { cp, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { opfsTest, expect, btn, openDemo, view, clean } from './helpers'

// A private server for this one profile. Generate the next version using
// the same offline manifest and worker as a real build, without replacing
// any files in the running preview or touching the gallery.
opfsTest(
  'On Mac an explicit update check preserves the running offline app and waits for its last tab',
  async ({ page: p, request }, info) => {
    opfsTest.setTimeout(150000)
    const source = process.env.BUILD_DIR || 'dist'
    const worker = await request.get('/offline.js')
    expect(worker.ok()).toBe(true)
    expect(await readFile(join(source, 'offline.js'), 'utf8')).toBe(await worker.text())
    const folder = await mkdtemp('.build/test-update-')
    const app = join(folder, 'app')
    try {
      await cp(source, app, { recursive: true })
      const env = {
        ...process.env,
        BUILD_DIR: app,
        GALLERY_DIR: join(folder, 'unused'),
        PORT: '0',
        FORCE_COLOR: '0',
        HF_ASK_GGUF: '',
        HF_ASK_COMPACT: '',
      }
      const server = spawn(process.execPath, ['scripts/serve.mjs'], { env })
      try {
        const port = Number((await once(server.stdout, 'data'))[0].toString().trim().split(' ').pop())
        expect(port).toBeGreaterThan(0)
        const origin = 'http://127.0.0.1:' + port
        const v = view(p),
          grocery = v.getByPlaceholder('Add to Groceries')
        await p.setViewportSize({ width: 1440, height: 960 })
        await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
        await openDemo(p, origin + '/?scene=tryAsk&example=trip&inspect=1')
        await btn(v.locator('nav'), 'Today').click()
        await grocery.fill('Keep these pears')
        await grocery.press('Enter')
        await expect(v.getByRole('checkbox', { name: 'Keep these pears' })).toBeVisible()
        await grocery.fill('Unsaved jam')
        await p.keyboard.press('Meta+,')
        await btn(v.locator('.settingsMenu'), 'About').click()
        const section = v.getByRole('region', { name: 'Offline app' })
        const check = btn(section, 'Check for Updates…')
        const save = btn(section, 'Save app for offline use')
        await expect(save).toBeEnabled()
        await expect(check).toHaveCount(0)
        await save.click()
        await expect(section).toContainText('Ready to open offline', { timeout: 40000 })
        await expect(check).toBeEnabled()
        await p.context().setOffline(true)
        try {
          await check.click()
          await expect(section.getByRole('alert')).toContainText('Connect')
          await expect(check).toBeEnabled()
          await expect(section).toContainText('Ready to open offline')
        } finally {
          await p.context().setOffline(false)
        }
        await check.click()
        await expect(section).toContainText('This offline app is up to date')
        await expect(section.getByRole('alert')).toHaveCount(0)
        const other = await p.context().newPage()
        await other.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
        await openDemo(other, origin + '/')
        await expect(view(other).getByRole('checkbox', { name: 'Keep these pears' })).toBeVisible()
        const html = join(app, 'index.html')
        const body = await readFile(html, 'utf8')
        const next = body.replace('<html ', '<html data-updated="yes" ')
        // Opening another tab can trigger a background worker update. Prepare
        // the new version out of reach of the running server so it can never
        // install the complete update before we exercise the broken one.
        const staged = join(folder, 'staged')
        await cp(source, staged, { recursive: true })
        await writeFile(join(staged, 'index.html'), next)
        execFileSync(
          process.execPath,
          [
            '--input-type=module',
            '-e',
            "import {offline} from './scripts/offline.mjs'; await offline(process.env.BUILD_DIR)",
          ],
          { env: { ...env, BUILD_DIR: staged } },
        )
        const copies = () =>
          p.evaluate(async () =>
            (await caches.keys()).filter((k) => k.startsWith('homefellow-preview-static-v1-')),
          )
        const previous = await copies()
        expect(previous).toHaveLength(1)
        // A deployment in progress can serve a manifest and an older HTML
        // file together. The active copy must survive that failed install.
        await rename(join(staged, 'offline.js'), join(app, 'offline.js'))
        await check.click()
        await expect(section.getByRole('alert')).toContainText('Couldn’t check for updates', {
          timeout: 40000,
        })
        await expect(check).toBeEnabled()
        expect(await copies()).toEqual(previous)
        await expect(section).toContainText('Ready to open offline')
        await writeFile(html, next)
        await check.click()
        await expect(section).toContainText('An update is saved', { timeout: 40000 })
        await expect(section.getByRole('alert')).toHaveCount(0)
        await expect(section).toContainText('Close all Homefellow tabs')
        await expect(p.locator('html')).not.toHaveAttribute('data-updated', 'yes')
        await section.screenshot({ path: info.outputPath('waiting.png') })
        expect(await copies()).toHaveLength(2)
        const paths = await p.evaluate(async () =>
          (
            await Promise.all(
              (await caches.keys()).map(async (key) =>
                (await (await caches.open(key)).keys()).map((r) => r.url),
              ),
            )
          ).flat(),
        )
        expect(paths.some((url) => /\?|\.bin|\.gguf|device-|\.sqlite|\.hfbackup/.test(url))).toBe(false)
        await btn(v, 'Done').click()
        await expect(grocery).toHaveValue('Unsaved jam')
        await expect(v.getByRole('checkbox', { name: 'Keep these pears' })).toBeVisible()
        await p.goto('about:blank')
        await expect(other.locator('html')).not.toHaveAttribute('data-updated', 'yes')
        await other.keyboard.press('Meta+,')
        await btn(view(other).locator('.settingsMenu'), 'About').click()
        await expect(view(other).getByRole('region', { name: 'Offline app' })).toContainText(
          'An update is saved',
        )
        await clean(other)
        await other.close()
        await p.context().setOffline(true)
        try {
          await openDemo(p, origin + '/')
          await expect(p.locator('html')).toHaveAttribute('data-updated', 'yes')
          await expect(v.getByRole('checkbox', { name: 'Keep these pears' })).toBeVisible()
          expect(await copies()).toHaveLength(1)
        } finally {
          await p.context().setOffline(false)
        }
        await clean(p)
      } finally {
        server.kill()
      }
    } finally {
      await rm(folder, { recursive: true, force: true })
    }
  },
)
