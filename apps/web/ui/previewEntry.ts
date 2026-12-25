import { overlay, type Layer } from './sheets'
import { page, type Page as PageRoute } from './destinations'
import { appFor, appPath } from './navigation'
import { conversation, firstSuggestion } from './ask/controller'
import type { DeviceEntry } from './device'
import { scenario } from './store'
import { initial } from './previewRoutes'
export type PreviewEntry = { scene: string; number: number }

/** A named review scene enters through the same page stacks as ordinary navigation. */
export function previewEntry(jump: PreviewEntry, consumed: () => void): DeviceEntry {
  return {
    number: jump.number,
    scene: jump.scene,
    open(d, stack, pane, prefs) {
      const { shared, show, alert, setFilter } = d
      const { parked, lastApp, nav, modal } = stack
      const { mac, android, wideFor } = pane
      if (jump.scene) {
        if (jump.scene === 'incoming' && !shared) {
          show('incoming')
          consumed()
          return
        }
        const start = initial(d, jump.scene, scenario && jump.number === 0)
        if (!start || !page.valid(start[0]) || (start[1] && !overlay.valid(start[1]))) {
          alert('This destination is unavailable.')
          consumed()
          return
        }
        const [r, s] = start
        // Start the debug demo with a reviewable question. The visitor
        // still decides whether to load the optional model and send it.
        if (scenario && !shared && jump.number === 0 && jump.scene === 'askDemo')
          conversation(d).draft = firstSuggestion
        if (scenario && shared && jump.number === 0 && jump.scene === 'photoRest') {
          // The fixed sample is a local display preference in this temporary
          // device only. Subsequent edits go through the normal code gate.
          prefs.current.framePhotos = { enabled: true, source: 'local', local: ['plate-day'] }
        }
        parked.clear()
        lastApp.current = undefined
        // A named detail still belongs to a real tab. Back should lead to
        // the index the visitor would have used to open it.
        const destination = { ...r, jump: jump.number }
        if (!shared && appFor(r.name)) nav(appPath(destination))
        else {
          const parent =
            r.name === 'todos' && !mac && !shared
              ? android
                ? 'today'
                : 'calendar'
              : r.name === 'day'
                ? shared
                  ? (r.source ?? 'week')
                  : 'calendar'
                : r.name === 'list'
                  ? 'lists'
                  : r.name === 'entity' || r.name === 'area'
                    ? 'home'
                    : undefined
          const prior: PageRoute | undefined =
            jump.scene === 'dayEmpty' && !mac
              ? { name: 'calendar', mode: 'month', date: r.date }
              : parent
                ? { name: parent }
                : undefined
          nav(prior ? [prior, destination] : [destination])
        }
        const layers: Layer[] = []
        if (s) {
          if (r.section === 'devices' && s.name !== 'devices') {
            if (!wideFor('settings')) layers.push({ name: 'devices' })
            if (s.name === 'removeDevice') layers.push({ name: 'settingsDevice', id: s.p.device })
          }
          if (!shared && s.name === 'newTodo' && s.sourceEvent && s.event) {
            layers.push({ name: 'event', id: s.event, occurrence: s.occurrence })
          }
          layers.push(s)
        }
        modal(layers)
        setFilter(r.filter || '')
        consumed()
      }
    },
  }
}
