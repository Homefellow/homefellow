import { layer } from './sheets'
import { SwipeRemove } from './swipe'
import { CodePad, screenGrownUps } from './pad'
import { FrameBar } from './frameDisplay'
import { useState } from 'react'
import { Plus, Star, Gift, Pencil, UsersRound, Lightbulb, X } from 'lucide-react'
import { Field } from './formControls'
import { Header, IconButton } from './toolbar'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { Face, colour } from './faces'
import { SymbolIcon } from './places'
import { useDevice } from './deviceContext'
import { format } from './date'
import { PictureChoices } from './pictureChoices'
import {
  today,
  type GoalRow,
  type Child,
  reachedText,
  type Daily,
  type Job,
  removeChore,
  frequency,
  saveChore,
  saveReward,
  confirmStars,
  dayNames,
  goalFor,
  sameReward,
  changedReward,
  removeReward,
  jobFor,
  doneText,
} from './choreActions'
import { Goal, Stars, ChoreItem } from './choreRows'

const pictures: Record<string, string> = {
  bed: 'Bed',
  bowl: 'Pet bowl',
  dish: 'Dishwasher',
  table: 'Table',
  blocks: 'Toys',
  basket: 'Laundry basket',
  tooth: 'Teeth',
  shoe: 'Shoes',
  plant: 'Plant',
  music: 'Music',
  bin: 'Trash bin',
  book: 'Book',
  star: 'Star',
}
const rewardPictures = {
  gift: 'Gift',
  film: 'Movie',
  treat: 'Treat',
  park: 'Park',
  game: 'Game',
  book: 'Book',
  star: 'Star',
}
const common = [
  ['Make your bed', 'bed'],
  ['Feed the pet', 'bowl'],
  ['Set the table', 'table'],
  ['Tidy the toys', 'blocks'],
  ['Empty the dishwasher', 'dish'],
  ['Clothes in the basket', 'basket'],
  ['Brush your teeth', 'tooth'],
  ['Take the bins out', 'bin'],
  ['Shoes by the door', 'shoe'],
  ['Water the plants', 'plant'],
  ['Practise piano', 'music'],
  ['Read for 20 minutes', 'book'],
]
export function Chores() {
  const d = useDevice(),
    chart = today(d)
  const children: Child[] = chart.children.filter(
    (p: Child) => !d.shared || !d.filter || d.filter === p.child,
  )
  const family = chart.family
  const roomy = d.android && d.pageWidth >= 600 && !d.largeType
  const goalCount = Number(!!family) + children.filter((p) => p.goal).length
  return (
    <div className="choresPage stack">
      {d.shared ? (
        <FrameBar title="Chores" />
      ) : (
        <Header
          title="Chores"
          subtitle={(d.android || !d.largeType) && format(d.today, { weekday: 'long' })}
          back={d.android ? d.width < 1200 : !d.wide}
        >
          {d.adult && (d.layout === 'mac' || roomy) && (
            <>
              <button data-origin="newReward" className="soft" onClick={() => d.show('reward')}>
                New reward
              </button>
              <button
                data-origin="newChore"
                className={roomy ? 'sun' : 'solid'}
                onClick={() => d.show('chore')}
              >
                {!roomy && <Plus />}
                New chore
              </button>
            </>
          )}
          {d.adult && d.android && !roomy && (
            <>
              <IconButton
                origin="newReward"
                label="New reward"
                icon={Gift}
                onClick={() => d.show('reward')}
              />
              <IconButton
                origin="newChore"
                label="New chore"
                icon={Plus}
                onClick={() => d.show('chore')}
              />
            </>
          )}
          {d.adult && !!chart.children.length && d.layout !== 'mac' && !d.android && (
            <IconButton
              origin="newChore"
              label="Add"
              icon={Plus}
              className="pill"
              onClick={() => d.show('plusChore')}
            />
          )}
        </Header>
      )}
      <div className={d.shared ? 'card frameChores stack' : 'personalChores'}>
        {!chart.children.length && (
          <section className="card stack">
            <h2>No chores yet</h2>
            <p>
              {d.shared
                ? 'A grown-up can add children in Household on their phone.'
                : 'Add children in Household first to assign chores.'}
            </p>
            {d.adult && (
              <button className="soft" onClick={() => d.go('home')}>
                Go to Household
              </button>
            )}
          </section>
        )}
        {d.shared && family && <Goal goal={family} />}
        <div className="columns children">
          {children.map((p) => (
            <section
              key={p.child}
              aria-label={p.name + '’s chores'}
              className="card stack kid"
              style={colour(p.colour)}
            >
              <div className="line">
                <Face who={p} size={d.shared ? 59 : 48} />
                <div className="grow">
                  <h2>{p.name}</h2>
                  {!d.shared && <small>{p.left ? p.left + ' to do' : 'All done today'}</small>}
                </div>
                <Stars n={p.stars} />
              </div>
              {d.shared && p.goal && <Goal goal={p.goal} />}
              <div>
                {!p.chores.length && <p className="muted">No chores today.</p>}
                {p.chores.map((c: Daily) => (
                  <ChoreItem key={c.chore} c={c} p={p} />
                ))}
              </div>
            </section>
          ))}
        </div>
      </div>
      {d.android && d.adult && !!chart.children.length && !chart.chores.length && (
        <section className="card">
          <Row arrow={false} title="New chore" icon={<Plus />} onClick={() => d.show('chore')} />
        </section>
      )}
      {!d.shared &&
        (!!chart.children.length || (d.android && goalCount > 0)) &&
        (d.adult || goalCount > 0) && (
          <section className="card stack goals">
            <h3>Saving for{d.android && <span className="indexCount">{goalCount}</span>}</h3>
            {!goalCount && <p className="muted">Choose a reward for one child or the whole family.</p>}
            <div className="columns">
              {children.map((p) => p.goal && <Goal key={p.child} goal={p.goal} />)}
              {family && <Goal goal={family} />}
            </div>
            {d.adult && d.layout !== 'mac' && (
              <Row
                origin={d.android ? undefined : 'newReward'}
                title="New reward"
                icon={<Plus />}
                onClick={() => d.show('reward')}
              />
            )}
          </section>
        )}
      {d.adult && (d.layout === 'mac' || chart.chores.length > 0) && (
        <section className="card allChores">
          <h3 className="line">
            All chores<span className="count">{chart.chores.length}</span>
          </h3>
          {chart.chores.map((c: Job) => (
            <SwipeRemove key={c.id} name={c.title} remove={() => removeChore(d, c)}>
              <Row
                title={c.title}
                note={[
                  frequency(c.days),
                  c.for_whom
                    .map((id: string) => d.entity(id)?.name)
                    .filter(Boolean)
                    .join(', '),
                ]
                  .filter(Boolean)
                  .join(' · ')}
                icon={<SymbolIcon name={c.icon} />}
                onMenu={() => d.show('choreMenu', { id: c.id })}
                onClick={() => d.show('chore', { chore: c })}
                arrow={false}
              >
                <span
                  className="worth"
                  role="img"
                  aria-label={c.stars === 1 ? '1 star' : c.stars + ' stars'}
                >
                  {Array.from({ length: c.stars }, (_, i) => (
                    <Star key={i} fill="currentColor" />
                  ))}
                </span>
              </Row>
            </SwipeRemove>
          ))}
          {!chart.chores.length && <p className="muted">Add a chore for the children to earn stars.</p>}
        </section>
      )}
    </div>
  )
}
function ForChildren({
  people,
  selected,
  toggle,
}: {
  people: Child[]
  selected: string[]
  toggle: (id: string) => void
}) {
  const d = useDevice()
  return (
    <div className="formOption">
      <h3>For</h3>
      <div className="wrap pickChildren">
        {people.map((p) => (
          <button
            key={p.child}
            type="button"
            aria-pressed={selected.includes(p.child)}
            style={colour(p.colour)}
            onClick={() => toggle(p.child)}
          >
            <Face who={p} size={d.layout === 'mac' ? 40 : 60} ring={selected.includes(p.child)} />
            {p.name}
          </button>
        ))}
        {!people.length && <p>Add children in Household first to assign chores.</p>}
      </div>
    </div>
  )
}
function ChoreForm() {
  const d = useDevice(),
    v = layer(d.sheet, 'chore').chore
  const children = today(d).children
  const [name, set] = useState<string>(v?.title || '')
  const [who, choose] = useState<string[]>(v?.for_whom || [])
  const [icon, picture] = useState<string>(v?.icon || '')
  const [stars, award] = useState<number>(v?.stars || 1)
  const [suggestions, suggest] = useState(false)
  const [removing, remove] = useState(false)
  const daily = !v || v.days === 127
  const [picks, when] = useState<number>(daily ? 21 : v.days)
  const [mode, select] = useState(daily ? 'every' : (v.days & (v.days - 1)) === 0 ? 'one' : 'some')
  const days = mode === 'every' ? 127 : picks
  const save = () =>
    saveChore(d, { title: name.trim(), icon: icon || 'star', stars, days, for_whom: who }, v)
  const mac = d.layout === 'mac'
  if (removing && v)
    return (
      <Sheet
        title="Remove chore?"
        close={() => remove(false)}
        dismiss={() => remove(false)}
        closeLabel="Cancel"
      >
        <p>Remove {v.title}? The stars it earned stay.</p>
        <button
          type="button"
          className="danger"
          onClick={() => {
            if (removeChore(d, v)) d.finish()
          }}
        >
          Remove chore
        </button>
      </Sheet>
    )
  return (
    <Sheet
      mainButton={!mac}
      title={v ? 'Edit chore' : 'New chore'}
      footer={
        d.layout === 'mac' &&
        v && (
          <button type="button" className="danger" onClick={() => remove(true)}>
            Remove chore
          </button>
        )
      }
      submit={save}
      label={v ? 'Save' : 'Add chore'}
      disabled={!name.trim() || !who.length || !days}
    >
      {d.android && !children.length && (
        <Message>Add a child in Household to assign this chore.</Message>
      )}
      {mac && !v ? (
        <div className="line commonChores">
          <Field label="Name" value={name} change={set} placeholder="Feed the pet" required />
          <IconButton
            label="Common chores"
            icon={Lightbulb}
            className="pill"
            onClick={() => suggest(!suggestions)}
          />
        </div>
      ) : (
        <Field label="Name" value={name} change={set} placeholder="Feed the pet" required />
      )}
      {!v && (!mac || suggestions) && (
        <div className="wrap choreIdeas">
          {common.map(([title, pic]) => (
            <button
              type="button"
              className="chip"
              key={title}
              aria-pressed={name === title}
              onClick={() => {
                set(title)
                picture(pic)
                suggest(false)
              }}
            >
              <SymbolIcon name={pic} />
              {title}
            </button>
          ))}
        </div>
      )}
      <ForChildren
        people={children}
        selected={who}
        toggle={(id) => choose(who.includes(id) ? who.filter((i) => i !== id) : [...who, id])}
      />
      <div className="formOption">
        <h3>How often</h3>
        <div className="stack smallGap">
          <div className="wrap often">
            {Object.entries({ every: 'Every day', some: 'Some days', one: 'Once a week' }).map(
              ([key, label]) => (
                <button
                  type="button"
                  key={key}
                  className="chip"
                  aria-pressed={mode === key}
                  onClick={() => {
                    select(key)
                    if (key === 'one') when(picks & -picks || 32)
                    else if (key === 'some' && !picks) when(21)
                  }}
                >
                  {label}
                </button>
              ),
            )}
          </div>
          {mode !== 'every' && (
            <div className="wrap weekdays">
              {dayNames.map((day, i) => (
                <button
                  type="button"
                  className="chip"
                  key={day}
                  title={day}
                  aria-label={day}
                  aria-pressed={!!(days & (1 << i))}
                  onClick={() => when(mode === 'one' ? 1 << i : days ^ (1 << i))}
                >
                  {day[0]}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <div className="formOption">
        <h3>Stars</h3>
        <div className="wrap awardStars">
          {[1, 2, 3].map((n) => (
            <button
              className="chip"
              key={n}
              type="button"
              aria-label={n + (n === 1 ? ' star' : ' stars')}
              aria-pressed={stars === n}
              onClick={() => award(n)}
            >
              {Array.from({ length: n }, (_, i) => (
                <Star key={i} fill="currentColor" />
              ))}
            </button>
          ))}
        </div>
      </div>
      <PictureChoices selected={icon} choose={picture} items={Object.keys(pictures)} labels={pictures} />
      {v && d.layout !== 'mac' && (
        <button type="button" className="danger" onClick={() => remove(true)}>
          Remove chore
        </button>
      )}
    </Sheet>
  )
}
function RewardForm() {
  const d = useDevice(),
    goal = layer(d.sheet, 'reward').goal
  const children = today(d).children
  const [name, set] = useState<string>(goal?.title || '')
  const [child, choose] = useState<string>(goal?.child || '')
  const [replacing, replace] = useState<GoalRow | null>()
  const [together, share] = useState(!!goal && !goal.child)
  const [icon, picture] = useState<string | undefined>(goal?.icon ?? undefined)
  const [stars, award] = useState<number>(goal?.stars || 15)
  const [removing, remove] = useState(false)
  const offered: number[] = d
    .read('choices', { table: 'chores_reward', column: 'stars' })
    .choices.map((v: { id: string }) => Number(v.id))
  if (!offered.includes(stars)) offered.push(stars)
  function save() {
    const updated = saveReward(
      d,
      { title: name.trim(), icon, stars, child: together ? undefined : child },
      goal,
      replacing,
    )
    if (updated) replace(updated)
  }
  const current = (together || child) && goalFor(d, together ? undefined : child)
  if (removing && goal)
    return (
      <Sheet
        title="Remove reward?"
        close={() => remove(false)}
        dismiss={() => remove(false)}
        closeLabel="Cancel"
      >
        <p>Stop saving for {goal.title}?</p>
        <button
          type="button"
          className="danger"
          onClick={() => {
            if (removeReward(d, goal)) d.finish()
          }}
        >
          Remove reward
        </button>
      </Sheet>
    )
  return (
    <Sheet
      mainButton={d.layout !== 'mac'}
      title={goal ? 'Edit reward' : 'New reward'}
      footer={
        d.layout === 'mac' &&
        goal && (
          <button type="button" className="danger" onClick={() => remove(true)}>
            Remove reward
          </button>
        )
      }
      submit={save}
      label={goal ? 'Save' : 'Add reward'}
      disabled={!name.trim() || (!goal && !child && !together)}
    >
      <Field label="Name" value={name} change={set} placeholder="Movie night" required />
      {!goal && (
        <>
          <div className="formOption">
            <h3>Whose stars</h3>
            <div className="wrap">
              <button
                type="button"
                className="chip"
                aria-pressed={!together}
                onClick={() => {
                  share(false)
                  replace(child ? goalFor(d, child) : undefined)
                }}
              >
                One child’s own
              </button>
              <button
                type="button"
                className="chip"
                aria-pressed={together}
                onClick={() => {
                  share(true)
                  replace(goalFor(d))
                }}
              >
                Everyone’s together
              </button>
            </div>
          </div>
          {!together && (
            <ForChildren
              people={children}
              selected={[child]}
              toggle={(id) => {
                choose(id)
                replace(goalFor(d, id))
              }}
            />
          )}
        </>
      )}
      <div className="formOption">
        <h3>Stars to reach it</h3>
        <div className="wrap">
          {offered
            .sort((a, b) => a - b)
            .map((n) => (
              <button
                type="button"
                className="chip"
                key={n}
                aria-pressed={stars === n}
                onClick={() => award(n)}
              >
                {n}
              </button>
            ))}
        </div>
      </div>
      <PictureChoices
        selected={icon ?? 'gift'}
        choose={picture}
        items={Object.keys(rewardPictures)}
        labels={rewardPictures}
      />
      {!goal && (
        <small>
          {current
            ? 'This replaces ' + current.title + '. Stars already earned still count.'
            : 'A grown-up marks it given. Then the stars start again.'}
        </small>
      )}
      {goal && d.layout !== 'mac' && (
        <button type="button" className="danger" onClick={() => remove(true)}>
          Remove reward
        </button>
      )}
    </Sheet>
  )
}
export function ChoreSheet() {
  const d = useDevice(),
    s = layer(
      d.sheet,
      'give',
      'takeStar',
      'rewardMenu',
      'choreMenu',
      'plusChore',
      'chore',
      'reward',
      'reached',
    )
  const childId = s.goal?.child || s.child
  const person = childId ? d.entity(childId) : undefined
  function submit(code?: string, refused?: (e: import('./core').Refusal) => void) {
    if (s.name !== 'give' && s.name !== 'takeStar') return
    confirmStars(d, s, code, refused)
  }
  const options = (
    <>
      <Row title="New chore" icon={<Star />} onClick={() => d.show('chore')} />
      <Row title="New reward" icon={<Gift />} onClick={() => d.show('reward')} />
    </>
  )
  switch (s.name) {
    case 'rewardMenu': {
      const goal = s.goal
      const current = d.adult ? goalFor(d, goal.child) : undefined
      return (
        <Sheet title={goal.title}>
          {sameReward(goal, current) ? (
            <div className="card">
              <Row title="Edit reward" icon={<Pencil />} onClick={() => d.show('reward', { goal })} />
              <Row
                title="Remove reward"
                className="danger"
                onClick={() => {
                  if (removeReward(d, goal)) d.close()
                }}
              />
            </div>
          ) : (
            <p>{changedReward}</p>
          )}
        </Sheet>
      )
    }
    case 'choreMenu': {
      const job = d.adult && s.id && jobFor(d, s.id)
      if (!job)
        return (
          <Sheet title="Chore">
            <p>This chore is no longer available.</p>
          </Sheet>
        )
      return (
        <Sheet title={job.title}>
          <div className="card">
            <Row title="Edit chore" icon={<Pencil />} onClick={() => d.show('chore', { chore: job })} />
            <Row
              title="Remove chore"
              className="danger"
              onClick={() => {
                if (removeChore(d, job)) d.close()
              }}
            />
          </div>
        </Sheet>
      )
    }
    case 'plusChore':
      return (
        <Sheet title="Add">
          <section className="card">{options}</section>
        </Sheet>
      )
    case 'chore':
      return <ChoreForm />
    case 'reward':
      return <RewardForm />
    case 'reached': {
      const goal = s.goal
      const mac = d.layout === 'mac'
      const advance = () => {
        if (s.next) {
          d.close()
          d.show('reached', { goal: s.next })
        } else if (d.shared) d.go('chores')
        else d.close()
      }
      return (
        <Sheet key={goal.reward} title="Reward reached" center close={advance} dismiss={advance}>
          {!d.shared && (
            <div className="fallingStars" aria-hidden>
              {Array.from({ length: 14 }, (_, i) => (
                <Star
                  key={i}
                  fill="currentColor"
                  style={{
                    width: mac ? 12 + (i % 3) * 5 : 14 + (i % 3) * 6,
                    left:
                      'calc(50% + ' +
                      (mac ? (i % 2 ? 1 : -1) * (172 + ((i * 37) % 80)) : ((i * 53) % 300) - 150) +
                      'px)',
                    animationDelay: (i % 6) * 150 + 'ms',
                  }}
                />
              ))}
            </div>
          )}
          {mac && <IconButton label="Close" icon={X} onClick={advance} />}
          <div className="reached stack">
            {person ? (
              <Face who={person} size={d.shared ? 145 : mac ? 88 : 96} ring={d.shared} />
            ) : d.shared ? (
              <UsersRound />
            ) : (
              <div className="rewardIcon">
                <SymbolIcon name={goal.icon || 'gift'} />
              </div>
            )}
            <h1>{reachedText(goal, person?.name)}</h1>
            <p>
              {goal.stars} {goal.stars === 1 ? 'star' : 'stars'}.{' '}
              {d.shared ? screenGrownUps(d) + ' will mark it given.' : 'A grown-up marks it given.'}
            </p>
          </div>
          <button type="button" className="solid" autoFocus={mac} onClick={advance}>
            {s.next ? 'Next reward' : 'Back to chores'}
          </button>
        </Sheet>
      )
    }
    default:
      const give = s.name === 'give'
      if (d.status.role === 'shared')
        return (
          <CodePad
            title={give ? 'Mark given?' : 'Take back stars?'}
            why={
              give
                ? s.goal.title + ' for ' + (person?.name || 'everyone')
                : s.title + ' for ' + person?.name
            }
            action={submit}
            label={give ? 'Given' : 'Take back'}
          />
        )
      return (
        <Sheet
          title={
            give
              ? 'Mark given?'
              : 'Take back ' + person?.name + '’s ' + (s.stars > 1 ? s.stars + ' stars?' : 'star?')
          }
          label={give ? 'Given' : 'Take back'}
          submit={() => submit()}
        >
          <div className="line">
            <Face who={person} size={58} />
            <h2>{give ? s.goal.title : s.title}</h2>
          </div>
          <p>
            {give
              ? (person?.name || 'Everyone') + ' starts counting from zero again.'
              : doneText(d, s.done, s.child)}
          </p>
        </Sheet>
      )
  }
}
