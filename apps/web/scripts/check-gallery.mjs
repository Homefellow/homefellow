// Verify the served gallery, including private preview snapshots. Accept
// galleries without the optional native archive on a clean checkout.
import assert from 'node:assert/strict'
import { mkdirSync } from 'node:fs'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { chromium, webkit } from '@playwright/test'
import { layouts } from '../review/references.mjs'

const local = process.env.PREVIEW
  ? null
  : spawn(process.execPath, ['scripts/serve.mjs'], {
      env: { ...process.env, PORT: '0', HF_ASK_GGUF: '' },
    })
try {
  mkdirSync('.build', { recursive: true })
  local?.stderr.pipe(process.stderr)
  const base = new URL(
    process.env.PREVIEW ||
      'http://127.0.0.1:' + (await once(local.stdout, 'data'))[0].toString().trim().split(' ').pop(),
  ).origin
  const gallery = base + '/gallery/'
  for (const engine of [chromium, webkit]) {
    const browser = await engine.launch()
    try {
      const p = await browser.newPage({
        viewport: { width: 1440, height: 960 },
        locale: 'en-US',
        timezoneId: 'America/Chicago',
      })
      p.setDefaultTimeout(15000)
      const errors = []
      p.on('pageerror', (e) => errors.push(e.message))
      p.on('console', (m) => {
        if (m.type() === 'error') errors.push(m.text().slice(0, 200))
      })
      p.on('request', (r) => {
        const url = new URL(r.url())
        if (/^https?:/.test(url.protocol) && (url.origin !== base || r.method() !== 'GET'))
          errors.push('Unexpected request ' + url.pathname)
      })
      const response = await p.goto(gallery)
      assert.equal(response.status(), 200)
      await p.locator('#right img').waitFor()
      const rows = await p.evaluate(async () => await (await fetch('pairs.json')).json())
      const total = rows.filter((r) => r.reference).length
      const devices = [...new Set(rows.map((r) => r.device))]
      assert.equal(new Set(rows.map((r) => r.id)).size, rows.length)
      assert.deepEqual(devices, Object.keys(layouts))
      for (const row of rows) {
        const [label, width, height, layout] = layouts[row.device]
        assert.deepEqual([row.layout, row.width, row.height], [label, width, height])
        assert.ok(row.title && row.category && row.status && row.notes, row.id)
        assert.equal(row.web, row.id + '.png')
        assert.equal(row.thumbnail, row.id + '-thumb.webp')
        if (row.panel) assert.equal(row.panel, row.id + '-panel.png')
        if (row.reference) {
          assert.ok(row.source && row.nativeSize)
          assert.equal(row.reference, row.id + '-native.png')
          for (const alt of row.alternates || []) {
            assert.ok(alt.source && alt.nativeSize && alt.notes && alt.status)
            assert.equal(alt.label, 'iPad')
            assert.equal(alt.reference, row.id + '-ipad.png')
          }
        } else assert.equal(row.status, 'Missing')
        const url = new URL(row.url, base)
        assert.equal(url.hash, '#' + row.id)
        assert.equal(url.origin, base)
        assert.equal(url.pathname, '/')
        assert.equal(url.searchParams.get('layout'), layout)
        assert.deepEqual(url.searchParams.getAll('preview'), ['1'])
        assert.ok(url.searchParams.has('scene'))
        assert.equal(
          url.searchParams.get('rotate'),
          ['phoneWide', 'wide', 'wall'].includes(row.device) ? '1' : null,
        )
        assert.equal(
          url.searchParams.get('text'),
          ['phoneLarge', 'large'].includes(row.device) ? 'largest' : null,
        )
        for (const k of url.searchParams.keys())
          assert.ok(['scene', 'layout', 'theme', 'rotate', 'size', 'text', 'preview'].includes(k))
      }
      // Decode the complete set once, six pairs at a time. Width checks catch
      // accidental captures of a scaled or cropped viewport.
      if (engine === chromium) {
        await p.evaluate(async (rows) => {
          for (let i = 0; i < rows.length; i += 6)
            await Promise.all(
              rows.slice(i, i + 6).flatMap((r) =>
                [
                  r.reference,
                  r.web,
                  r.thumbnail,
                  r.panel,
                  ...(r.alternates || []).map((a) => a.reference),
                ]
                  .filter(Boolean)
                  .map(async (src) => {
                    const img = new Image()
                    img.src = src
                    await img.decode()
                    if (src === r.thumbnail && (img.naturalWidth > 336 || img.naturalHeight > 220))
                      throw Error('Oversized thumbnail ' + src)
                    if (
                      src === r.web &&
                      (img.naturalWidth !== r.width || img.naturalHeight !== r.height)
                    )
                      throw Error('Wrong size ' + src)
                  }),
              ),
            )
        }, rows)
        console.log(
          rows.length,
          'web captures with thumbnails and',
          total,
          'native pairs plus',
          rows.reduce((n, r) => n + (r.alternates?.length || 0), 0),
          'alternate images decoded',
        )
        for (const device of devices) {
          const group = rows.filter((r) => r.device === device)
          console.log(device, group.length, 'web', group.filter((i) => i.reference).length, 'native')
        }
        for (const path of [
          '/src/lib.rs',
          '/.git/config',
          '/Cargo.toml',
          '/gallery/../package.json',
          '/core.wasm.gz',
          '/.build/ask-2b-v1.gguf',
          '/gallery/reviewed.json',
          '/gallery/../ui/main.tsx',
        ]) {
          assert.equal((await p.request.get(base + path)).status(), 404, path)
        }
        assert.equal((await p.request.post(base + '/')).status(), 405)
      }
      const verify = async (row) => {
        await p.waitForFunction((id) => document.querySelector('#screen').value === id, row.id)
        assert.equal(await p.locator('#try').getAttribute('href'), row.url)
        assert.equal(await p.locator('#right').getAttribute('href'), row.web)
        assert.equal(await p.locator('#left').getAttribute('href'), row.reference ?? null)
        assert.equal(await p.locator('#right').getAttribute('target'), '_blank')
        const thumbnail = p.locator('#grid a[aria-current=page]')
        assert.equal(await thumbnail.getAttribute('href'), '#' + row.id)
        assert.equal(await thumbnail.locator('img').getAttribute('src'), row.thumbnail)
        await p.locator('figure img').evaluateAll((imgs) => Promise.all(imgs.map((img) => img.decode())))
        assert.ok(
          await p.evaluate(() => document.body.scrollWidth <= innerWidth + 1),
          'Gallery overflowed on ' + row.id,
        )
      }
      const inspect = async (row, compact) => {
        const viewer = p.locator('#viewer')
        const panels = viewer.locator('.photo:visible')
        await p.locator('#inspect').click()
        await viewer.waitFor()
        const showPair =
          !!row.reference && (!compact || (row.width > row.height && p.viewportSize().height > 700))
        assert.equal(await panels.count(), showPair ? 2 : 1)
        await panels.evaluateAll((panels) =>
          Promise.all(panels.map((panel) => panel.firstElementChild.decode())),
        )
        assert.equal(
          await viewer.locator('section').last().locator('a').getAttribute('href'),
          gallery + row.web,
        )
        assert.ok(
          await viewer.evaluate(
            (v) => v.scrollWidth <= v.clientWidth + 1 && v.scrollHeight <= v.clientHeight + 1,
          ),
          'Inspector overflowed',
        )
        if (!row.reference) {
          assert.ok(await p.locator('[data-mode=left]').isDisabled())
          assert.ok(await p.locator('[data-mode=pair]').isDisabled())
          assert.ok(await p.locator('[data-mode=slide]').isDisabled())
        } else {
          await p.locator('[data-mode=pair]').click()
          await p.locator('#larger').click()
          await p.locator('#larger').click()
          await p.locator('#larger').click()
          assert.equal(await panels.count(), 2)
          await panels.last().evaluate((div) => div.scrollTo(42, 42))
          await p.waitForFunction(() => {
            const [a, b] = document.querySelectorAll('.photo')
            return (
              (a.scrollLeft > 0 || a.scrollTop > 0) &&
              Math.abs(a.scrollTop - b.scrollTop) < 2 &&
              Math.abs(a.scrollLeft - b.scrollLeft) < 2
            )
          })
          await p.locator('[data-mode=left]').click()
          assert.equal(await panels.count(), 1)
          assert.equal(await panels.locator('img').getAttribute('src'), gallery + row.reference)
          await p.locator('[data-mode=right]').click()
          assert.equal(await panels.count(), 1)
          assert.equal(await panels.locator('img').getAttribute('src'), gallery + row.web)
          await p.locator('#resetZoom').click()
          await p.locator('[data-mode=slide]').click()
          const slide = viewer.locator('#surface')
          await slide
            .locator('img')
            .evaluateAll((images) => Promise.all(images.map((img) => img.decode())))
          const edges = await slide
            .locator('img')
            .evaluateAll((images) =>
              images.map((img) => [
                img.src,
                img.width,
                img.height,
                img.naturalHeight / img.naturalWidth,
              ]),
            )
          assert.equal(edges[0][0], gallery + row.reference)
          assert.equal(edges[1][0], gallery + row.web)
          assert.ok(edges[0][1] > 30 && edges[0][1] === edges[1][1])
          for (const [, width, height, aspect] of edges)
            assert.ok(Math.abs(height - aspect * width) < 2, 'Image was stretched')
          const divider = viewer.getByRole('slider')
          await divider.press('ArrowRight')
          assert.equal(await divider.inputValue(), '51')
          const box = await slide.boundingBox()
          await p.mouse.move(box.x + box.width * 0.51, box.y + box.height / 2)
          await p.mouse.down()
          await p.mouse.move(box.x + box.width * 0.26, box.y + box.height / 2, { steps: 6 })
          await p.mouse.up()
          assert.ok(Math.abs(Number(await divider.inputValue()) - 26) < 2)
          await p.locator('#larger').click()
          await p.locator('#larger').click()
          await p.locator('#pan').evaluate((el) => el.scrollTo(25, 30))
          await p.waitForFunction(() => {
            const pan = document.getElementById('pan'),
              picture = document.getElementById('surface')
            const offset = parseFloat(picture.style.getPropertyValue('--cut'))
            const share = document.getElementById('divider').valueAsNumber / 100
            return (
              Math.abs(
                offset - pan.scrollLeft - share * Math.min(pan.clientWidth, picture.offsetWidth),
              ) < 2
            )
          })
          await p.locator('#resetZoom').click()
          await divider.press('Home')
          assert.equal(await divider.inputValue(), '0')
          await divider.press('End')
          assert.equal(await divider.inputValue(), '100')
          await divider.fill('50')
          const neighbors = rows.filter((other) => other.device === row.device)
          if (neighbors.length > 1) {
            const index = neighbors.findIndex((other) => other.id === row.id)
            const next = neighbors[(index + 1) % neighbors.length]
            await p.locator('#viewerNext').click()
            assert.equal(await p.locator('#screen').inputValue(), next.id)
            assert.ok(await viewer.isVisible())
            assert.equal(
              await viewer.locator('section').last().locator('a').getAttribute('href'),
              gallery + (next.panel || next.web),
            )
            assert.equal(await p.locator('#slide').isVisible(), !!next.reference)
            await p.keyboard.press('ArrowLeft')
            assert.equal(await p.locator('#screen').inputValue(), row.id)
            assert.ok(await p.locator('#slide').isVisible())
            await slide
              .locator('img')
              .evaluateAll((images) => Promise.all(images.map((img) => img.decode())))
            assert.equal(await slide.locator('img').first().getAttribute('src'), gallery + row.reference)
          }
          assert.ok(
            await viewer.evaluate(
              (v) => v.scrollWidth <= v.clientWidth + 1 && v.scrollHeight <= v.clientHeight + 1,
            ),
            'Slide overflowed',
          )
          await p.screenshot({ path: '.build/slide-' + row.id + '-' + engine.name() + '.png' })
          await p.locator('[data-mode=right]').click()
          if (showPair) await p.locator('[data-mode=pair]').click()
        }
        await p.screenshot({
          path: '.build/viewer-' + (compact ? 'mobile-' : '') + engine.name() + '.png',
        })
        await p.keyboard.press('Escape')
        await viewer.waitFor({ state: 'hidden' })
        assert.equal(await p.locator('#screen').inputValue(), row.id)
      }
      await verify(rows[0])
      // Reading the links from a second event listener must never observe
      // the old screen, even before the browser yields for a new frame.
      const switched = await p.evaluate((id) => {
        const screen = document.querySelector('#screen')
        screen.value = id
        screen.dispatchEvent(new Event('change', { bubbles: true }))
        return [
          screen.value,
          document.querySelector('#try').getAttribute('href'),
          document.querySelector('#right').getAttribute('href'),
        ]
      }, rows[1].id)
      assert.deepEqual(switched, [rows[1].id, rows[1].url, rows[1].web])
      await p.goBack()
      await verify(rows[0])
      await p.screenshot({ path: '.build/gallery-' + engine.name() + '.png' })
      await inspect(rows[0], false)
      for (const row of rows.filter((r) => r.panel)) {
        await p.selectOption('#layout', row.device)
        await p.selectOption('#screen', row.id)
        await verify({ ...row, web: row.panel })
        await inspect({ ...row, web: row.panel }, false)
        await p.selectOption('#browserView', 'web')
        await verify(row)
        await p.selectOption('#layout', rows[0].device)
        await p.selectOption('#screen', rows[0].id)
        await verify(rows[0])
      }
      await p.locator('#filterScreens').fill('Groceries')
      const matches = await p.locator('#grid a:visible').count()
      assert.ok(matches > 0 && matches < 12)
      await p.locator('#filterScreens').fill('no matching title')
      await p.locator('#noMatches').waitFor()
      await p.locator('#filterScreens').fill('')
      await p.locator('#filterScreens').blur()
      await p.keyboard.press('ArrowRight')
      await verify(rows[1])
      await p.locator('#prev').click()
      await verify(rows[0])
      // The counter and both sets of arrows refer to the current layout.
      const last = rows.filter((row) => row.device === rows[0].device).at(-1)
      await p.locator('#prev').click()
      await verify(last)
      await p.locator('#next').click()
      await verify(rows[0])
      const welcome = rows.find((r) => r.id === 'phone-welcome')
      const tabletWelcome = rows.find((r) => r.id === 'tablet-welcome')
      if (
        welcome?.reference &&
        tabletWelcome &&
        !tabletWelcome.reference &&
        rows.some((r) => r.device === tabletWelcome.device && r.reference)
      ) {
        await p.selectOption('#screen', welcome.id)
        const label = (device) =>
          p.locator('#layout option[value="' + device + '"]').evaluate((el) => el.parentElement.label)
        assert.equal(await label('phone'), 'Same screen with native')
        assert.equal(await label('tablet'), 'Same screen, web only')
        await p.selectOption('#coverage', 'pairs')
        assert.equal(await label('tablet'), 'Other screens')
        await p.selectOption('#layout', 'tablet')
        await p.locator('#layoutNotice a').click()
        await verify(tabletWelcome)
        assert.equal(await p.locator('#coverage').inputValue(), 'all')
        assert.equal(await p.locator('#layoutNotice').textContent(), '')
        await p.selectOption('#layout', 'phone')
        await verify(welcome)
      }
      for (const [width, height] of [
        [320, 568],
        [390, 844],
      ]) {
        await p.setViewportSize({ width, height })
        for (const device of devices) {
          const row =
            rows.find((r) => r.device === device && r.scene === 'today') ??
            rows.find((r) => r.device === device)
          assert.ok(row, 'No scenes for ' + device)
          await p.selectOption('#layout', device)
          await p.selectOption('#screen', row.id)
          await verify(row)
          if (row.alternates) {
            await p.selectOption('#platform', row.alternates[0].label)
            await verify({ ...row, ...row.alternates[0] })
            assert.equal(await p.locator('#source').textContent(), row.alternates[0].source)
            await p.selectOption('#platform', row.label)
            await verify(row)
          }
        }
      }
      if (total) {
        await p.selectOption('#coverage', 'pairs')
        await p.locator('#left img').waitFor()
      }
      if (total < rows.length) {
        await p.selectOption('#coverage', 'missing')
        await p.getByText('Native reference missing', { exact: true }).waitFor()
        const id = await p.locator('#screen').inputValue()
        await inspect(
          rows.find((r) => r.id === id),
          true,
        )
      }
      await p.selectOption('#coverage', 'all')
      await p.selectOption('#layout', 'phone')
      await p.selectOption('#screen', 'phone-biscuit')
      await p.selectOption('#layout', 'kitchen')
      assert.match(await p.locator('#layoutNotice').textContent(), /no capture/)
      const row = rows.find((r) => r.device === 'kitchen' && r.scene === 'today')
      await p.selectOption('#layout', row.device)
      await p.selectOption('#screen', row.id)
      await verify(row)
      assert.equal(await p.locator('#layoutNotice').textContent(), '')
      await p.screenshot({ path: '.build/gallery-mobile-' + engine.name() + '.png' })
      await inspect(row, true)
      await p.locator('#try').click()
      await p.getByText('Dentist', { exact: true }).first().waitFor()
      assert.equal(await p.locator('.viewport:visible').first().getAttribute('data-layout'), 'frame')
      await p.getByRole('button', { name: 'Preview controls' }).click()
      const link = p.getByRole('link', { name: 'Gallery' })
      assert.equal(await link.getAttribute('href'), '/gallery/#' + row.id)
      const reopened = p.context().waitForEvent('page')
      await link.click()
      const pair = await reopened
      await pair.locator('#right img').waitFor()
      assert.equal(await pair.locator('#screen').inputValue(), row.id)
      await pair.close()
      assert.deepEqual(errors, [])
      console.log(
        engine.name(),
        'search, filters, keyboard, sliding comparison, zoom, synchronized scroll, sizes, image links and scenario navigation passed',
      )
    } finally {
      await browser.close()
    }
  }
} finally {
  local?.kill()
}
