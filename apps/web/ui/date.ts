// Match setup on Apple platforms. Recent Intl.Locale implementations
// expose the first ISO weekday via a method, earlier ones via a getter.
export function localWeekStart() {
  type WeekLocale = Intl.Locale & {
    getWeekInfo?(): { firstDay: number }
    weekInfo?: { firstDay: number }
  }
  const here = new Intl.Locale(Intl.DateTimeFormat().resolvedOptions().locale) as WeekLocale
  const first = (here.getWeekInfo?.() ?? here.weekInfo)?.firstDay
  if (first != null) return first === 7 ? 'sunday' : 'monday'
  return ['US', 'CA'].includes(here.maximize().region ?? '') ? 'sunday' : 'monday'
}

export function inZone(zone: string, now = new Date()) {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat('en-US', {
      timeZone: zone,
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hourCycle: 'h23',
    })
      .formatToParts(now)
      .map((p) => [p.type, p.value]),
  )
  return parts.year + '-' + parts.month + '-' + parts.day + 'T' + parts.hour + ':' + parts.minute
}
export function moment(wall: string, zone: string) {
  const d = Date.parse(wall + 'Z')
  const offset = (at: number) => Date.parse(inZone(zone, new Date(at)) + 'Z') - at
  return new Date(d - offset(d - offset(d))).toISOString()
}
export const dayDate = (day: string) => new Date(day.slice(0, 10) + 'T12:00Z')
export const iso = (d: Date) => d.toISOString().slice(0, 10)
export function plus(day: string, n: number) {
  const d = dayDate(day)
  d.setUTCDate(d.getUTCDate() + n)
  return iso(d)
}
export function month(day: string, n: number) {
  const d = dayDate(day)
  d.setUTCMonth(d.getUTCMonth() + n, 1)
  return iso(d)
}
export function week(day: string, monday = false) {
  return plus(day, -((dayDate(day).getUTCDay() + (monday ? 6 : 0)) % 7))
}
export function format(
  day: string,
  options: Intl.DateTimeFormatOptions = { month: 'long', day: 'numeric' },
) {
  return dayDate(day).toLocaleDateString('en-US', { ...options, timeZone: 'UTC' })
}
export function time(wall: string) {
  const [h, m] = wall.slice(-5).split(':')
  return (+h % 12 || 12) + (m === '00' ? '' : ':' + m) + (+h >= 12 ? ' pm' : ' am')
}
export function dayName(day: string, today: string) {
  return day === today
    ? 'Today'
    : day === plus(today, 1)
      ? 'Tomorrow'
      : day === plus(today, -1)
        ? 'Yesterday'
        : format(day, { weekday: 'short', day: 'numeric', month: 'short' })
}

export function householdStamp(
  { household, today }: { household: { time_zone: string }; today: string },
  value: string,
) {
  const wall = inZone(household.time_zone, new Date(value))
  return dayName(wall.slice(0, 10), today) + ' · ' + time(wall)
}
