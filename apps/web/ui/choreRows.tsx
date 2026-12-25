import { useRowMenu } from './swipe'
import { useState, useEffect, useRef } from 'react'
import { Star, Check, Pencil } from 'lucide-react'
import { Face, colour } from './faces'
import { IconButton } from './toolbar'
import { SymbolIcon } from './places'
import { useDevice } from './deviceContext'
import {
  type GoalRow,
  progressText,
  type Daily,
  type Child,
  choreTap,
  frequency,
  doneText,
  type Chart,
} from './choreActions'

export function Stars({ n }: { n: number }) {
  const previous = useRef(n)
  const star = useRef<SVGSVGElement>(null)
  const { active } = useDevice()
  useEffect(() => {
    const gain = n > previous.current
    previous.current = n
    if (!active || !gain || matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const pulse = star.current?.animate(
      { transform: ['none', 'scale(1.18) rotate(-9deg)', 'none'] },
      { duration: 320, easing: 'ease-out' },
    )
    return () => pulse?.cancel()
  }, [n, active])
  return (
    <span className="stars" aria-label={n + (n === 1 ? ' star' : ' stars')} role="img">
      <Star ref={star} fill="currentColor" />
      {n}
    </span>
  )
}
function StarTrack({ goal, hidden }: { goal: GoalRow; hidden?: boolean }) {
  const { have, stars } = goal
  const label = Math.min(have, stars) + ' of ' + stars + ' stars'
  if (stars > 20)
    return <progress aria-hidden={hidden} aria-label={label} value={Math.min(have, stars)} max={stars} />
  return (
    <div className="starTrack" role="img" aria-hidden={hidden} aria-label={label}>
      {Array.from({ length: stars }, (_, i) => (
        <Star key={i} fill={i < have ? 'currentColor' : 'none'} className={i < have ? 'earned' : ''} />
      ))}
    </div>
  )
}
export function Goal({ goal }: { goal: GoalRow }) {
  const d = useDevice(),
    who = goal.child && d.entity(goal.child)
  const remaining = goal.stars - goal.have
  const menu = useRowMenu<HTMLDivElement>(d.adult && d.canOpenMenu, () => d.show('rewardMenu', { goal }))
  if (d.shared)
    return (
      <div
        className={'frameGoal ' + (who ? 'childGoal' : 'wholeGoal')}
        data-earned={goal.reached || undefined}
      >
        {!who && (
          <span className="prizeIcon">
            <SymbolIcon name={goal.icon ?? 'gift'} />
          </span>
        )}
        <div className="grow line">
          <strong>{goal.title}</strong>
          <small>
            {who
              ? goal.reached
                ? 'Reached'
                : remaining + ' more'
              : 'Everyone’s stars: ' + Math.min(goal.have, goal.stars) + ' of ' + goal.stars}
          </small>
        </div>
        {(who || !goal.reached) && <StarTrack goal={goal} hidden={!who} />}
        {goal.reached && d.status.role !== 'child' && (
          <div className="giveReward">
            {who && <small>A grown-up marks it given.</small>}
            <button className="soft" onClick={() => d.show('give', { goal })}>
              Mark given
            </button>
          </div>
        )}
      </div>
    )
  return (
    <div
      className="stack smallGap goal"
      role="group"
      aria-label={goal.title}
      tabIndex={d.adult ? 0 : undefined}
      {...menu}
    >
      <div className="line">
        {who ? (
          <Face who={who} size={37} />
        ) : (
          <span className="tileIcon">
            <SymbolIcon name={goal.icon || 'gift'} />
          </span>
        )}
        <div className="grow">
          <strong>{goal.title}</strong>
          <small>
            {who ? who.name : 'Everyone’s stars'} · {progressText(goal)}
          </small>
        </div>
        {d.adult && (
          <IconButton
            label={'Edit ' + goal.title}
            icon={Pencil}
            onClick={() => d.show('reward', { goal })}
          />
        )}
      </div>
      <StarTrack goal={goal} hidden={!goal.reached} />
      {goal.reached && d.status.role !== 'child' && (
        <button className="soft" onClick={() => d.show('give', { goal })}>
          Mark given
        </button>
      )}
    </div>
  )
}

export function ChoreItem({ c, p, onToday }: { c: Daily; p: Child; onToday?: boolean }) {
  const d = useDevice()
  const previous = useRef(!!c.done)
  const [celebrate, burst] = useState(false)
  const done = !!c.done
  useEffect(() => {
    if (d.shared && done && !previous.current && !matchMedia('(prefers-reduced-motion: reduce)').matches)
      burst(true)
    else burst(false)
    previous.current = done
  }, [done, d.shared])
  const menu = useRowMenu(d.canOpenMenu && d.adult, () => d.show('choreMenu', { id: c.chore }))
  return (
    <button
      type="button"
      aria-pressed={!!c.done}
      disabled={onToday && done}
      className="row choreRow"
      {...menu}
      onClick={() => choreTap(d, c, p.child)}
    >
      <span className="tileIcon">
        <SymbolIcon name={c.icon} />
      </span>
      <span className="grow">
        {c.title}
        <small>
          {!c.done && !d.shared && frequency(c.days)}
          {(!c.done || d.shared) && (
            <span className="worth">
              {Array.from({ length: c.stars }, (_, i) => (
                <Star fill="currentColor" key={i} />
              ))}
            </span>
          )}
          {c.done && doneText(d, c.done, p.child)}
        </small>
      </span>
      <span className="srOnly">
        {' '}
        · {p.name}
        {!c.done && (c.stars === 1 ? ', 1 star' : ', ' + c.stars + ' stars')}
      </span>
      <span className="choreCheck">
        {c.done && <Check />}
        {celebrate && (
          <span aria-hidden className="choreBurst" onAnimationEnd={() => burst(false)}>
            {Array.from({ length: 8 }, (_, i) => (
              <span key={i} style={{ transform: 'rotate(' + i * 45 + 'deg)' }}>
                <Star fill="currentColor" />
              </span>
            ))}
          </span>
        )}
      </span>
    </button>
  )
}

export function MyChores({ chart, open }: { chart: Chart; open: () => void }) {
  const d = useDevice()
  const mine = chart.children.find((p: Child) => p.child === d.me?.id)
  if (
    !mine ||
    (d.filter && d.filter !== mine.child) ||
    (!mine.chores.length && !mine.goal && !chart.family)
  )
    return <p className="muted">No chores today.</p>
  return (
    <div className="personalChores myChores" style={colour(mine.colour)}>
      <button className="line" onClick={open}>
        <strong className="grow">Your chores</strong>
        <Stars n={mine.stars} />
      </button>
      {mine.chores.map((c: Daily) => (
        <ChoreItem key={c.chore} c={c} p={mine} onToday />
      ))}
      {mine.goal && (
        <p>
          {mine.goal.title}: {progressText(mine.goal)}
        </p>
      )}
      {chart.family && (
        <p>
          {chart.family.title}, together: {progressText(chart.family)}
        </p>
      )}
    </div>
  )
}
