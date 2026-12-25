import * as d from '../decode'

// Older drafts have no draftId. The setup feature gives missing keys to
// people in display order, retaining the original adult as the owner.
export const draftMember = d.shape({
  draftId: d.optional(d.nonempty),
  group: d.oneOf('adult', 'child', 'animal'),
  name: d.nonempty,
  colour: d.nonempty,
  kind: d.optional(d.text),
  type: d.optional(d.oneOf('animal', 'person')),
  picture: d.optional(d.nullable(d.text)),
  draftPhoto: d.optional(
    d.refine(
      d.text,
      (v) => v.length <= 1400000 && /^data:image\/jpeg;base64,\/9j\/[a-zA-Z0-9+/]+={0,2}$/.test(v),
    ),
  ),
})
export const calendarSharing = d.oneOf('everything', 'busy_only', 'off', 'linked')
const calendars = d.optional(d.dictionary(calendarSharing))
const plan = d.optional(
  d.shape({ owners: d.optional(d.dictionary(d.text)), target: d.optional(d.text) }),
)
const week = ['week', 'calendars', 'review', 'invite']
export const setupDraft = d.refine(
  d.shape({
    step: d.oneOf('welcome', 'meet', 'join', 'joinFrame', 'recover', ...week),
    name: d.text,
    members: d.arrayOf(draftMember),
    text: d.text,
    noPets: d.flag,
    adding: d.oneOf('', 'adult', 'child', 'animal'),
    calendars,
    plan,
  }),
  (v) => {
    const ids = v.members.flatMap((person) => (person.draftId ? [person.draftId] : []))
    return (
      new Set(ids).size === ids.length &&
      (!week.includes(v.step) ||
        (!!v.name.trim() && v.members.some((person) => person.group === 'adult')))
    )
  },
)
export const joinDraft = d.shape({
  step: d.oneOf('waiting', 'which', 'name', 'hi', 'week', 'calendars', 'review'),
  text: d.optional(d.text),
  matched: d.optional(d.flag),
  picture: d.optional(d.flag),
  fromBackup: d.optional(d.flag),
  via: d.optional(d.oneOf('nearby', 'mailbox')),
  calendars,
  plan,
})

const words = d.arrayOf(d.text)
const area = d.shape({
  paused: d.optional(d.flag),
  choices: d.optional(d.dictionary(d.oneOf('later', 'hidden'))),
  saved: d.optional(words),
})
const frame = d.shape({
  enabled: d.optional(d.flag),
  source: d.optional(d.text),
  sourceTitle: d.optional(d.text),
  seconds: d.optional(d.oneOf('30', '60', '180', '300')),
  shuffle: d.optional(d.flag),
  local: d.optional(words),
})
const checks = new Map<string, d.Check<unknown>>([
  ['active', d.oneOf('new', 'riveras')],
  ['framePhotos', frame],
  ['morning', d.refine(d.text, (s) => /^([01]\d|2[0-3]):[0-5]\d$/.test(s))],
  ['alertMode', d.oneOf('preview', 'tab', 'browser')],
  ['devicesSeen', words],
  ['setupDay', d.fullDate],
  ['voice', d.oneOf('slt', 'rms')],
  ['voice.read', d.oneOf('off', 'voice', 'always')],
  ['askThinking', d.oneOf('off', 'short', 'full')],
])

// Local presentation preferences are optional and scoped by slot and device.
// Reject an invalid value without replacing the persisted copy.
export function preference<T>(key: string, value: unknown, fallback: T, check?: d.Check<T>): T {
  if (check) return check(value) ? value : fallback
  const name = key.slice(key.lastIndexOf(':') + 1)
  const guard = name.startsWith('household.')
    ? area
    : name.endsWith('HiddenUntil')
      ? d.fullDate
      : checks.get(name)
  const valid = guard
    ? guard(value)
    : Array.isArray(fallback)
      ? words(value)
      : typeof fallback === 'number'
        ? d.integer(value)
        : typeof fallback === 'string'
          ? d.text(value)
          : typeof fallback === 'boolean' && d.flag(value)
  // The generic preference API predates the individual feature types.
  return valid ? (value as T) : fallback
}
