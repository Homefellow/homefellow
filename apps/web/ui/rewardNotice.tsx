import { useBrowserAlert } from './deviceAlerts'
import { useState, useEffect } from 'react'
import { X } from 'lucide-react'
import { IconButton } from './toolbar'
import type { DeviceState } from './deviceContext'
import { today, type GoalRow, type Child, reachedText } from './choreActions'

// Like RewardsTold on iOS, remember reached goals per grown-up device.
// The in-app preview also works without permission for browser alerts.
export function useRewardPreview(d: DeviceState, free: boolean) {
  const enabled = d.adult && d.appAccess.has('chores') && d.pref('reminders', true)
  const chart = enabled ? today(d) : null
  const [showing, set] = useState<string>()
  const goals: GoalRow[] = chart
    ? [...chart.children.map((p: Child) => p.goal), chart.family].filter(
        (g): g is GoalRow => !!g?.reached,
      )
    : []
  const visible = d.active && free && !d.sheet
  const celebration = d.sheet?.name === 'reached' ? d.sheet : null
  const goal = goals.find((g) => g.reward === showing)
  useEffect(() => {
    if (showing && (!visible || !goal)) set(undefined)
    if (!chart) return
    const told = d.pref<string[]>('rewardsTold', [])
    const keep = told.filter((id) => goals.some((g) => g.reward === id))
    // A tick on this device already presents the celebration, including
    // the family reward when the same tick earned two.
    const next = visible && !showing && goals.find((g) => !keep.includes(g.reward))
    if (next) {
      keep.push(next.reward)
      set(next.reward)
    }
    if (celebration) {
      for (const g of [celebration.goal, celebration.next])
        if (g && !keep.includes(g.reward) && goals.some((v) => v.reward === g.reward))
          keep.push(g.reward)
    }
    if (keep.length !== told.length || keep.some((id, i) => id !== told[i]))
      d.setPref('rewardsTold', keep)
  }, [chart, visible, showing, celebration])
  useEffect(() => {
    if (!showing) return
    const timer = setTimeout(() => set(undefined), 10000)
    return () => clearTimeout(timer)
  }, [showing])
  const see = () => {
    set(undefined)
    if (d.layout === 'phone') d.push('chores')
    else d.openTab('chores')
  }
  useBrowserAlert(
    d,
    goal && visible
      ? {
          id: goal.reward,
          title: reachedText(goal, d.entity(goal.child)?.name),
          body:
            goal.stars + (goal.stars === 1 ? ' star' : ' stars') + '. Mark it given once it’s happened.',
        }
      : undefined,
    see,
  )
  if (!goal || !visible) return null
  return (
    <div className="toast rewardPreview" role="status">
      <span>
        <b>Reminder preview</b>
        {reachedText(goal, d.entity(goal.child)?.name)} · {goal.stars}{' '}
        {goal.stars === 1 ? 'star' : 'stars'}
      </span>
      {d.route.name !== 'chores' && <button onClick={see}>See chores</button>}
      <IconButton label="Dismiss reminder" icon={X} onClick={() => set(undefined)} />
    </div>
  )
}
