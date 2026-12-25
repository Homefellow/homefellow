import { sampleEvent } from './eventActions'
import { sampleTodo } from './todoActions'
import type { Call } from './client'
import { plus } from './date'
import { zone } from './riveras'

// Counterpart of the iOS AskUntaggedSeed walk-through. Names in these
// titles are ordinary calendar text, with no attendees linked to them.
// Only a disposable deep link requests this extension to the Riveras.
export function untaggedCalendar(call: Call, today: string, progress?: (stage: string) => void) {
  progress?.('Adding the sample calendar…')
  const day = (n: number) => plus(today, n)
  const provider = (name: string, does: string, phone?: string) =>
    call('add_entity', { entity: { name, fields: { type: 'provider', does, phone } } }).id
  const dentist = provider('Bright Smiles Pediatric Dentistry', 'dentist', '555-0119')
  const doctor = provider('Lakeside Pediatrics', 'doctor')
  const yard = provider('Greenline Yard Co', 'landscaping')
  call('add_other_name', { entity: yard, name: 'Greenline' })
  const children = call('home_lists').lists.people.filter((person) => person.kind === 'child')
  for (const child of children) {
    call('add_use', { entity: child.id, provider: dentist, job: 'dentist' })
    call('add_use', { entity: child.id, provider: doctor, job: 'doctor' })
  }
  call('add_use', { provider: yard, job: 'landscaping' })
  const mango = call('add_entity', {
    entity: { name: 'Mango', fields: { type: 'animal', kind: 'cat' } },
  }).id
  const vet = provider('Dr Okafor', 'vet', '555-0188')
  call('add_use', { entity: mango, provider: vet, job: 'vet' })
  call('add_note', { entity: vet, on: day(-50), text: 'Bring the carrier.' })
  const timed = (title: string, days: number, start: string, end: string, place?: string) =>
    sampleEvent(call, {
      title,
      starts: day(days) + 'T' + start,
      ends: day(days) + 'T' + end,
      all_day: false,
      time_zone: zone,
      place,
    }).event
  const allDay = (title: string, start: number, end: number) =>
    sampleEvent(call, { title, starts: day(start), ends: day(end), all_day: true, time_zone: zone })
  timed('Book fair', 1, '15:00', '17:00', 'Lincoln Elementary')
  timed('Greenline leaf cleanup', 2, '08:00', '10:00')
  timed('Biscuit vet checkup', 7, '09:30', '10:00', 'Paws & Claws')
  const cleaning = timed('Nora dentist cleaning', 9, '15:30', '16:30', 'Bright Smiles, 410 Elm St')
  call('set_event_note', { event: cleaning, note: 'Bring insurance card. Ask about sealants.' })
  timed('Jo work dinner', 10, '21:30', '23:00')
  allDay('No school', 11, 12)
  const party = timed("Nora's sleepover party", 12, '18:00', '21:00')
  timed('Eli checkup Dr LeeLakeside Pediatrics', 15, '10:00', '10:30')
  allDay('Grandma visiting', 18, 20)
  timed('Piano recital NoraEli', 19, '14:00', '15:30')
  const before = (title: string, n: number) =>
    sampleTodo(call, { title, timing: { way: 'before_event', event: party, days_before: n } })
  before("Buy Nora's present", 1)
  before('Order the cake', 2)
  sampleTodo(call, { title: 'Pay Greenline', timing: { way: 'on', due: day(6) } })
  sampleTodo(call, { title: 'Call Bright Smiles about sealants' })
}
