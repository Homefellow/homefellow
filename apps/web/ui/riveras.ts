import { setupHousehold } from './householdActions'
import { sampleItems, sampleTick } from './listActions'
import { sampleChoreTick } from './choreActions'
import { sampleEvent } from './eventActions'
import { sampleTodo } from './todoActions'
import type { Checked } from './decode'
import type { kindFields } from './contracts/records'
import { seedAddresses } from './addressSeed'
import { seedCalendars } from './examples'
// Based on apps/ios/Core/Preview/RiverasSeed.swift. All rows use real commands.
import { open, type Call } from './client'
import { plus } from './date'
import { seedPhotos, sampleLikes } from './photoSeed'
export const zone = 'America/Chicago'
type SeedExtras = (call: Call, today: string, progress?: (message: string) => void) => void

// In the gallery many actions happen at the same fixed instant. Keep the
// actual core sort order reproducible by spacing the fictional edits apart.
// Device keys and row IDs still use fresh cryptographic randomness.
export async function prepareRiveras(
  module: WebAssembly.Module,
  at: number,
  day: string,
  progress?: (stage: string) => void,
  extras?: SeedExtras,
) {
  let instant = at - 60000
  const core = await open(undefined, module, () => instant)
  riveras(
    (op, ...input) => {
      instant = Math.min(at, instant + 250)
      return core.call(op, ...input)
    },
    day,
    progress,
    extras,
  )
  instant = at
  return core
}
export function riveras(
  call: Call,
  day: string,
  progress?: (stage: string) => void,
  extras?: SeedExtras,
) {
  const date = (n: number) => plus(day, n)
  progress?.('Making the Riveras’ household…')
  const sam = call('start', {
    name: 'Sam',
    label: 'Sam’s phone',
    household: 'The Riveras',
    zone,
    week: 'sunday',
  }).person
  call('change_entity', {
    entity: sam,
    change: { picture: 'person-04', fields: { type: 'person', role: 'adult', lives_here: true } },
  })
  const add = (name: string, fields: Checked<typeof kindFields>, picture?: string) =>
    call('add_entity', { entity: { name, fields, picture } }).id
  const person = (name: string, role: string, birthday: string, picture?: string) =>
    add(name, { type: 'person', role, birthday, lives_here: true }, picture)
  const jo = person('Jo', 'adult', '--09-14', 'person-07')
  const eli = person('Eli', 'child', '2018-05-09', 'person-01')
  const nora = person('Nora', 'child', '--' + date(5).slice(5))
  const biscuit = add(
    'Biscuit',
    { type: 'animal', kind: 'dog', breed: 'Cocker spaniel', born: '2022-06' },
    'animal-01',
  )
  const honda = add(
    'The Honda',
    // As in the native seed, the renewal is three days late. Use the
    // registration rule so changing the date moves that very same task.
    {
      type: 'vehicle',
      kind: 'car',
      make: 'Honda',
      model: 'CR-V',
      year: 2019,
      registration_expires: date(11),
    },
    'thing-vehicle-suv',
  )
  const paws = add('Paws & Claws', { type: 'provider', does: 'vet', phone: '(312) 555-0142' })
  const furnace = add('The furnace', {
    type: 'appliance',
    kind: 'furnace',
    make: 'Carrier',
    location: 'basement',
  })
  for (const [i, entity] of [sam, jo, eli, nora, biscuit].entries())
    call('set_colour', { entity, colour: ['teal', 'violet', 'orange', 'blue', 'rose'][i] })
  for (const job of ['vet', 'groomer']) call('add_use', { entity: biscuit, provider: paws, job })
  call('set_detail', { entity: biscuit, key: 'microchip', value: '985112003456789' })
  call('set_detail', { entity: furnace, key: 'filter_size', value: '16 × 25 × 1' })
  call('add_note', {
    entity: biscuit,
    on: date(-51),
    text: 'Groomed. Asked for a shorter cut next time.',
  })
  call('add_note', { entity: honda, on: date(-16), text: 'Oil changed and tires rotated.' })
  const groom = sampleTodo(call, {
    title: 'Take Biscuit to the groomer',
    about: [biscuit, paws],
    timing: { way: 'repeats', every: 'P8W' },
    last_done: date(-51),
    shows_before: 'P1W',
  }).todo
  sampleTodo(call, {
    title: 'Book Biscuit’s grooming',
    who: jo,
    about: [biscuit],
    timing: { way: 'before_todo', todo: groom, days_before: 7 },
  })
  sampleTodo(call, { title: 'Buy stamps' })
  sampleTodo(call, {
    title: 'Pack Eli’s swim bag',
    who: sam,
    about: [eli],
    timing: { way: 'on', due: day },
  })
  sampleTodo(call, {
    title: 'Change the furnace filter',
    about: [furnace],
    timing: { way: 'repeats', every: 'P3M', first_due: date(9) },
  })
  const event = (
    title: string,
    n: number,
    hours: string,
    who: string[],
    place?: string,
    repeats?: string,
  ) => {
    const [start, end] = hours.split('-')
    return sampleEvent(call, {
      title,
      starts: date(n) + (start ? 'T' + start : ''),
      ends: end ? date(n) + 'T' + end : date(n + 1),
      all_day: !start,
      time_zone: zone,
      for: who,
      place,
      repeats,
    }).event
  }
  setupHousehold(call, { people_list: 'complete', animals_list: 'complete', vehicles_list: 'complete' })
  progress?.('Adding a week of plans…')
  seedCalendars(call, day, zone, {
    Dentist: [eli],
    Piano: [eli],
    Soccer: [nora],
    'Parent-teacher evening': [jo, sam],
    'School holiday': [eli, nora],
    'Dinner with Gran': [jo],
  })
  event('Biscuit’s grooming', 1, '10:00-11:00', [biscuit], 'Paws & Claws')
  const trip = event('Eli’s field trip', 3, '09:00-15:00', [eli], 'Science Museum')
  sampleTodo(call, {
    title: 'Pack a lunch for Eli',
    about: [eli],
    timing: { way: 'before_event', event: trip, days_before: 1 },
  })
  for (const app of ['lists', 'chores', 'contacts', 'photos'] as const)
    call('set_household_app', { app, enabled: true })
  // Match the release ListsSeed. Completed staples populate the regulars.
  sampleItems(call, { texts: ['Bread', 'Eggs', 'Yogurt', 'Butter'] })
  for (const item of call('list').list.to_get) sampleTick(call, item.id)
  sampleItems(call, {
    texts: ['Milk', 'Bananas', 'Pie crust', 'Pumpkin purée', 'Whipped cream', 'Dog food', 'Coffee'],
  })
  // A multi-item entry uses the item ID as its stable tie-breaker. Custom
  // lists get fresh IDs on each reset, so enter those in a known order.
  function fill(list: string, texts: string[]) {
    for (const text of texts.reverse()) sampleItems(call, { list, text })
  }
  const costco = call('add_list', { name: 'Costco', icon: 'box' }).id
  fill(costco, ['Coffee beans', 'AA batteries', 'Paper towels'])
  const lake = call('add_list', { name: 'Packing for the lake', icon: 'bag' }).id
  fill(lake, ['Life jackets', 'Sunscreen', 'Swimsuits', 'Bug spray', 'Flashlight'])
  const gift = call('add_list', { name: 'Birthday gifts', icon: 'gift' }).id
  call('set_private', { table: 'list', row: gift, private: true })
  fill(gift, ['Bicycle', 'Nora’s art supplies'])
  const chore = (title: string, icon: string, stars: number, for_whom: string[]) =>
    call('add_chore', { chore: { title, icon, stars, days: 127, for_whom } }).id
  const bed = chore('Make the bed', 'bed', 1, [eli, nora])
  chore('Feed Biscuit', 'bowl', 2, [eli])
  chore('Set the table', 'table', 1, [nora])
  for (let n = 1; n <= 12; n++) {
    for (const child of n <= 8 ? [eli, nora] : [eli]) sampleChoreTick(call, bed, child, date(-n))
  }
  call('add_reward', { reward: { title: 'Movie night', stars: 15, child: eli } })
  call('add_reward', { reward: { title: 'Ice cream', stars: 10, child: nora } })
  call('add_reward', { reward: { title: 'A day at the lake', stars: 40 } })
  const year = day.slice(0, 4)
  seedAddresses(call, year)
  seedPhotos(call, year, date)
  extras?.(call, day, progress)
  // Include Sam's edits and the optional large calendar readings in the
  // first sealed copy, as if the other phones joined an established home.
  // New devices can load the copy instead of replaying every entry.
  progress?.('Linking four local devices…')
  const sync = (writer: number, after_edit = false) => {
    if (call('sync', { after_edit }, writer).stopped.length)
      throw Error('The local copies couldn’t finish syncing. Try opening the Riveras again.')
  }
  sync(0, true)
  call('pair', { name: 'Jo’s phone', person: jo, adult: true })
  const screen = call('pair', { name: 'Kitchen', shared: true }).device
  call('set_device_settings', { device: screen, change: { name: 'Kitchen', events_edit: 'code' } })
  call('set_screen_code', { device: screen, code: '2468' })
  call('pair', { name: 'Eli’s phone', person: eli, adult: false })
  progress?.('Syncing the local copies…')
  // The protocol can also join without an attached copy. Allow that
  // device to catch up before Jo makes her own changes.
  if (!call('photo_collections', { kind: 'holiday_card' }, 1).collections.length) sync(0)
  sampleItems(call, { texts: ['Cheddar', 'Apples'] }, 1)
  sampleLikes(call)
  sync(1)
}
