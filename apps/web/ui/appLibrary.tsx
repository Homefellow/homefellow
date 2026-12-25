import { toGet } from './listTerms'
import { appInfo, type BuiltInApp } from './builtInApps'
import { layer } from './sheets'
import { isTab } from './destinations'
import { useLayoutEffect, useRef } from 'react'
import {
  ArrowLeftRight,
  ChevronRight,
  CirclePlus,
  LayoutGrid,
  ListChecks,
  Lock,
  Search,
  Settings,
  X,
  SlidersHorizontal,
} from 'lucide-react'
import { Header, IconButton } from './toolbar'
import { Sheet } from './actionSheet'
import { SymbolIcon, places } from './places'
import { useDevice } from './deviceContext'
import { usePageCommands, usePageState } from './pageState'
import { keys, shortcutOrder } from './appAccess'
import tokens from '../../../assets/design/tokens.json'

const lower = (value: string) => value.normalize('NFC').toLocaleLowerCase()
function Tile({ app, setup = false, open }: { app: BuiltInApp; setup?: boolean; open: () => void }) {
  const [label, Icon] = places[app]
  const hint = appInfo[app].detail
  return (
    <button
      type="button"
      aria-description={setup ? hint + '. Asks before turning this on for your household' : hint}
      className={setup ? 'card appSetup' : 'card appTile'}
      style={{ '--app-tint': tokens.fills[keys.indexOf(app) + 1] } as React.CSSProperties}
      onClick={open}
    >
      <span className="pickerIcon">
        <Icon />
      </span>
      <span className="appInfo">
        {setup && <span className="srOnly">Set up </span>}
        <strong>{label}</strong>
        <small aria-hidden>{hint}</small>
      </span>
      {setup ? <CirclePlus /> : <ChevronRight />}
    </button>
  )
}

export function EnableApp() {
  const d = useDevice()
  const { app, clear } = layer(d.sheet, 'enableApp')
  const canEnable = d.appAccess.discoverable.includes(app)
  // The other phone may have enabled the app already. Never issue a stale write.
  useLayoutEffect(() => {
    if (!canEnable && d.active) d.close()
  }, [canEnable, d.active])
  if (!canEnable) return null
  const name = places[app][0]
  return (
    <Sheet
      title={'Turn on ' + name + '?'}
      closeLabel="Cancel"
      label="Turn On"
      mainButton
      submit={() => {
        if (d.write('set_household_app', { app, enabled: true }, 'App added')) {
          clear()
          d.close()
        }
      }}
    >
      <p>
        {app === 'contacts'
          ? 'Everyone in your household can use the address book on personal devices. Contacts stay off shared devices and Family Screens.'
          : 'This turns on ' +
            name +
            ' for your household. You can turn it off again in household settings.'}
      </p>
    </Sheet>
  )
}

export function AppLibrary() {
  const d = useDevice()
  const [query, set] = usePageState('searchApps', '')
  const field = useRef<HTMLInputElement>(null)
  usePageCommands(d.layout, (key) => {
    if (key !== 'f') return false
    field.current?.focus()
    field.current?.select()
    return true
  })
  const search = lower(query.trim())
  const active = shortcutOrder(d)
  const matches = (id: BuiltInApp) =>
    !search || lower(places[id][0]).includes(search) || lower(appInfo[id].detail).includes(search)
  const apps = active.filter(isTab).filter(matches)
  const more = d.appAccess.discoverable.filter(matches)
  const lists = active.includes('lists') ? d.read('lists').lists : []
  const links = search
    ? lists.filter((l) => lower(l.name).includes(search))
    : lists.filter((l) => l.to_get > 0).slice(0, 3)
  const placeholder = active.includes('lists') ? 'Search apps and lists' : 'Search apps'
  const short = d.layout === 'phone' || d.largeType || d.width < 650
  const shortcuts = () => d.show('picker', { library: true })
  const SearchContainer = d.android ? 'div' : 'label'
  const mac = d.layout === 'mac'
  const manage = () =>
    mac && d.wide
      ? d.push('settings', { section: 'appSettings' })
      : d.show('appSettings', { library: true })
  return (
    <div className="stack appLibrary">
      <Header title="Apps">
        {d.layout !== 'phone' &&
          active.length > 1 &&
          (short ? (
            <IconButton label="Shortcuts" icon={ArrowLeftRight} className="pill" onClick={shortcuts} />
          ) : (
            <button className="pill" type="button" onClick={shortcuts}>
              Shortcuts
            </button>
          ))}
        {d.adult &&
          !d.shared &&
          (short || d.android ? (
            <IconButton
              label="Manage apps"
              className="pill"
              icon={d.android ? Settings : SlidersHorizontal}
              onClick={manage}
            />
          ) : (
            <button className="pill" type="button" onClick={manage}>
              Manage apps
            </button>
          ))}
      </Header>
      <SearchContainer className="search">
        <Search />
        <input
          type="search"
          aria-label={placeholder}
          ref={field}
          value={query}
          placeholder={d.android && d.largeType ? 'Search' : placeholder}
          onChange={(e) => set(e.target.value)}
        />
        {d.android && query && (
          <IconButton
            icon={X}
            label="Clear search"
            onClick={() => {
              set('')
              field.current?.focus()
            }}
          />
        )}
      </SearchContainer>
      {!apps.length && !more.length && !links.length && (
        <div className="stack appEmpty" role="status">
          <LayoutGrid />
          <h2>{search ? 'No matching apps or lists' : 'No apps enabled'}</h2>
          <p>{search ? 'Try a different search.' : 'Apps enabled for this device will appear here.'}</p>
        </div>
      )}
      {!!apps.length && (
        <section className="appTiles" aria-label="Enabled apps">
          {apps.map((app) => (
            <Tile key={app} app={app} open={() => d.openTab(app, true)} />
          ))}
        </section>
      )}
      {!!links.length && (
        <section className="stack smallGap appLinks">
          <h2 className="sectionTitle">{search ? 'Lists' : 'Active lists'}</h2>
          <div className="card">
            {links.map((l) => {
              const count = toGet(l.to_get)
              return (
                <button
                  className="row"
                  type="button"
                  key={l.id}
                  onClick={() => d.push('list', { id: l.id })}
                  aria-description={count + (l.private ? ', private' : '')}
                >
                  {d.android ? (
                    <ListChecks />
                  ) : (
                    <SymbolIcon name={l.icon ?? (l.groceries ? 'cart' : 'list')} />
                  )}
                  <span className="grow">{l.name}</span>
                  {l.private && <Lock />}
                  <strong aria-hidden>{mac || d.android ? count : l.to_get}</strong>
                  {!d.android && <ChevronRight />}
                </button>
              )
            })}
          </div>
        </section>
      )}
      {!!more.length && (
        <section className="stack smallGap">
          <h2 className="sectionTitle">Add to your household</h2>
          <div className={mac ? 'appTiles' : 'stack smallGap'}>
            {more.map((app) => (
              <Tile
                key={app}
                app={app}
                setup
                open={() => d.show('enableApp', { app, clear: () => set('') })}
              />
            ))}
          </div>
        </section>
      )}
    </div>
  )
}
