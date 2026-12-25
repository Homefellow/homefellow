import { undoEntries } from './undoActions'
import type {
  chore,
  goal as reward,
  choreToday,
  childChores,
  choresDay,
  tick,
} from './contracts/records'
import type { Checked } from './decode'
import type { DeviceState } from './deviceContext'
import { time, inZone } from './date'
import { draftChanges } from './changes'
import type { Args, Call } from './contracts'
import type { Refusal } from './core'
import type { Layer } from './sheets'

export type GoalRow = Checked<typeof reward>
export type Job = Checked<typeof chore>
export type Daily = Checked<typeof choreToday>
export type Child = Checked<typeof childChores>
export type Chart = Checked<typeof choresDay>

const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
export const dayNames = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
export function frequency(days: number) {
  const day = dayNames.find((_, i) => days === 1 << i)
  if (day) return day + 's'
  return days === 127
    ? 'Every day'
    : days === 31
      ? 'Weekdays'
      : days === 96
        ? 'Weekends'
        : weekdays.filter((_, i) => days & (1 << i)).join(', ')
}
export function today(d: DeviceState): Chart {
  return d.read('chores', { on: d.today }).chores
}
export function jobFor(d: DeviceState, id: string) {
  return today(d).chores.find((job: Job) => job.id === id)
}
export function goalFor(d: DeviceState, child?: string | null) {
  const chart = today(d)
  return child ? chart.children.find((p: Child) => p.child === child)?.goal : chart.family
}
export function reachedText(goal: GoalRow, name?: string) {
  return name
    ? name + ' reached ' + goal.title.slice(0, 1).toLowerCase() + goal.title.slice(1)
    : goal.title + ', together'
}
export function progressText(goal: GoalRow) {
  return goal.reached
    ? 'Reached. A grown-up marks it given.'
    : goal.have + ' of ' + goal.stars + ' stars. ' + (goal.stars - goal.have) + ' more to go.'
}
export const changedChore = 'This chore changed. Check the chart before editing again.'
export const changedReward = 'This reward changed. Check Saving for before editing again.'
export function removeChore(d: DeviceState, job: Job) {
  const current = jobFor(d, job.id)
  if (job.edit_revision !== current?.edit_revision) return d.alert(changedChore)
  return d.write(
    'remove_chore',
    { chore: job.id, revision: job.edit_revision },
    'Chore removed. The stars it earned stay.',
  )
}
export function sameReward(goal: GoalRow, current?: GoalRow | null) {
  return current?.reward === goal.reward && current.edit_revision === goal.edit_revision
}
export function removeReward(d: DeviceState, goal: GoalRow) {
  if (!sameReward(goal, goalFor(d, goal.child))) return d.alert(changedReward)
  return d.write(
    'remove_reward',
    { reward: goal.reward, revision: goal.edit_revision },
    'Reward removed',
  )
}
export const screenUndoWindow = 5000

// A tick can be replaced during sync. Identify the actual log entry, even when
// two offline devices completed the same child's chore for the same day.
export function undoRecentChore(d: DeviceState, entry: string) {
  const until = d.recentChores.get(entry)
  if (until === undefined) return false
  d.recentChores.delete(entry)
  if (performance.now() >= until || !d.settings.chores || !d.appAccess.has('chores')) return false
  const here = today(d).children.some((p: Child) => p.chores.some((c: Daily) => c.done?.entry === entry))
  if (!here) return false
  if (undoEntries(d, entry)) d.alert('Undone')
  return true
}
export function choreTap(d: DeviceState, c: Daily, child: string) {
  const isChild = d.status.role === 'child'
  if (c.done) {
    if (isChild) return d.alert('A grown-up can take back a star.')
    if (d.shared && undoRecentChore(d, c.done.entry)) return
    if (d.shared && d.status.role === 'grown_up') {
      if (d.write('take_back_star', { tick: c.done.id, entry: c.done.entry }, false))
        d.alert('Stars taken back')
      return
    }
    d.show('takeStar', { tick: c.done.id, title: c.title, child, done: c.done, stars: c.stars })
    return
  }
  const goals = (chart: Chart) =>
    [chart.children.find((p: Child) => p.child === child)?.goal, chart.family].filter(
      (g): g is GoalRow => !!g,
    )
  const before = goals(today(d))
  const saved = d.write(
    'tick_chore',
    {
      chore: c.chore,
      child,
      on: d.today,
      revision: c.edit_revision,
      by: d.status.role === 'shared' ? child : undefined,
    },
    false,
  )
  if (!saved?.entry) return
  const name = d.entity(child)?.name
  const stars = c.stars === 1 ? 'a star' : c.stars + ' stars'
  if (d.shared && !isChild) {
    const now = performance.now()
    for (const [id, until] of d.recentChores) if (until <= now) d.recentChores.delete(id)
    d.recentChores.set(saved.entry, now + screenUndoWindow)
  }
  d.alert(
    d.shared ? name + ' got ' + stars : d.me?.id === child ? 'You got ' + stars : 'Ticked for ' + name,
    isChild ? undefined : saved.entry,
  )
  const [reached, next] = goals(today(d)).filter(
    (goal) => goal.reached && !before.some((v) => v.reward === goal.reward && v.reached),
  )
  if (reached) d.show('reached', { goal: reached, next })
}
export function doneText(d: DeviceState, v: Checked<typeof tick>, child: string) {
  const who = v.by && v.by !== child ? d.entity(v.by)?.name : null
  return (
    'Done at ' +
    time(inZone(d.household.time_zone, new Date(v.at))) +
    (v.screen ? ', on ' + v.screen : who ? ', ticked by ' + who : '')
  )
}

export function sampleChoreTick(call: Call, chore: string, child: string, on: string) {
  return call('tick_chore', { chore, child, on })
}

export function saveChore(d: DeviceState, chore: Args<'add_chore'>['chore'], original?: Job) {
  const chart = today(d)
  if (chore.for_whom.some((id) => !chart.children.some((p) => p.child === id)))
    return d.alert('The children on the chart changed. Choose who the chore is for again.')
  if (!original) {
    if (d.write('add_chore', { chore }, 'Chore added')) d.finish()
    return
  }
  const current = chart.chores.find((job) => job.id === original.id)
  if (!current) return d.alert(changedChore)
  const change = draftChanges(original, chore, current)
  if (!change) return d.alert(changedChore)
  if (
    !Object.keys(change).length ||
    d.write(
      'change_chore',
      { chore: original.id, revision: current.edit_revision, change },
      'Chore changed',
    )
  )
    d.finish()
}

export function saveReward(
  d: DeviceState,
  reward: Args<'add_reward'>['reward'],
  original?: GoalRow,
  replacing?: GoalRow | null,
) {
  const chart = today(d)
  const child = chart.children.find((p) => p.child === reward.child)
  const current = reward.child ? child?.goal : chart.family
  if (!original) {
    if (reward.child !== undefined && !child) {
      d.alert('Choose a child on the chart.')
      return
    }
    if (current && (!replacing || !sameReward(replacing, current))) {
      d.alert('They’re now saving for ' + current.title + '. Add again to replace it.')
      return current
    }
    if (
      d.write(
        'add_reward',
        { reward: { ...reward, icon: reward.icon ?? 'gift' }, previous: current?.edit_revision ?? null },
        'Reward added',
      )
    )
      d.finish()
    return
  }
  if (!current || original.reward !== current.reward) {
    d.alert(changedReward)
    return
  }
  const { title, icon, stars } = reward
  const change = draftChanges(original, { title, icon: icon ?? undefined, stars }, current)
  if (!change) {
    d.alert(changedReward)
    return
  }
  if (
    !Object.keys(change).length ||
    d.write(
      'change_reward',
      { ...change, reward: original.reward, revision: current.edit_revision },
      'Reward changed',
    )
  )
    d.finish()
}

export function confirmStars(
  d: DeviceState,
  s: Extract<Layer, { name: 'give' | 'takeStar' }>,
  code?: string,
  refused?: (e: Refusal) => void,
) {
  const name = d.entity(s.name === 'give' ? s.goal.child : s.child)?.name
  if (s.name === 'give') {
    const goal = s.goal
    const current = goalFor(d, goal.child)
    if (!current?.reached || !sameReward(goal, current)) {
      d.finish()
      return d.alert('The reward or star count changed. Check the chart before marking it given.')
    }
    const saved = d.write(
      'give_reward',
      { reward: goal.reward, on: d.today, revision: goal.edit_revision, code: code || undefined },
      false,
      refused,
    )
    if (saved) {
      d.finish()
      d.alert(
        goal.title + ', given. ' + (name || 'Everyone') + ' starts again.',
        d.shared ? undefined : (saved.entry ?? undefined),
      )
    }
    return
  }
  const child = today(d).children.find((p) => p.child === s.child)
  if (
    !child?.chores.some(
      (c) => c.done?.id === s.tick && c.done.entry === s.done.entry && c.title === s.title,
    )
  ) {
    d.finish()
    return d.alert('This tick changed. Check the chart before taking back stars.')
  }
  if (
    d.write(
      'take_back_star',
      { tick: s.tick, entry: s.done.entry, code: code || undefined },
      false,
      refused,
    )
  ) {
    d.finish()
    d.alert('Took back ' + name + '’s ' + (s.done.stars > 1 ? 'stars' : 'star'))
  }
}
