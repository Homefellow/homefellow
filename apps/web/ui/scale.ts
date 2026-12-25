import { sampleTodo } from './todoActions'
import type { Call } from './client'
import type { Checked } from './decode'
import type { readEvent } from './contracts/records'
type ReadEvent = Checked<typeof readEvent>
import { plus, moment } from './date'
import { zone } from './riveras'

// The optional, throwaway equivalent of iOS TodayPerf.swift. Use connector
// readings including actual wall times and expanded starts for the repeats.
export function largeHousehold(call: Call, today: string, progress?: (message: string) => void) {
  const titles = [
    'Swim practice',
    'Dentist',
    'Soccer',
    'Piano',
    'Book club',
    'Parent evening',
    'Groceries',
    'Vet',
    'Haircut',
    'Dinner out',
    'Gym',
    'Work call',
    'School trip',
    'Birthday party',
    'Recital',
    'Oil change',
    'Pick-up',
    'Team meeting',
    'Ballet',
    'Library',
  ]
  const places = [
    'Riverside field',
    'Dr. Lee, 214 Alder St',
    'Lincoln Elementary',
    'Eastside Aquatic Center',
    'Clip Joint Barbers',
    undefined,
    undefined,
  ]
  const first = plus(today, -31),
    last = plus(today, 365)
  const digit = (v: number) => String(v).padStart(2, '0')
  const wall = (date: string, min: number) =>
    date + 'T' + digit(Math.floor(min / 60)) + ':' + digit(min % 60)
  const instant = (t: string) => moment(t, zone)
  for (const [c, name] of ['Family', 'Kids', 'Work', 'School'].entries()) {
    progress?.('Preparing calendar ' + (c + 1) + ' of 4…')
    const events: ReadEvent[] = []
    for (let i = 0; i < 515; i++) {
      const weekly = i >= 500,
        n = weekly ? i - 500 : i
      const date = plus(first, weekly ? n % 7 : (i * 7 + c * 3) % 396)
      const minute = weekly ? (15 + (n % 5)) * 60 : (7 + ((i * 5 + c) % 13)) * 60 + (i % 4) * 15
      const starts = wall(date, minute)
      const ends = wall(date, minute + (weekly ? 60 : 30 + (i % 4) * 30))
      const title = titles[(n + c) % titles.length]
      const event: ReadEvent = {
        source_id: 'scale-' + c + '-' + i,
        title,
        starts,
        ends,
        starts_at: instant(starts),
        ends_at: instant(ends),
        all_day: false,
        time_zone: zone,
        place: places[n % places.length],
      }
      if (weekly) {
        event.repeats = 'FREQ=WEEKLY'
        event.occurrence_starts = Array.from({ length: 57 }, (_, k) =>
          instant(wall(plus(date, k * 7), minute)),
        )
        if (n % 2 === 0) event.notes = 'Goggles and towel.'
      } else if (i % 3 === 0) event.notes = 'Bring the forms.\nLeave a few minutes early.'
      events.push(event)
    }
    const calendar = {
      key: 'scale-cal-' + c,
      name,
      colour: ['#3F8A4E', '#E07A2E', '#7A4FB0', '#2E7BE0'][c],
      account: 'Local example',
    }
    call('take_calendar_reading', {
      reading: {
        calendar,
        from: first,
        to: last,
        from_at: instant(first + 'T00:00'),
        to_at: instant(plus(last, 1) + 'T00:00'),
        permission: true,
        finished: true,
        events,
      },
    })
  }
  progress?.('Adding to-dos and family members…')
  for (const [name, picture] of [
    ['Ada', 'person-12'],
    ['Gran', 'person-30'],
  ]) {
    call('add_entity', {
      entity: { name, picture, fields: { type: 'person', role: 'adult', lives_here: true } },
    })
  }
  for (let i = 0; i < 40; i++)
    sampleTodo(call, {
      title: 'Practice to-do ' + (i + 1),
      timing: i % 4 ? { way: 'on', due: plus(today, i % 30) } : undefined,
    })
}
