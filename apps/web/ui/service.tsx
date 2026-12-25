import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { CalendarDays, CheckCircle, Circle, History, Plus, RotateCw } from 'lucide-react'
import { Choice, Field, Toggle } from './formControls'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { DateField } from './homeDates'
import { dateWords, factWords, type Fact } from './factValues'
import { format, month, plus } from './date'
import { lengthLabel } from './todoActions'
import type { DisplayPage } from './factGroups'

import { decode, optional } from './decode'
import {
  history as serviceHistory,
  serviceSheet,
  type ReviewedService,
  type Reminder,
  type Supply,
  type Unit,
} from './maintenance'
import { useMaintenance, usePendingVisit } from './useMaintenance'

type ServicePage = Pick<DisplayPage, 'name' | 'entity_type' | 'left' | 'typed' | 'service' | 'supplies'>

function distinct(records: ReviewedService[]) {
  const seen = new Set<string>()
  return records.filter((record) => {
    if (seen.has(record.work)) return false
    seen.add(record.work)
    return true
  })
}
// Rust orders these across units and partial dates. Preserve that order and
// keep a vehicle's most recent reading attached to its original job.
function highlights(records: ReviewedService[], vehicle: boolean) {
  const recent = distinct(records).slice(0, 3)
  const reading = vehicle && records.find((r) => r.odometer != null && r.unit)
  if (!reading || recent.includes(reading)) return recent
  return records.filter((r) => r === reading || recent.slice(0, 2).includes(r))
}
export function oilInterval(page: ServicePage): Fact | undefined {
  if (
    page.entity_type === 'vehicle' &&
    !page.left &&
    decode(optional(serviceHistory), page.service)?.options.some((o) => o.id === 'oil_change')
  )
    return page.typed.find((f: Fact) => f.id === 'oil_change_every')
}

export function ServiceHistory({
  page,
  open,
  edit,
  feedback,
}: {
  page: ServicePage
  feedback?: ReactNode
  open?: (fields: { record?: ReviewedService; work?: string }) => void
  edit?: (f: Fact) => void
}) {
  const notice = useRef<HTMLDivElement>(null)
  const hasFeedback = !!feedback
  useLayoutEffect(() => {
    if (hasFeedback) notice.current?.scrollIntoView({ block: 'nearest' })
  }, [hasFeedback])
  const [expanded, expand] = useState(false)
  const [again, select] = useState(false)
  const service = decode(optional(serviceHistory), page.service)
  const interval = edit && oilInterval(page)
  if (!service || (!open && !service.records.length && !interval)) return null
  const { options, records } = service
  const pet = page.entity_type === 'animal',
    vehicle = page.entity_type === 'vehicle' && !page.left
  const recent = highlights(records, vehicle)
  const supplies: Supply[] = page.supplies || []
  const repeatable = distinct(records).filter(
    (r) => options.some((o) => o.id === r.work) && !supplies.some((s) => s.work === r.work),
  )
  const label = (r: ReviewedService) =>
    r.work_label || options.find((o) => o.id === r.work)?.label || r.work
  const controls = open && (
    <>
      <Row
        title={pet ? 'Log care' : 'Log maintenance'}
        icon={<Plus />}
        note={options
          .slice(0, 3)
          .map((o) => o.label)
          .join(' · ')}
        onClick={() => open({})}
      />
      {feedback && <div ref={notice}>{feedback}</div>}
      {!!repeatable.length && (
        <>
          <button type="button" className="row" aria-expanded={again} onClick={() => select(!again)}>
            <RotateCw />
            Log again
          </button>
          {again && (
            <div className="wrap">
              {repeatable.map((r) => (
                <button
                  type="button"
                  className="chip"
                  key={r.work}
                  onClick={() => {
                    select(false)
                    open({ work: r.work })
                  }}
                >
                  {label(r)}
                </button>
              ))}
            </div>
          )}
        </>
      )}
    </>
  )
  return (
    <section className="serviceHistory stack smallGap">
      <h2 className="sectionTitle">{pet ? 'Care history' : 'Maintenance'}</h2>
      <div className="card">
        {!vehicle && controls}
        {(expanded ? records : recent).map((r) => {
          const summary = [
            r.on ? dateWords(r.on) : 'Date unknown',
            r.odometer != null && r.unit && r.odometer.toLocaleString('en-US') + ' ' + r.unit,
          ]
            .filter(Boolean)
            .join(' · ')
          return (
            <Row
              className="serviceRecord"
              title={label(r)}
              key={r.id}
              note={
                <>
                  {summary}
                  {r.note && <span>{r.note}</span>}
                </>
              }
              onClick={open ? () => open({ record: r }) : undefined}
            />
          )
        })}
        {records.length > recent.length && (
          <button
            type="button"
            className="row"
            aria-expanded={expanded}
            onClick={() => expand(!expanded)}
          >
            <History />
            {expanded ? 'Show recent' : 'All records (' + records.length + ')'}
          </button>
        )}
        {interval && (
          <Row
            title="Oil change interval"
            note={factWords(interval)}
            origin="detail:oil_change_every"
            onClick={open ? () => edit!(interval) : undefined}
          />
        )}
        {vehicle && controls}
      </div>
    </section>
  )
}

// Preview only. Core rechecks the original reminder and writes the next target.
function nextTarget(on: string, every: string) {
  const count = Number(every.slice(1, -1)),
    unit = every.at(-1)
  if (unit === 'W' || unit === 'D') return plus(on, count * (unit === 'W' ? 7 : 1))
  const target = month(on, count * (unit === 'Y' ? 12 : 1))
  const last = plus(month(target, 1), -1)
  const same = target.slice(0, 8) + on.slice(-2)
  return same > last ? last : same
}
function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="stack smallGap">
      <h3>{title}</h3>
      <div className="card stack smallGap">{children}</div>
    </section>
  )
}
export function ServiceForm({ page }: { page: ServicePage }) {
  const d = useDevice()
  // Retain the exact revision, job list and completion choices seen when
  // this sheet opened, even after a sync replaces the underlying page.
  const [history] = useState(() => decode(serviceHistory, page.service))
  const submit = useMaintenance()
  const { record, work: initial, id: entity } = decode(serviceSheet, d.sheet)
  const pet = page.entity_type === 'animal',
    vehicle = page.entity_type === 'vehicle'
  const { pending, finish } = usePendingVisit(entity, !record)
  const [work, choose] = useState<string[]>(record ? [record.work] : initial ? [initial] : [])
  const [on, setDate] = useState(record?.on ?? '')
  const [custom, setCustom] = useState(false)
  const [reading, setReading] = useState(record?.odometer?.toString() ?? '')
  const [unit, setUnit] = useState<Unit>(record?.unit ?? (navigator.language === 'en-US' ? 'mi' : 'km'))
  const [note, setNote] = useState(record?.note ?? '')
  const [selected, select] = useState<Reminder[]>([])
  const [remove, confirm] = useState(false)
  const [more, expand] = useState(!!record || !!initial || history.options.length <= 5)
  const [problem, setProblem] = useState('')
  const warning = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => {
    if (problem) warning.current?.scrollIntoView({ block: 'nearest' })
  }, [problem])
  const jobs = [...history.options]
  if (record && !jobs.some((o) => o.id === record.work))
    jobs.unshift({ id: record.work, label: record.work_label })
  const changeDate = (day: string) => {
    if (on !== day) select([])
    setDate(day)
    setProblem('')
  }
  function changeJob(job: string) {
    const next = record ? [job] : work.includes(job) ? work.filter((w) => w !== job) : [...work, job]
    if (!next.length) select([])
    choose(next)
  }
  const trimmed = note.trim()
  function issue() {
    if (on > d.today) return 'Choose a date that has already passed.'
    if (reading && (!/^\d+$/.test(reading) || +reading > 9999999))
      return 'Use a whole odometer reading up to 9,999,999.'
    if (work.includes('other') && !trimmed) return 'Add a note about what happened.'
    if (new TextEncoder().encode(trimmed).length > 8192) return 'Shorten the note to save it.'
  }
  const error = issue()
  const candidates: Reminder[] =
    record || !work.length || !on || on > d.today ? [] : history.reminders || []
  const exact = on.length === 10
  const eligible = candidates.filter((r) => !r.earliest || r.earliest <= (exact ? on : d.today))
  const save = () => {
    const message = selected.length
      ? 'Visit saved and ' + (selected.length === 1 ? 'to-do completed' : 'to-dos completed')
      : pet
        ? 'Care saved'
        : 'Maintenance saved'
    const draft = {
      work,
      on: on || undefined,
      reading: reading ? { odometer: +reading, unit } : undefined,
      note: trimmed || undefined,
    }
    const result = submit(
      record
        ? { kind: 'correct', entity, record, draft }
        : { kind: 'log', entity, draft, complete: selected.length ? selected : undefined },
      message,
      (r) => {
        if (selected.length && r.code === 'out_of_range') {
          select([])
          setProblem(
            'Check the date and to-dos. Nothing was saved. Save again for history only or reopen to refresh the to-dos.',
          )
        } else setProblem(r.message)
      },
    )
    if (result) d.close()
  }
  if (pending) {
    const { state, service } = pending
    const summary = {
      committed: ['This visit was saved.', 'Finish'],
      refused: [
        'This visit wasn’t saved. Check the date and to-dos before saving again.',
        'Review visit',
      ],
      uncertain: ['The last save was interrupted. Retry the same visit to check it.', 'Retry visit'],
    }[state]
    const review = () => {
      choose(service.work)
      setDate(service.on ?? '')
      setReading(service.odometer?.toString() ?? '')
      if (service.unit) setUnit(service.unit)
      setNote(service.note ?? '')
      expand(true)
      select([])
      setProblem('Check the visit and select any to-dos to complete.')
    }
    return (
      <Sheet title="Check visit" label={summary[1]} submit={() => finish(pending, review)}>
        <p role="status">{summary[0]}</p>
        <p>{service.work.map((job) => jobs.find((o) => o.id === job)?.label || job).join(', ')}</p>
        {service.on && <p>{service.on}</p>}
        {service.odometer !== undefined && (
          <p>
            {service.odometer} {service.unit}
          </p>
        )}
        {service.note && <p>{service.note}</p>}
        {service.complete?.map((task) => (
          <p key={task.id}>{task.title}</p>
        ))}
      </Sheet>
    )
  }
  if (record && remove)
    return (
      <Sheet title="Remove this record?" close={() => confirm(false)} closeLabel="Cancel">
        <p>
          Only {record.work_label.toLowerCase()} will be removed. To-dos and other records will stay as
          they are.
        </p>
        <button
          className="danger solid"
          type="button"
          onClick={() => {
            if (submit({ kind: 'remove', record }, 'Record removed')) d.close()
          }}
        >
          Remove record
        </button>
      </Sheet>
    )
  return (
    <Sheet
      title={record ? 'Edit record' : pet ? 'Log care' : 'Log maintenance'}
      submit={save}
      disabled={!!error || !work.length || !(on || reading || trimmed)}
    >
      <Section
        title={
          pet
            ? 'What care did ' + page.name + ' get?'
            : 'What was done on ' + page.name.replace(/^The /, 'the ') + '?'
        }
      >
        {(more ? jobs : jobs.slice(0, 3)).map((o) => (
          <button
            className="line serviceJob"
            type="button"
            key={o.id}
            aria-pressed={work.includes(o.id)}
            onClick={() => changeJob(o.id)}
          >
            <span className="grow">{o.label}</span>
            {work.includes(o.id) ? <CheckCircle /> : <Circle />}
          </button>
        ))}
        {!more && (
          <button className="soft" type="button" onClick={() => expand(true)}>
            More kinds of work
          </button>
        )}
        {!record && (
          <small>
            {work.length > 1
              ? 'Each selection gets its own record with the details below.'
              : 'Choose everything done in the same visit.'}
          </small>
        )}
      </Section>
      <Section title="When">
        <div className="wrap">
          {[
            ['Today', d.today],
            ['Last month', month(d.today, -1).slice(0, 7)],
            ['Choose a date', 'choose'],
            ['I’m not sure', ''],
          ].map(([label, v]) => (
            <button
              className="chip"
              type="button"
              key={label}
              onClick={() => {
                setCustom(v === 'choose')
                if (v !== 'choose') changeDate(v)
              }}
            >
              {label}
            </button>
          ))}
        </div>
        {custom ? (
          <>
            <DateField
              label="Visit"
              value={on}
              birthday={false}
              change={changeDate}
              summary={dateWords(on)}
              expanded
            />
            <small>You can leave out the day or save just the year.</small>
          </>
        ) : (
          <span className="line">
            <CalendarDays />
            {on ? dateWords(on) : 'Date unknown'}
          </span>
        )}
      </Section>
      {!!eligible.length && (
        <Section title="Also mark done">
          {exact ? (
            <>
              {eligible.map((r) => {
                const checked = selected.includes(r)
                const target = checked ? nextTarget(on, r.every) : r.due
                return (
                  <Toggle
                    key={r.id}
                    label={r.title}
                    on={checked}
                    note={
                      'Every ' +
                      lengthLabel(r.every) +
                      (target
                        ? ' · ' +
                          (checked ? 'Next target ' : 'Due ') +
                          format(target, { month: 'long', day: 'numeric', year: 'numeric' })
                        : '')
                    }
                    change={(value) =>
                      select(value ? [...selected, r] : selected.filter((v) => v !== r))
                    }
                  />
                )
              })}
              <small>Selected to-dos repeat from the visit date.</small>
            </>
          ) : (
            <small>Choose an exact date to also mark a repeating to-do done.</small>
          )}
        </Section>
      )}
      <Section title="More details">
        {vehicle && (
          <>
            <Field label="Odometer" value={reading} change={setReading} />
            <Choice
              label="Unit"
              value={unit}
              options={['mi', 'km']}
              change={(v) => {
                if (v === 'mi' || v === 'km') setUnit(v)
              }}
            />
          </>
        )}
        <Field label="Note" type="textarea" value={note} change={setNote} />
        <small>{vehicle ? 'A date, reading or note is enough.' : 'A date or note is enough.'}</small>
        {record && <small>Editing or removing a record leaves to-dos unchanged.</small>}
      </Section>
      {(problem || error) && (
        <p role="status" className="danger" ref={warning}>
          {problem || error}
        </p>
      )}
      {record && (
        <button type="button" className="danger" onClick={() => confirm(true)}>
          Remove record
        </button>
      )}
    </Sheet>
  )
}
