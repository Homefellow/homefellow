import { ExportCsv, ImportCsv } from './contactFiles'
import { layer } from './sheets'
import { usePersonalSplit } from './personalSplit'
import { AppLink, ShareButton } from './shareActions'
import { useLayoutEffect, useState, useRef, type ReactNode } from 'react'
import {
  Book,
  List,
  AlertCircle,
  Plus,
  Check,
  Download,
  Copy,
  Share,
  Upload,
  PenLine,
  Ellipsis,
  EllipsisVertical,
  Send,
  Inbox,
  Trash2,
} from 'lucide-react'
import { Header, IndexAdd, More, Back, IconButton } from './toolbar'
import { Row, Message } from './tableRows'
import { Choice, Field, SearchBox, Toggle } from './formControls'
import { Confirm, Sheet } from './actionSheet'
import { useDevice, type DeviceState } from './deviceContext'
import { useMacCommands, usePageState } from './pageState'
import {
  contactDelivery,
  removeContact,
  setCard,
  type CardSwitch,
  type ContactDraft,
} from './contactActions'
import {
  type Contact,
  type CardYear,
  addressCheck,
  cardSummary,
  envelope,
  fields,
  missing,
  tagName,
  tagsOf,
  where,
  years,
} from './contactBook'
import { format } from './date'
import { TabletSearch } from './placeSearch'

const day = (date: string) => format(date, { month: 'long', day: 'numeric' })
function yearButtons(d: DeviceState, year: string, pick: (v: string) => void) {
  return (
    <div className="segments year" role="group" aria-label="Card year">
      {years(d).map((y) => (
        <button key={y} aria-pressed={year === y} onClick={() => pick(y)}>
          {y}
        </button>
      ))}
    </div>
  )
}
function cardLine(card: CardYear) {
  return [
    card.include ? 'On the list' : 'Not on the list',
    card.sent_on && 'Sent ' + day(card.sent_on),
    card.received_on && 'Received ' + day(card.received_on),
  ]
    .filter(Boolean)
    .join(' · ')
}
function CardButtons({ row, year, switches }: { row: Contact; year: string; switches?: boolean }) {
  const d = useDevice()
  const current = row.card_year ?? row.card_years?.find((y: CardYear) => y.year === year)
  if (!d.adult) return current ? <small>{cardLine(current)}</small> : null
  const buttons: [CardSwitch, string][] = [
    ['include', 'On the list'],
    ['sent_on', 'Sent'],
    ['received_on', 'Received'],
  ]
  function set(key: CardSwitch, on: boolean) {
    setCard(d, row.id, year, current, key, on)
  }
  return (
    <div
      className={switches ? 'cardSwitches' : 'wrap cardMarks'}
      role="group"
      aria-label={year + ' cards for ' + row.label}
    >
      {buttons.map(([key, label]) => {
        const on = !!current?.[key]
        if (switches)
          return <Toggle key={key} label={label} on={on} change={(value) => set(key, value)} />
        if (d.layout === 'mac')
          return (
            <label key={key}>
              <input
                type="checkbox"
                checked={on}
                disabled={!d.adult}
                onChange={(e) => set(key, e.target.checked)}
              />
              {label}
            </label>
          )
        return (
          <button
            key={key}
            className="chip"
            disabled={!d.adult}
            aria-pressed={on}
            onClick={() => set(key, !on)}
          >
            {on && <Check />}
            {label}
          </button>
        )
      })}
    </div>
  )
}
function CardFlags({
  card,
  compact = false,
  warning,
}: {
  card?: CardYear | null
  compact?: boolean
  warning?: string
}) {
  const flags = [
    { on: card?.include, label: 'On the list', icon: List, style: 'included' },
    { on: card?.sent_on, label: 'Sent', icon: Send, style: 'sent' },
    { on: card?.received_on, label: 'Received', icon: Inbox, style: 'received' },
    { on: warning, label: warning, icon: AlertCircle, style: 'missing' },
  ].filter((f) => f.on)
  return flags.length ? (
    <div className={'bookFlags' + (compact ? ' compact' : '')}>
      {flags.map(({ icon: Icon, style, label }) => (
        <span key={style} className={style} title={label}>
          <Icon aria-hidden="true" />
          <span className={compact ? 'srOnly' : undefined}>{label}</span>
        </span>
      ))}
    </div>
  ) : null
}
function BookSection({
  title,
  children,
  stack = false,
}: {
  title: string
  children: ReactNode
  stack?: boolean
}) {
  const d = useDevice()
  const heading = <h2 className="sectionTitle">{title}</h2>
  const style = stack ? 'card stack' : 'card'
  if (d.layout === 'mac' || (d.android && stack))
    return (
      <section className={style}>
        {heading}
        {children}
      </section>
    )
  return (
    <section className="bookSection">
      {heading}
      <div className={style}>{children}</div>
    </section>
  )
}
function BookField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="bookField">
      <span>{label}</span>
      <span>{children}</span>
    </div>
  )
}
function BookOptions({ year, contact }: { year: string; contact?: string }) {
  const d = useDevice()
  return (
    <IconButton
      label="Address book options"
      icon={d.android ? EllipsisVertical : Ellipsis}
      onClick={() => d.show('bookMenu', { year, contact })}
    />
  )
}
function ContactPage({
  contact,
  year,
  pick,
  back,
}: {
  back?: () => void
  contact: string
  year: string
  pick: (v: string) => void
}) {
  const d = useDevice()
  const c = d.read('contact_get', { contact }).contact
  const { phone, email } = c
  const lines = envelope(c)
  const person = d.entity(c.person)
  const check = addressCheck(c)
  const send = () =>
    d.show('addressCopy', { title: 'Address check', value: check, share: true, contact })
  const mac = d.layout === 'mac'
  // Touch details always edit this year, even when browsing a different mailing list.
  const cardYear = mac ? year : d.today.slice(0, 4)
  const copy = (title: string, value: string) => d.show('addressCopy', { title, value, contact })
  const copyCheck = async () => {
    try {
      await navigator.clipboard.writeText(check)
      d.alert('Copied the address check')
    } catch {
      copy('Address check', check)
    }
  }
  return (
    <div className="stack contactPage">
      {d.largeType && !d.wide ? (
        <>
          <header className="pageHeader bookBar">
            <Back action={back} />
            <strong>Household</strong>
            {d.adult && <More onClick={() => d.show('contactMenu', { contact })} />}
          </header>
          <h1>{c.label}</h1>
        </>
      ) : (
        <Header title={c.label} subtitle={mac ? where(c) : undefined} back={!d.wide && (back ?? true)}>
          {mac && d.wide && yearButtons(d, year, pick)}
          {mac ? (
            <BookOptions year={year} contact={contact} />
          ) : (
            d.adult && <More onClick={() => d.show('contactMenu', { contact })} />
          )}
        </Header>
      )}
      {mac && (
        <CardFlags card={c.card_years.find((y: CardYear) => y.year === year)} warning={missing(c)} />
      )}
      <BookSection title="Address" stack>
        {lines.length > 0 && (
          <div className="address">
            {lines.map((s, i) => (
              <div key={i}>{s}</div>
            ))}
          </div>
        )}
        {d.android && !lines.length ? (
          <small>No address yet</small>
        ) : (
          !mac && missing(c) && <small className="danger">{missing(c)}</small>
        )}
        {c.verified_on && (
          <small>
            Address checked {format(c.verified_on, { month: 'long', day: 'numeric', year: 'numeric' })}
          </small>
        )}
        {mac && (
          <div className="wrap">
            <button className="solid" onClick={() => copy('Address check', check)}>
              Copy address check
            </button>
            {lines.length > 0 && (
              <button className="soft" onClick={() => copy('Address', [c.label, ...lines].join('\n'))}>
                Copy address
              </button>
            )}
          </div>
        )}
      </BookSection>
      {d.android ? (
        <div className="wrap checkAddress">
          <button className="sun" onClick={send}>
            Send address check
          </button>
          <button onClick={copyCheck}>Copy address check</button>
        </div>
      ) : (
        !mac && (
          <section className="card addressActions">
            <Row icon={<Copy />} title="Copy address check" arrow={false} onClick={copyCheck} />
            <Row icon={<Share />} title="Send address check" arrow={false} onClick={send} />
          </section>
        )
      )}
      <BookSection title="About them">
        {c.greeting && <BookField label="Greeting">{c.greeting}</BookField>}
        {c.members && <BookField label="Who’s in it">{c.members}</BookField>}
        {phone && (
          <BookField label="Phone">
            <button
              onClick={() =>
                d.show('addressCopy', { title: 'Phone number', value: phone, action: 'Call', contact })
              }
            >
              {c.phone}
            </button>
          </BookField>
        )}
        {email && (
          <BookField label="Email">
            <button
              onClick={() =>
                d.show('addressCopy', {
                  title: 'Email address',
                  value: email,
                  action: 'Email',
                  contact,
                })
              }
            >
              {c.email}
            </button>
          </BookField>
        )}
        {person && (
          <BookField label="In Home">
            <button onClick={() => d.push('entity', { id: person.id })}>{person.name}</button>
          </BookField>
        )}
        {!!c.tags.length && <BookField label="Tags">{c.tags.map(tagName).join(', ')}</BookField>}
        {c.notes &&
          (mac ? (
            <BookField label="Notes">{c.notes}</BookField>
          ) : (
            <div className="bookNotes">
              <small>Notes</small>
              {c.notes}
            </div>
          ))}
        {!c.tags.length && !c.greeting && !person && !c.email && !c.phone && !c.notes && !c.members && (
          <Message>No details yet.</Message>
        )}
      </BookSection>
      {d.adult && (
        <BookSection title={'This year’s card, ' + cardYear}>
          <CardButtons row={c} year={cardYear} switches={d.android} />
        </BookSection>
      )}
      {mac && !d.wide && yearButtons(d, year, pick)}
      {!!c.card_years.length && (
        <BookSection title="Holiday cards">
          {c.card_years.map((y: CardYear) => (
            <BookField key={y.year} label={y.year}>
              {cardLine(y)}
            </BookField>
          ))}
        </BookSection>
      )}
      {!mac && d.adult && (
        <div className="stack">
          <button className="soft" onClick={() => d.show('editContact', { contact })}>
            Edit household
          </button>
          <button className="danger" onClick={() => d.show('removeContact', { contact })}>
            Remove {c.label}
          </button>
        </div>
      )}
    </div>
  )
}
export function Contacts() {
  const d = useDevice()
  const pane = usePersonalSplit('Address book')
  const [year, pick] = usePageState('year', d.route.year || d.today.slice(0, 4))
  const [tag, choose] = usePageState('tag', '')
  const [onList, include] = usePageState('onList', !!d.route.card)
  const [incomplete, filter] = usePageState('incomplete', !!d.route.incomplete)
  const [query, search] = usePageState('query', '')
  const book: Contact[] = d.read('contacts_list', { include_card_year: year }).contacts
  const tags = tagsOf(book)
  const rows: Contact[] = d.read('contacts_list', {
    query: query.trim() || undefined,
    tag: tag || undefined,
    year: onList ? year : undefined,
    include_card_year: year,
    missing_address_only: incomplete,
  }).contacts
  const mac = d.layout === 'mac'
  const split = d.wide && !mac && !d.android
  const panel = useRef<HTMLDivElement>(null)
  const [id, select] = usePageState<string | undefined>('selected', d.route.id)
  const selected = (d.wide ? rows : book).find((p) => p.id === id) ?? (d.wide ? rows[0] : undefined)
  // A split view changes its selection in place. Pushing a fresh index here
  // would lose the search filter and add one Back step per household.
  const open = (c: Contact) => {
    pane.reveal()
    return d.wide ? select(c.id) : d.push('contacts', { id: c.id, year })
  }
  const back = d.route.id ? undefined : () => select(undefined)
  useMacCommands((key) => {
    const field = panel.current?.querySelector<HTMLInputElement>('input[type=search]')
    if (key === 'f' && field) {
      field.focus()
      field.select()
    } else if (key === 'escape' && query) search('')
    else if (key === 'n' && d.adult) d.show('editContact', { year })
    else if (key === 'e' && d.adult && selected) d.show('editContact', { contact: selected.id })
    else return false
    return true
  })
  useLayoutEffect(() => {
    if (!d.wide) return
    panel.current
      ?.querySelector('.contactRow.selected')
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }, [selected?.id, d.wide, pane.index])
  const included = book.filter((c) => c.card_year?.include)
  const missingCount = included.filter((c) => c.missing_address.length).length
  const missingFilter = (
    <button
      aria-pressed={incomplete}
      aria-description={d.largeType ? 'Missing an address' : undefined}
      className="chip"
      onClick={() => filter(!incomplete)}
    >
      {d.largeType ? 'No address' : 'Missing an address'}
      {mac && <span>{missingCount}</span>}
    </button>
  )
  const sent = included.filter((c) => c.card_year?.sent_on).length
  const received = book.filter((c) => c.card_year?.received_on).length
  const empty = (
    <section className="emptyCollection stack">
      <Book />
      <h2>{book.length ? 'No households match.' : 'No households yet'}</h2>
      {!book.length && d.adult && (
        <button className="soft" onClick={() => d.show('editContact', { year })}>
          Add a household
        </button>
      )}
    </section>
  )
  const detail = selected ? (
    <ContactPage back={back} key={selected.id} contact={selected.id} year={year} pick={pick} />
  ) : split ? (
    empty
  ) : (
    <div className="stack">
      {!d.wide && <Back action={back} />}
      {d.wide && (
        <div className="line">
          {yearButtons(d, year, pick)}
          {mac && <BookOptions year={year} />}
        </div>
      )}
      <Message>
        {d.wide && book.length
          ? 'No households match.'
          : id
            ? 'This household isn’t here anymore.'
            : 'Choose a household.'}
      </Message>
    </div>
  )
  if (!d.wide && id) return detail
  const list = (
    <div className="stack contactList" ref={panel}>
      <Header
        title="Address book"
        back={d.android || !d.wide}
        subtitle={
          d.android
            ? book.length + (book.length === 1 ? ' household' : ' households')
            : mac && d.wide
              ? sent + ' sent · ' + received + ' received'
              : undefined
        }
      >
        {mac && book.length > 0 ? (
          d.adult && (
            <IconButton
              className="solid"
              label="Add a household"
              icon={Plus}
              onClick={() => d.show('editContact', { year })}
            />
          )
        ) : (
          <div className="pill">
            {d.adult && (
              <IndexAdd
                grouped
                label={split ? 'Add' : 'Add a household'}
                onClick={() =>
                  split ? d.show('bookMenu', { year, add: true }) : d.show('editContact', { year })
                }
              />
            )}
            <BookOptions year={year} />
          </div>
        )}
      </Header>
      {book.length ? (
        <>
          {!split && (
            <SearchBox
              placeholder={
                d.android && !d.largeType
                  ? 'Search the address book'
                  : d.wide
                    ? 'Filter households'
                    : 'Search'
              }
              value={query}
              change={search}
            />
          )}
          <div className="filters bookFilters">
            {!mac && missingFilter}
            <button aria-pressed={onList} className="chip" onClick={() => include(!onList)}>
              On the list{mac && <span>{included.length}</span>}
            </button>
            {mac && missingFilter}
            {tags.map((t) => (
              <button
                key={t}
                className="chip"
                aria-pressed={tag === t}
                onClick={() => choose(t === tag ? '' : t)}
              >
                {tagName(t)}
              </button>
            ))}
          </div>
          {(!mac || !d.wide) && (
            <div className={d.android ? 'card holidayYear stack' : 'yearContents'}>
              <h2 className="sectionTitle">Holiday cards</h2>
              {yearButtons(d, year, pick)}
              <small className="yearCaption">
                {!included.length && !received ? (
                  'Nobody on the list yet'
                ) : (
                  <>
                    {included.length ? cardSummary(book) : '0 on the list'}
                    {d.android ? <br /> : ' · '}
                    {sent} sent
                    {received > 0 && ' · ' + received + ' received'}
                  </>
                )}
              </small>
            </div>
          )}
          <div
            className="stack smallGap bookRows"
            onKeyDown={(event) => {
              if (!mac || event.altKey || event.shiftKey || event.ctrlKey || event.metaKey) return
              if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
              const buttons = [
                ...event.currentTarget.querySelectorAll<HTMLButtonElement>('.contactRow button.row'),
              ]
              if (!(event.target instanceof HTMLButtonElement)) return
              const at = buttons.indexOf(event.target)
              if (at < 0) return
              event.preventDefault()
              const next =
                event.key === 'Home'
                  ? 0
                  : event.key === 'End'
                    ? buttons.length - 1
                    : at + (event.key === 'ArrowDown' ? 1 : -1)
              buttons[next]?.focus()
              buttons[next]?.click()
            }}
          >
            {rows.map((c) => (
              <section
                key={c.id}
                className={'card contactRow ' + (selected?.id === c.id ? 'selected' : '')}
              >
                <Row
                  title={c.label}
                  note={missing(c) ? <span className="danger">{missing(c)}</span> : where(c)}
                  arrow={!d.wide}
                  onClick={() => open(c)}
                  current={selected?.id === c.id}
                  onMenu={() => d.show('contactMenu', { contact: c.id, fromIndex: true })}
                >
                  {mac && <CardFlags compact card={c.card_year} />}
                </Row>
                {(!mac || !d.wide) && <CardButtons row={c} year={year} />}
              </section>
            ))}
            {!rows.length && !split && <Message>No households match.</Message>}
          </div>
        </>
      ) : (
        !split && empty
      )}
    </div>
  )
  return d.wide && (!mac || book.length) ? (
    <div className="library addressLibrary" {...pane.panes}>
      {split && (book.length > 0 || pane.toggle) && (
        <div className="bookTools">
          {pane.toggle}
          {book.length > 0 && <TabletSearch value={query} change={search} />}
        </div>
      )}
      {pane.index && list}
      <div className="libraryDetail">{detail}</div>
    </div>
  ) : (
    list
  )
}
// Render the same provisional chip as ContactsWords. The store validates
// and canonicalizes the final tag list when the household is saved.
function tagDraft(value: string) {
  return value
    .normalize('NFKC')
    .trim()
    .toLowerCase()
    .replace(/[\s,;|_]+/gu, '_')
    .replace(/^_|_$/g, '')
    .normalize('NFC')
}

function EditContact({ current }: { current?: Contact }) {
  const d = useDevice()
  // Keep the original snapshot to find only fields touched in this sheet.
  // Sync can supply a newer contact while this editor is still open.
  const [c] = useState(current)
  const [values, set] = useState<ContactDraft>(c || {})
  const [checked, verify] = useState(!!c?.verified_on)
  const [tags, tag] = useState<string[]>(c?.tags || [])
  const [newTag, typeTag] = useState('')
  const tagBox = useRef<HTMLInputElement>(null)
  const known = tagsOf(d.read('contacts_list').contacts)
  const choices = [...new Set([...known, ...tags])]
  const pending = tagDraft(newTag)
  const tooLong = new TextEncoder().encode(pending).length > 64
  const addTag = () => {
    if (!pending || tooLong) return
    if (!tags.includes(pending)) tag([...tags, pending])
    typeTag('')
    tagBox.current?.focus()
  }
  const update = (k: keyof ContactDraft, v: string) => set({ ...values, [k]: v })
  const field = (k: keyof typeof fields) => (
    <Field
      key={k}
      label={k === 'verified_on' ? 'Checked on' : fields[k]}
      value={values[k] ?? ''}
      placeholder={
        k === 'greeting'
          ? 'Alex & Priya'
          : k === 'members'
            ? 'Alex, Priya, Leo, Maya'
            : k === 'street1'
              ? '12 Oak St'
              : undefined
      }
      focus={!c && k === 'label'}
      max={k === 'verified_on' && d.layout === 'mac' ? d.today : undefined}
      change={(v) => update(k, v)}
      type={k === 'notes' ? 'textarea' : k === 'verified_on' ? 'date' : k === 'phone' ? 'tel' : 'text'}
      required={k === 'label'}
    />
  )
  const [save] = useState(() => contactDelivery(c))
  function submit() {
    const labels = [...new Set(pending ? [...tags, pending] : tags)]
    const id = save(d, { ...values, verified_on: checked ? values.verified_on : null }, labels)
    if (!id) return
    if (c) d.finish()
    else d.push('contacts', { id, year: d.sheet?.year })
  }
  return (
    <Sheet
      title={d.layout === 'mac' ? c?.label || 'Add a household' : c ? 'Edit household' : 'New household'}
      label={c ? 'Save' : 'Add'}
      submit={submit}
      disabled={!values.label?.trim() || tooLong || (checked && !values.verified_on)}
    >
      <small>Use fictional sample details only.</small>
      <div className="stack contactEditor">
        <section className="card contactFields">
          {field('label')}
          {field('greeting')}
          {field('members')}
          <Choice
            label="In Home"
            value={values.person ?? ''}
            change={(v) => update('person', v)}
            options={[['', 'No one'], ...d.groups.people.map((p): [string, string] => [p.id, p.name])]}
          />
        </section>
        <section>
          <h3 className="sectionTitle">Address</h3>
          <div className="card contactFields">
            {(['street1', 'street2', 'city', 'region', 'postal_code', 'country'] as const).map(field)}
            <Toggle
              label="Address checked"
              on={checked}
              change={(on) => {
                verify(on)
                if (on && !values.verified_on) update('verified_on', d.today)
              }}
            />
            {checked && field('verified_on')}
          </div>
        </section>
        <section>
          <h3 className="sectionTitle">How to reach them</h3>
          <div className="card contactFields">
            {field('phone')}
            {field('email')}
          </div>
        </section>
        <section>
          <h3 className="sectionTitle">Tags</h3>
          <div className="card stack">
            {choices.length ? (
              <div className="wrap" role="group" aria-label="Tags">
                {choices.map((t) => (
                  <button
                    key={t}
                    type="button"
                    className="chip"
                    aria-pressed={tags.includes(t)}
                    onClick={() => tag(tags.includes(t) ? tags.filter((x) => x !== t) : [...tags, t])}
                  >
                    {tags.includes(t) && <Check />}
                    {tagName(t)}
                  </button>
                ))}
              </div>
            ) : (
              <small>No tags yet</small>
            )}
            <div className="line">
              <input
                ref={tagBox}
                aria-label="New tag"
                placeholder="New tag"
                value={newTag}
                onChange={(e) => typeTag(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && !e.nativeEvent.isComposing && !e.metaKey && !e.ctrlKey) {
                    e.preventDefault()
                    addTag()
                  }
                }}
              />
              <button
                type="button"
                className="soft"
                aria-label="Add tag"
                disabled={!pending || tooLong}
                onClick={addTag}
              >
                Add
              </button>
            </div>
            {tooLong && (
              <small className="danger" role="status">
                This tag is too long. Use a shorter name.
              </small>
            )}
          </div>
        </section>
        <section>{field('notes')}</section>
      </div>
    </Sheet>
  )
}
function CopyAddress({ current }: { current?: Contact }) {
  const d = useDevice(),
    s = layer(d.sheet, 'addressCopy')
  const [message, show] = useState('')
  if (current) {
    const value =
      s.action === 'Call'
        ? current.phone
        : s.action === 'Email'
          ? current.email
          : s.title === 'Address'
            ? [current.label, ...envelope(current)].join('\n')
            : addressCheck(current)
    if (value !== s.value)
      return (
        <Sheet title={s.title}>
          <p>This household changed. Open the latest details and try again.</p>
        </Sheet>
      )
  }
  const footer = (
    <div className="addressCopyActions stack smallGap">
      {message && <small role="status">{message}</small>}
      <button
        type="button"
        className="solid"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(s.value)
            show('Copied')
          } catch {
            show('Select the text to copy it.')
          }
        }}
      >
        <Copy />
        Copy
      </button>
    </div>
  )
  return (
    <Sheet title={s.title} bottomAction={footer}>
      <textarea value={s.value} aria-label={s.title} readOnly onFocus={(e) => e.target.select()} />
      <small>
        {s.action || (s.share && typeof navigator.share === 'function')
          ? 'Review this example before opening another app.'
          : 'Copy this text to use it elsewhere.'}
      </small>
      {s.action && <AppLink action={s.action} value={s.value} />}
      {s.share && <ShareButton label="Share address check" data={{ text: s.value }} />}
    </Sheet>
  )
}
function RemoveContact({ current }: { current: Contact }) {
  const d = useDevice()
  const [previous] = useState(current)
  return (
    <Confirm
      title={'Remove ' + previous.label + '?'}
      text="The household and its cards will leave the address book. You can undo this."
      blocked={
        JSON.stringify(previous) === JSON.stringify(current)
          ? undefined
          : 'This household changed. Check the latest details first.'
      }
      action={() => {
        if (removeContact(d, current.id)) {
          if (d.route.id) d.go('contacts', { year: d.route.year })
          else d.finish()
        }
      }}
    />
  )
}
export function BookSheet() {
  const d = useDevice(),
    s = layer(
      d.sheet,
      'editContact',
      'addressCopy',
      'contactMenu',
      'removeContact',
      'bookMenu',
      'importCsv',
      'exportCsv',
    ),
    contact = s.contact
  // A summary can rule out a removed contact. Only contact_get carries every card year.
  const c =
    contact && d.read('contacts_list').contacts.some((p) => p.id === contact)
      ? d.read('contact_get', { contact }).contact
      : undefined
  const removed = (
    <Sheet title="Address book">
      <Message>This household was removed.</Message>
    </Sheet>
  )
  if (s.name === 'removeContact' || s.name === 'contactMenu') {
    if (!c) return removed
    if (s.name === 'removeContact') return <RemoveContact current={c} />
    return <ContactMenu c={c} fromIndex={s.fromIndex} />
  }
  if (contact && !c) return removed
  switch (s.name) {
    case 'editContact':
      return <EditContact key={c?.id} current={c} />
    case 'addressCopy':
      return <CopyAddress current={c} />
    case 'exportCsv':
      return <ExportCsv />
    case 'importCsv':
      return <ImportCsv />
    default:
      return (
        <Sheet title="Address book">
          <section className="card">
            {c && (
              <Row
                title="Copy address check"
                icon={<Copy />}
                onClick={() =>
                  d.show('addressCopy', {
                    title: 'Address check',
                    value: addressCheck(c),
                    contact: c.id,
                  })
                }
              />
            )}
            {d.adult && (d.android || d.layout === 'mac' || !d.wide || s.add) && (
              <>
                {c ? (
                  <Row
                    title="Edit"
                    icon={<PenLine />}
                    onClick={() => d.show('editContact', { contact: c.id })}
                  />
                ) : (
                  (s.add || d.layout === 'mac') && (
                    <Row
                      title="Add a household"
                      icon={<Plus />}
                      onClick={() => d.show('editContact', { year: s.year })}
                    />
                  )
                )}
                <Row
                  title="Import CSV"
                  icon={<Upload />}
                  onClick={() => d.show('importCsv', { year: s.year })}
                />
              </>
            )}
            {!s.add && (
              <Row
                title="Export CSV"
                icon={<Download />}
                onClick={() => d.show('exportCsv', { year: s.year })}
              />
            )}
            {d.adult && c && (
              <Row
                title="Remove"
                icon={<Trash2 />}
                className="danger"
                onClick={() => d.show('removeContact', { contact: c.id })}
              />
            )}
          </section>
        </Sheet>
      )
  }
}

function ContactMenu({ c, fromIndex }: { c: Contact; fromIndex?: boolean }) {
  const d = useDevice()
  return (
    <Sheet title={c.label}>
      <section className="card">
        {fromIndex && (
          <Row
            title="Copy address check"
            icon={<Copy />}
            onClick={() =>
              d.show('addressCopy', {
                title: 'Address check',
                value: addressCheck(c),
                contact: c.id,
              })
            }
          />
        )}
        {d.adult && (
          <>
            {' '}
            <Row
              title="Edit"
              icon={<PenLine />}
              onClick={() => d.show('editContact', { contact: c.id })}
            />
            <Row
              title="Remove"
              icon={<Trash2 />}
              className="danger"
              onClick={() => d.show('removeContact', { contact: c.id })}
            />
          </>
        )}
      </section>
    </Sheet>
  )
}
