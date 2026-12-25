// Fictional preview contacts, based on apps/ios/Core/Preview/ContactsFixtures.swift.
import { sampleCard, sampleContact } from './contactActions'
import type { Call } from './client'
import type { Checked } from './decode'
import type { newContact } from './contracts/records'
export function seedAddresses(call: Call, year: string) {
  const last = String(+year - 1)
  const cards = ['holiday_cards']
  const addresses: [Checked<typeof newContact>, string?, string?, boolean?][] = [
    [
      {
        label: 'The Miller Family',
        greeting: 'Alex & Priya',
        members: 'Alex, Priya, Leo, Maya',
        street1: '12 Oak St',
        city: 'Springfield',
        postal_code: '62704',
        phone: '(555) 010-2231',
        email: 'alex.miller@example.com',
        verified_on: last + '-11-20',
        tags: ['family', ...cards],
      },
      '11-25',
      undefined,
      true,
    ],
    [
      {
        label: 'Aunt Sarah',
        greeting: 'Sarah',
        street1: '400 Lake Shore Dr',
        street2: 'Unit 9',
        city: 'Chicago',
        postal_code: '60611',
        email: 'sarah.r@example.com',
        notes: 'Prefers a call on Sundays.',
        tags: ['family', ...cards],
      },
      undefined,
      '11-22',
      true,
    ],
    [
      {
        label: 'The Okafors',
        greeting: 'Chidi & Ada',
        members: 'Chidi, Ada, Kemi',
        street1: '77 Elm Ave',
        street2: 'Apt 2B',
        city: 'Evanston',
        postal_code: '60201',
        tags: [...cards, 'neighbors'],
      },
    ],
    [
      {
        label: 'Grandma Rose',
        greeting: 'Grandma',
        street1: '9 Willow Ln',
        city: 'Peoria',
        postal_code: '61602',
        phone: '(555) 010-4417',
        verified_on: year + '-10-03',
        tags: ['family', ...cards],
      },
      '11-26',
      '11-27',
      true,
    ],
    [{ label: 'The Nguyens', greeting: 'Linh & Tom', city: 'Springfield', tags: ['neighbors'] }],
    [
      {
        label: 'The Patels',
        greeting: 'Dev & Anika',
        members: 'Dev, Anika, Ravi',
        street1: '210 Maple Ct',
        city: 'Naperville',
        postal_code: '60540',
        email: 'patels@example.com',
        tags: ['friends', ...cards],
      },
      '11-25',
      '11-28',
    ],
    [
      {
        label: 'Coach Dana',
        street1: '5 Field House Rd',
        city: 'Springfield',
        postal_code: '62702',
        phone: '(555) 010-9083',
        tags: ['soccer'],
      },
    ],
  ]
  for (const [entry, sent, received, history] of addresses) {
    const contact = sampleContact(call, { region: 'IL', ...entry })
    if (entry.label !== 'Coach Dana')
      sampleCard(call, {
        contact,
        year,
        include: true,
        sent_on: sent && year + '-' + sent,
        received_on: received && year + '-' + received,
      })
    if (history)
      sampleCard(call, {
        contact,
        year: last,
        include: true,
        sent_on: last + '-12-02',
        received_on: sent && last + '-12-12',
      })
  }
}
