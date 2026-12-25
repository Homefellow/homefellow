import { useRef, useLayoutEffect, useState } from 'react'
import { House } from 'lucide-react'
import { Face, colour } from './faces'
import { Row } from './tableRows'
import { dayDate, format, plus, time } from './date'
import type { Member } from './setupMembers'
import type { Reply } from './contracts'

// The example is an illustration, just as in CalendarPreview and ExampleWeek
// on Apple platforms. Only the calendar chooser below can save events.
type Person = Reply<'home_lists'>['lists']['people'][number]
export type WeekMember = Member | (Person & { group: Person['kind'] })

type Plan = [string, number, string]
type Props = { members: WeekMember[]; today: string }
const dateFor = (today: string, target: number, includeToday = false) => {
  const delta = (target - dayDate(today).getUTCDay() + 7) % 7
  return plus(today, delta || (includeToday ? 0 : 7))
}
function PhoneExample({ members, today }: Props) {
  const grown = members.filter((m) => m.group === 'adult')
  const children = members.filter((m) => m.group === 'child')
  const pet = members.find((m) => m.group === 'animal')
  const sample: {
    day: string
    at: string
    title: string
    who: WeekMember[]
    colour: string
    place?: string
  }[] = []
  function event(plan: Plan, who: WeekMember[], colour: string, place?: string) {
    const [title, weekday, at] = plan
    if (sample.length < 2) sample.push({ title, at, day: dateFor(today, weekday), who, colour, place })
  }
  if (children[0]) event(['Football', 4, '4:30 pm'], [children[0]], '#34A853', 'Ridgeway Park')
  if (children[1]) event(['Swimming lesson', 6, '10 am'], [children[1]], '#E8833A')
  if (pet) event([pet.name + ' to the vet', 5, '11 am'], [pet], '#7A5AE0')
  if (grown[0]) event(['Dentist', 2, '9 am'], [grown[0]], '#3478F6')
  if (grown[1]) event(["Parents' evening", 3, '7 pm'], grown.slice(0, 2), '#E8833A', 'School')
  if (grown[0]) event(['Book club', 4, '7 pm'], [grown[0]], '#E8833A', 'The library')
  return (
    <div className="card stack weekSample">
      {sample
        .sort((a, b) => a.day.localeCompare(b.day))
        .map((e) => (
          <div key={e.title}>
            <h3>{format(e.day, { weekday: 'long' })}</h3>
            <Row
              title={e.title}
              icon={
                <span className="eventTime" style={{ borderColor: e.colour }}>
                  {e.at}
                </span>
              }
              note={
                <span className="wrap samplePeople">
                  {e.who.map((p, i) => (
                    <span className="line" key={i}>
                      <Face who={p} size={23} ring={false} />
                      {p.name}
                    </span>
                  ))}
                  {e.place && <span>· {e.place}</span>}
                </span>
              }
            />
          </div>
        ))}
      <small>An example, with your family's faces.</small>
    </div>
  )
}

const grownPlans: Plan[][] = [
  [
    ['Dentist', 2, '9 am'],
    ['Book club', 4, '7 pm'],
  ],
  [
    ['Yoga', 6, '9 am'],
    ['Haircut', 3, '5:30 pm'],
  ],
  [['Run club', 0, '8 am']],
]
const childPlans: Plan[][] = [
  [
    ['Football', 4, '4:30 pm'],
    ['Piano', 1, '4 pm'],
    ['Art club', 3, '3:30 pm'],
  ],
  [
    ['Swimming', 6, '10 am'],
    ['Sleepover', 5, '6 pm'],
  ],
  [['Dance', 2, '5 pm']],
]
function DesktopExample({ members, today, name }: Props & { name?: string }) {
  const card = useRef<HTMLDivElement>(null)
  const [count, fit] = useState(5)
  useLayoutEffect(() => {
    const el = card.current!
    const update = () => fit(Math.max(2, Math.min(5, Math.floor((el.clientWidth - 32) / 100))))
    update()
    const observer = new ResizeObserver(update)
    observer.observe(el)
    return () => observer.disconnect()
  }, [])
  const people = [
    ...members.filter((m) => m.group === 'adult'),
    ...members.filter((m) => m.group === 'child'),
  ].slice(0, count - 1)
  const pet = members.find((m) => m.group === 'animal')
  const together: Plan[] = [
    ['Pizza night', 5, '6:30 pm'],
    pet ? [pet.name + ': vet', 3, '3 pm'] : ['Sunday lunch', 0, '1 pm'],
  ]
  let adults = 0,
    children = 0
  const plans = people.map((m) =>
    m.group === 'child'
      ? childPlans[children++ % childPlans.length]
      : grownPlans[adults++ % grownPlans.length],
  )
  return (
    <div className="card stack weekColumns" ref={card}>
      <h2>{name ? name + (/s$/i.test(name) ? '’' : '’s') + ' week' : 'Your week'}</h2>
      <div className="line">
        {[...plans, together].map((pool, i) => {
          const person = people[i]
          const events = pool
            .map(([title, target, at]) => ({ title, day: dateFor(today, target, true), at }))
            .sort((a, b) => a.day.localeCompare(b.day))
          return (
            <div className="stack smallGap" key={i} style={person ? colour(person.colour) : undefined}>
              {person ? (
                <Face who={person} size={44} />
              ) : (
                <span className="everyone">
                  <House />
                </span>
              )}
              <strong>{person?.name ?? 'Everyone'}</strong>
              {events.map((e) => (
                <div className="examplePlan" key={e.title}>
                  <b>{e.title}</b>
                  <small>
                    {format(e.day, { weekday: 'short' })} {e.at}
                  </small>
                </div>
              ))}
            </div>
          )
        })}
      </div>
    </div>
  )
}
export function WeekExample({ mac, name, ...props }: Props & { mac: boolean; name?: string }) {
  return (
    <section className="stack smallGap" aria-label="An example week, with your family’s names">
      {mac ? <DesktopExample name={name} {...props} /> : <PhoneExample {...props} />}
      {mac && <small>An example, with your family's faces.</small>}
    </section>
  )
}

/** The calendar chooser previews exactly what the local connector will share.
 * Busy-only previews have already gone through the same title projection as review. */
export function ChosenWeek({
  people,
  events,
  town,
}: {
  people: Person[]
  events: { source_id: string; title: string; starts: string; who?: Member | Person }[]
  town?: React.ReactNode
}) {
  return (
    <section className="card stack weekColumns chosenWeek" aria-label="Calendar preview">
      <header className="wrap">
        <h2 className="grow">The next seven days</h2>
        {town}
      </header>
      <div className="line weekPeople" tabIndex={0} role="group" aria-label="Example calendar by person">
        {[...people, undefined].map((person) => {
          const plans = events.filter((e) =>
            person ? e.who && 'id' in e.who && e.who.id === person.id : !e.who,
          )
          return (
            <div
              key={person?.id || 'all'}
              className="stack smallGap"
              style={person ? colour(person.colour) : undefined}
            >
              {person ? (
                <Face who={person} size={36} />
              ) : (
                <span className="everyone">
                  <House />
                </span>
              )}
              <strong>{person?.name || 'Everyone'}</strong>
              {plans.map((e) => (
                <div key={e.source_id} className="examplePlan">
                  <b>{e.title}</b>
                  <small>
                    {format(e.starts, { weekday: 'short' })} {time(e.starts)}
                  </small>
                </div>
              ))}
              {!plans.length && <div className="weekOpen">No events</div>}
            </div>
          )
        })}
      </div>
      {town && (
        <small>
          Choose a sample town to show fictional weather. It’s saved separately from your calendars.
        </small>
      )}
    </section>
  )
}
