const catalog = await (await fetch('pairs.json')).json()
const el = (id) => document.getElementById(id)
const option = (label, value) => new Option(label, value)
const list = el('layout'),
  screen = el('screen')
const coverage = el('coverage')
const viewer = el('viewer')
const search = el('filterScreens')
function filterScreens() {
  const query = search.value.toLocaleLowerCase().trim()
  let matches = 0
  for (const link of el('grid').children) {
    link.hidden = !link.dataset.search.includes(query)
    if (!link.hidden) matches++
  }
  el('noMatches').hidden = matches > 0
}
search.oninput = filterScreens
let items = catalog
let groupKey
let group = []
const notice = el('layoutNotice')
const totalPairs = catalog.filter((i) => i.reference).length
coverage.options[1].disabled = !totalPairs
coverage.options[2].disabled = totalPairs === catalog.length
function filter() {
  items = catalog.filter(
    (i) => coverage.value === 'all' || !!i.reference === (coverage.value === 'pairs'),
  )
}
// Make it clear which layouts keep the same screen before switching.
function layoutOptions(scene) {
  const choices = new Map(items.map((r) => [r.device, r.layout]))
  const same = new Map(items.filter((r) => r.scene === scene).map((r) => [r.device, r]))
  const categories = ['Same screen with native', 'Same screen, web only', 'Other screens'].map(
    (label) => {
      const section = document.createElement('optgroup')
      section.label = label
      return section
    },
  )
  for (const [key, label] of choices) {
    const row = same.get(key)
    categories[!row ? 2 : row.reference ? 0 : 1].append(option(label, key))
  }
  list.replaceChildren(...categories.filter((section) => section.childElementCount))
}
filter()
let current,
  preferred = 'Android'
function draw(keepViewer = false) {
  const anchor = location.hash.slice(1)
  if (catalog.some((i) => i.id === anchor) && !items.some((i) => i.id === anchor)) {
    coverage.value = 'all'
    filter()
  }
  const i = items.find((i) => i.id === location.hash.slice(1)) || items[0]
  if (viewer.open && keepViewer !== true) viewer.close()
  if (i.device !== current?.device) search.value = ''
  notice.replaceChildren()
  const key = coverage.value + '/' + i.device
  const rebuild = groupKey !== key
  if (rebuild || current?.scene !== i.scene) layoutOptions(i.scene)
  current = i
  list.value = i.device
  if (rebuild) {
    groupKey = key
    group = items.filter((j) => j.device === i.device)
    screen.replaceChildren()
    for (const category of new Set(group.map((j) => j.category))) {
      const optgroup = document.createElement('optgroup')
      optgroup.label = category || 'Screens'
      optgroup.append(...group.filter((j) => j.category === category).map((j) => option(j.title, j.id)))
      screen.append(optgroup)
    }
    el('prev').disabled = el('next').disabled = group.length < 2
  }
  screen.value = i.id
  el('counter').textContent =
    group.indexOf(i) +
    1 +
    ' of ' +
    group.length +
    ' · ' +
    totalPairs +
    ' native pairs · ' +
    catalog.length +
    ' web captures'
  el('groupTitle').textContent = group.length + ' screens · ' + i.layout
  el('detail').className = i.width > i.height ? 'wide' : ''
  document.querySelector('h1').textContent = i.title
  el('try').href = i.url
  const from =
    catalog.find((r) => r.device === i.device && r.scene === i.via) ??
    catalog.find((r) => r.scene === i.via)
  el('journey').textContent = i.via
    ? 'Opened through the app from ' + (from?.title || i.via) + '.'
    : 'Opened as a named scenario.'
  el('viewport').textContent = i.width + ' × ' + i.height + ' · ' + i.layout
  const sources = [i, ...(i.alternates || [])]
  const platform = el('platform')
  platform.hidden = sources.length === 1
  el('nativeLabel').hidden = !platform.hidden
  platform.replaceChildren(...sources.map((s) => option(s.label || 'Native', s.label || '')))
  function showNative(source) {
    platform.value = source.label || ''
    el('status').textContent = source.status
    el('notes').textContent = source.notes
    el('source').textContent = source.source || 'No matching capture available'
    el('size').textContent = source.nativeSize || ''
    showImage('left', source.reference)
  }
  platform.onchange = () => {
    preferred = platform.value
    showNative(sources[platform.selectedIndex])
  }
  showNative(sources.find((s) => s.label === preferred) || i)
  const browserView = el('browserView')
  browserView.hidden = !i.panel
  el('browserLabel').hidden = !!i.panel
  browserView.value = i.panel ? 'panel' : 'web'
  browserView.onchange = () => {
    const panel = browserView.value === 'panel'
    el('detail').className = !panel && i.width > i.height ? 'wide' : ''
    el('rightLabel').textContent = panel ? 'Browser · Popover' : 'Browser'
    showImage('right', panel ? i.panel : i.web)
  }
  browserView.onchange()
  function showImage(id, path) {
    const link = el(id)
    if (!path) {
      link.removeAttribute('href')
      link.textContent = 'Native reference missing'
      return
    }
    const image = new Image()
    image.alt = (id === 'left' ? 'Native ' : 'Web ') + i.title + ' on ' + i.layout
    image.src = path
    link.href = path
    link.replaceChildren(image)
  }
  const grid = el('grid')
  if (rebuild)
    grid.replaceChildren(
      ...group.map((j) => {
        const a = document.createElement('a')
        a.href = '#' + j.id
        a.dataset.search = [j.title, j.category, j.status].join(' ').toLocaleLowerCase()
        a.onclick = () => {
          if (current === j) scrollTo(0, 0)
        }
        const img = new Image()
        img.loading = 'lazy'
        img.alt = ''
        img.src = j.thumbnail || j.web
        const status = document.createElement('small')
        status.textContent = j.status
        a.append(img, j.title, status)
        return a
      }),
    )
  grid.querySelector('[aria-current]')?.removeAttribute('aria-current')
  grid.children[group.indexOf(i)].setAttribute('aria-current', 'page')
  if (rebuild) filterScreens()
  scrollTo(0, 0)
}
// A select changes its value before hashchange fires. Update the URLs,
// images and text in the same event so rapid choices and Open agree.
function selectComparison(id, keepViewer = false) {
  if (location.hash.slice(1) !== id) history.pushState(null, '', '#' + id)
  draw(keepViewer)
  if (keepViewer) inspect()
}
function step(dir) {
  selectComparison(group[(group.indexOf(current) + dir + group.length) % group.length].id)
}
list.onchange = () => {
  const previous = current
  const next =
    items.find((i) => i.device === list.value && i.scene === current.scene) ||
    items.find((i) => i.device === list.value)
  selectComparison(next.id)
  if (previous.scene !== next.scene) {
    const hidden = catalog.find((r) => r.device === next.device && r.scene === previous.scene)
    if (hidden) {
      notice.textContent = 'The current filter hides “' + hidden.title + '” on ' + next.layout + '. '
      const reset = document.createElement('a')
      reset.href = '#' + hidden.id
      reset.textContent = 'Show this screen with all comparisons'
      notice.append(reset)
    } else {
      notice.textContent =
        '“' +
        previous.title +
        '” has no capture on ' +
        next.layout +
        '. Showing “' +
        next.title +
        '” instead.'
    }
  }
}
coverage.onchange = () => {
  filter()
  const next =
    items.find((i) => i.id === current.id) || items.find((i) => i.device === current.device) || items[0]
  selectComparison(next.id)
}
screen.onchange = () => selectComparison(screen.value)
el('next').onclick = () => step(1)
el('prev').onclick = () => step(-1)
addEventListener('hashchange', draw)
addEventListener('keydown', (e) => {
  if (
    !e.altKey &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.target.closest('select,input,[role=region]') &&
    ['ArrowLeft', 'ArrowRight'].includes(e.key)
  ) {
    e.preventDefault()
    const direction = e.key === 'ArrowLeft' ? -1 : 1
    if (viewer.open) inspectStep(direction)
    else step(direction)
  }
})
draw()

// Native simulator images can have two or three pixels per point. Use a
// common display width and keep each image's original aspect ratio.
const panels = [...viewer.querySelectorAll('.photo')]
const slide = el('slide'),
  pan = el('pan'),
  surface = el('surface'),
  divider = el('divider')
const layers = [...surface.querySelectorAll('img')]
const modes = [...el('mode').querySelectorAll('button')]
const steps = [1, 1.5, 2, 3, 4, 6]
let mode = 'pair',
  level = 0
let focus = { x: 0.5, y: 0.5 }
function alignDivider() {
  // At any zoom 50% puts the divider halfway across the visible picture.
  const share = divider.valueAsNumber
  const width = Math.min(surface.offsetWidth, pan.clientWidth)
  const edge = pan.scrollLeft + (width * share) / 100
  surface.style.setProperty('--cut', edge + 'px')
  surface.style.setProperty(
    '--middle',
    pan.scrollTop + Math.min(surface.offsetHeight, pan.clientHeight) / 2 + 'px',
  )
  divider.setAttribute('aria-valuetext', share + '% native, ' + (100 - share) + '% browser')
}
function slideTo(e) {
  const bounds = (surface.offsetWidth > pan.clientWidth ? pan : surface).getBoundingClientRect()
  const width = Math.min(surface.offsetWidth, pan.clientWidth)
  if (!width) return
  divider.value = String(Math.round((100 * (e.clientX - bounds.left)) / width))
  alignDivider()
}
divider.oninput = alignDivider
surface.onpointerdown = (e) => {
  if (!e.isPrimary || e.button !== 0 || (level && !e.target.closest('#handle'))) return
  surface.setPointerCapture(e.pointerId)
  slideTo(e)
}
surface.onpointermove = (e) => {
  if (surface.hasPointerCapture(e.pointerId)) slideTo(e)
}
for (const image of layers) image.onload = fit
pan.onscroll = () => {
  if (!viewer.open || mode !== 'slide') return
  if (surface.offsetWidth > pan.clientWidth)
    focus.x = (pan.scrollLeft + pan.clientWidth / 2) / surface.offsetWidth
  if (surface.offsetHeight > pan.clientHeight)
    focus.y = (pan.scrollTop + pan.clientHeight / 2) / surface.offsetHeight
  alignDivider()
}
function fit() {
  if (!viewer.open) return
  if (mode === 'slide') {
    if (layers.some((image) => !image.naturalWidth)) return
    const ratio = Math.max(...layers.map((image) => image.naturalHeight / image.naturalWidth))
    const width = Math.min(pan.clientWidth, pan.clientHeight / ratio)
    surface.style.width = Math.floor(width * steps[level]) + 'px'
    surface.classList.toggle('draggable', !level)
    pan.scrollLeft = focus.x * surface.offsetWidth - pan.clientWidth / 2
    pan.scrollTop = focus.y * surface.offsetHeight - pan.clientHeight / 2
    alignDivider()
    return
  }
  const visible = panels.filter((panel) => !panel.parentElement.hidden)
  const width = Math.min(
    ...visible.map((panel) => {
      const img = panel.querySelector('img')
      if (!img.naturalWidth) return panel.clientWidth
      return Math.min(panel.clientWidth, (panel.clientHeight * img.naturalWidth) / img.naturalHeight)
    }),
  )
  for (const panel of visible) {
    const image = panel.querySelector('img')
    image.style.width = Math.floor(width * steps[level]) + 'px'
    panel.scrollLeft = focus.x * image.offsetWidth - panel.clientWidth / 2
    panel.scrollTop = focus.y * image.offsetHeight - panel.clientHeight / 2
  }
}
function display(next) {
  mode = next
  slide.hidden = mode !== 'slide'
  viewer.querySelector('.images').hidden = !slide.hidden
  if (mode === 'slide') {
    for (const [index, layer] of layers.entries()) {
      const image = panels[index].querySelector('img')
      if (layer.src !== image.src) layer.src = image.src
      layer.alt = image.alt
    }
  }
  viewer.querySelector('.images').classList.toggle('single', mode !== 'pair')
  for (const button of modes) button.setAttribute('aria-pressed', String(button.dataset.mode === mode))
  panels[0].parentElement.hidden = mode === 'right'
  panels[1].parentElement.hidden = mode === 'left'
  fit()
}
function zoom(index) {
  level = index
  el('smaller').disabled = !level
  el('larger').disabled = level === steps.length - 1
  el('resetZoom').textContent = level ? steps[level] + '×' : 'Fit'
  if (!level) focus = { x: 0.5, y: 0.5 }
  fit()
}
let viewerMode
modes.forEach(
  (button) =>
    (button.onclick = () => {
      viewerMode = button.dataset.mode
      display(viewerMode)
    }),
)
function inspectStep(dir) {
  // Follow the review order for this layout, including its coverage filter.
  if (group.length < 2) return
  selectComparison(group[(group.indexOf(current) + dir + group.length) % group.length].id, true)
}
for (const [key, id, dir] of [
  ['prev', 'viewerPrev', -1],
  ['next', 'viewerNext', 1],
]) {
  el(id).append(el(key).querySelector('svg').cloneNode(true))
  el(id).onclick = () => inspectStep(dir)
}
function inspect() {
  const left = el('left').querySelector('img')
  for (const button of modes) button.disabled = !left && button.dataset.mode !== 'right'
  if (!viewer.open) {
    divider.value = '50'
    viewerMode = undefined
  }
  el('viewerPrev').disabled = el('viewerNext').disabled = screen.options.length < 2
  el('viewerTitle').textContent = current.title + ' · ' + current.layout
  const source = el('platform').value
  el('leftLabel').textContent = source && source !== 'Archive' ? 'Native · ' + source : 'Native'
  el('slideNative').textContent = source && source !== 'Archive' ? source : 'Native'
  const wide = el('detail').classList.contains('wide')
  viewer.querySelector('.images').classList.toggle('wide', wide)
  for (const [index, panel] of panels.entries()) {
    const source = index ? el('right').querySelector('img') : left
    const link = panel.parentElement.querySelector('a')
    const img = panel.querySelector('img')
    if (!source) {
      link.removeAttribute('href')
      img.removeAttribute('src')
      continue
    }
    link.href = img.src = source.src
    img.alt = source.alt
  }
  display(
    !left
      ? 'right'
      : (viewerMode ?? (innerWidth > 760 || (wide && innerHeight > 700) ? 'pair' : 'right')),
  )
  if (!viewer.open) viewer.showModal()
  zoom(0)
}
el('inspect').onclick = inspect
el('closeViewer').onclick = () => viewer.close()
new ResizeObserver(fit).observe(viewer.querySelector('.images'))
new ResizeObserver(fit).observe(pan)
el('smaller').onclick = () => zoom(level - 1)
el('larger').onclick = () => zoom(level + 1)
el('resetZoom').onclick = () => zoom(0)
for (const panel of panels) {
  const image = panel.querySelector('img')
  image.onload = fit
  panel.onscroll = () => {
    if (!viewer.open || panel.parentElement.hidden || !level) return
    const other = panels.find((p) => p !== panel)
    // Track the point under the center, in units of the common image
    // width. The pictures can have different heights and system insets.
    const x = panel.scrollLeft,
      y = panel.scrollTop
    if (image.offsetWidth > panel.clientWidth) focus.x = (x + panel.clientWidth / 2) / image.offsetWidth
    if (image.offsetHeight > panel.clientHeight)
      focus.y = (y + panel.clientHeight / 2) / image.offsetHeight
    if (mode === 'pair') {
      other.scrollLeft = x
      other.scrollTop = y
    }
  }
}
