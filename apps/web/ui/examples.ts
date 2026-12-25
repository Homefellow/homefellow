import { plus, moment } from './date'
import type { Call } from './client'
import type { Args, Reply } from './contracts'

type SampleEvent = [
  title: string,
  offset: number,
  hours?: string,
  place?: string,
  weekly?: boolean,
  notes?: string,
]
const family: SampleEvent[] = [
  ['Dentist', 0, '09:00-10:00', 'Dr. Lee', false, 'Bring the retainer case.'],
  ['Dinner with Gran', 4, '18:30-20:30'],
  ['Parent-teacher evening', 2, '18:00-19:00', 'Lincoln Elementary'],
]
const kids: SampleEvent[] = [
  ['Soccer', 0, '17:00-18:00', 'Riverside field', true],
  ['School holiday', 3],
  ['Piano', 3, '16:30-17:15'],
]
const examples: Record<string, [string, string, SampleEvent[]]> = {
  'seed-family': ['Family', '#3F8A4E', family],
  'seed-kids': ['Kids', '#E07A2E', kids],
  'sample-family': [
    'Family',
    '#3F8A4E',
    [
      ['Dentist', 1, '09:00-10:00'],
      ['Book club', 2, '19:00-20:00'],
    ],
  ],
  'sample-work': ['Work', '#7D5DB3', [['Team meeting', 1, '13:00-14:00']]],
}
// Use the same connector boundary as a phone. No OS calendars or credentials are involved.
export function reading(key: string, day: string, zone: string) {
  const [name, colour, rows] = examples[key]
  const from = plus(day, -7),
    to = plus(day, 60)
  const instant = (wall: string) => moment(wall + (wall.length === 10 ? 'T00:00' : ''), zone)
  return {
    calendar: { key, name, colour, account: 'Local example' },
    from,
    to,
    from_at: instant(from),
    to_at: instant(plus(to, 1)),
    permission: true,
    finished: true,
    events: rows.map(([title, n, hours, place, weekly, notes], i) => {
      const date = plus(day, n)
      const [start, end] = hours?.split('-') ?? []
      const starts = hours ? date + 'T' + start : date,
        ends = hours ? date + 'T' + end : plus(date, 1)
      return {
        source_id: key + '-' + i,
        title,
        starts,
        ends,
        place,
        notes,
        all_day: !hours,
        time_zone: zone,
        starts_at: instant(starts),
        ends_at: instant(ends),
        repeats: weekly ? 'FREQ=WEEKLY' : undefined,
        occurrence_starts: weekly
          ? Array.from({ length: 9 }, (_, j) => instant(plus(date, 7 * j) + 'T' + start))
          : undefined,
      }
    }),
  }
}
export function seedCalendars(
  call: Call,
  day: string,
  zone: string,
  participants: Record<string, string[]>,
) {
  for (const key of ['seed-family', 'seed-kids'])
    call('take_calendar_reading', { reading: reading(key, day, zone) })
  const { events } = call('events')
  for (const e of events)
    if (e.title && Object.hasOwn(participants, e.title))
      call('set_event_whom', { event: e.id, for: participants[e.title] })
}

export type Calendar = Reply<'calendars'>['calendars'][number]

export function calendarOptions(calendars: Calendar[]) {
  const options: [string, string][] = [
    ['sample-family', 'Family'],
    ['sample-work', 'Work'],
  ]
  return options.filter(
    ([k]) => !calendars.some((c) => c.key === k || c.key === k.replace('sample', 'seed')),
  )
}

// The two Family examples share a display name. The release seed has its
// own source ids and dates. Linking it must keep that schedule when the
// receiving device later becomes the sender. Only inspect this copy.
export function linkedExample(events: Reply<'events'>['events'], calendar: string, localKey: string) {
  if (
    localKey === 'sample-family' &&
    events.some((e) =>
      e.sources.some((s) => s.calendar === calendar && s.source_id.startsWith('seed-family-')),
    )
  )
    return 'seed-family'
  return localKey
}

export function matchExamples(
  read: (
    op: 'likely_calendar_matches',
    args: Args<'likely_calendar_matches'>,
  ) => Reply<'likely_calendar_matches'>,
  options: ReturnType<typeof reading>[],
) {
  const local = options.map(({ calendar: { key, name, account } }) => ({ key, name, account }))
  return read('likely_calendar_matches', { local }).matches
}
