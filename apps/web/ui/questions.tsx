import {
  type Card,
  providers,
  questions,
  questionDelivery,
  recipients,
  splitProvider,
} from './questionActions'
import { useEffectEvent, useLayoutEffect, useRef, useState } from 'react'
import { Message, Row } from './tableRows'
import { PeoplePicker } from './formControls'
import { Sheet } from './actionSheet'
import { useDevice, type Entity } from './deviceContext'

type Answer = { choice: string; line?: string; hideFor?: string[]; offered?: Entity[] }
type Leaving = Answer & { card: Card; position: number }

function Question({
  q,
  answer,
  answered,
  finish,
}: {
  q: Card
  answer?: Leaving
  answered: (answer: Answer) => void
  finish: (answer: Leaving) => void
}) {
  const d = useDevice()
  const [name, edit] = useState('')
  const [delivery] = useState(questionDelivery)
  const [error, fail] = useState('')
  const [chosen, choose] = useState(() => q.subjects.map((c) => c.id))
  const filed = useRef<HTMLDivElement>(null)
  const complete = useEffectEvent((item: Leaving) => {
    finish(item)
    if (
      item.choice === 'yes' &&
      d.active &&
      d.sheet?.name === 'moreQuestions' &&
      questions(d).some((c) => c.id === q.id)
    )
      d.show('add', { step: q.id === 'pets' ? 'animal' : 'vehicleKind' })
  })
  useLayoutEffect(() => {
    if (!answer) return
    const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches
    // Keep a second tap on the same card while the control becomes inert.
    const reveal =
      answer.line &&
      setTimeout(() => {
        filed.current?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      }, 230)
    // Hold the short filing line, fill the choice, then lift the card.
    // Leaving the sheet cancels the visual only. Writes already happened.
    const delay = (answer.line ? 600 : 0) + (reduced ? 0 : 200 + 600)
    const timer = setTimeout(() => complete(answer), delay)
    return () => {
      if (reveal) clearTimeout(reveal)
      clearTimeout(timer)
    }
  }, [answer])
  const { choices, selected, canSave } = recipients(q, chosen)
  const ask = q.ask
  // A newly filed provider must not insert a new option under a second tap.
  const offered = answer?.offered ?? providers(d, q)
  const typed = name.trim()
  const split = splitProvider(typed)
  function no() {
    if (answer) return
    const result = delivery.decline(d, q, fail)
    if (result === 'dismissed') answered({ choice: 'no', hideFor: [] })
    if (result === 'saved') answered({ choice: 'no' })
  }
  function add(name: string, existing?: string, place?: string) {
    if (answer) return
    const result = delivery.provider(d, q, chosen, name, existing, place, fail)
    if (result) {
      fail('')
      answered({
        choice: existing || (place ? 'split' : 'typed'),
        line: result.line,
        offered,
        hideFor: result.hideFor,
      })
      d.savedInArea(result.note, result.id, result.entry ?? undefined)
    }
  }
  return (
    <section
      className="card stack question"
      aria-label={ask}
      inert={!!answer}
      data-answered={answer?.line ? 'provider' : answer?.choice}
    >
      <h2 className="sectionTitle">{ask}</h2>
      {!!choices.length && (
        <PeoplePicker
          people={choices.map((c) => d.entity(c.id) || c)}
          selected={selected}
          change={(ids) => {
            if (ids.length) choose(ids)
          }}
        />
      )}
      <div className="wrap">
        {q.answer === 'provider' ? (
          offered.map((p) => (
            <button
              type="button"
              key={p.id}
              data-chosen={answer?.choice === p.id}
              className="chip"
              disabled={!canSave}
              onClick={() => add(p.name, p.id)}
            >
              {p.name}
            </button>
          ))
        ) : (
          <button
            type="button"
            className="chip"
            data-chosen={answer?.choice === 'yes'}
            onClick={() => answered({ choice: 'yes' })}
          >
            Yes
          </button>
        )}
        <button type="button" className="chip" data-chosen={answer?.choice === 'no'} onClick={no}>
          {q.no || 'No'}
        </button>
      </div>
      {q.answer === 'provider' && (
        <>
          <div className="line">
            <input
              className="grow"
              aria-label="Answer"
              placeholder={q.hint || 'Company name'}
              value={name}
              autoCorrect="off"
              onChange={(e) => {
                edit(e.target.value)
                fail('')
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                  e.preventDefault()
                  add(typed)
                }
              }}
            />
            {typed && (
              <button
                type="button"
                className="soft"
                aria-label={'Add ' + typed}
                data-chosen={answer?.choice === 'typed'}
                disabled={!canSave}
                onClick={() => add(typed)}
              >
                Add
              </button>
            )}
          </div>
          {split && (
            <button
              type="button"
              className="chip"
              disabled={!canSave}
              data-chosen={answer?.choice === 'split'}
              onClick={() => add(split.name, undefined, split.place)}
            >
              {split.name}, at {split.place}?
            </button>
          )}
          {answer?.line && (
            <div className="filed" ref={filed}>
              {answer.line}
            </div>
          )}
        </>
      )}
      {error && (
        <p role="alert" className="danger">
          {error}
        </p>
      )}
    </section>
  )
}
export function HomeQuestions() {
  const d = useDevice()
  if (!questions(d).length) return null
  return (
    <section className="card">
      <Row origin="moreQuestions" title="More questions" onClick={() => d.show('moreQuestions')} />
    </section>
  )
}
export function MoreQuestions() {
  const d = useDevice()
  const [done, mark] = useState<Record<string, string[]>>({})
  // A save can immediately remove or replace a question in the core.
  // Keep the outgoing card in place without freezing any other open drafts.
  const [leaving, setLeaving] = useState<Leaving[]>([])
  const open = questions(d).filter(
    (q) =>
      !leaving.some((a) => a.card.id === q.id) &&
      (!done[q.id] || q.subjects.some((c) => done[q.id].includes(c.id))),
  )
  for (const item of leaving) open.splice(item.position, 0, item.card)
  return (
    <Sheet title="More questions" closeLabel="Done">
      {open.length ? (
        open.map((q, position) => (
          <Question
            q={q}
            key={q.id}
            answer={leaving.find((a) => a.card === q)}
            answered={(answer) => {
              const item = { ...answer, card: q, position }
              setLeaving((all) => [...all, item].sort((a, b) => a.position - b.position))
              // Offer the remaining names next time. Undo can immediately
              // restore the original question.
              const selected = answer.hideFor
              if (selected) mark((current) => ({ ...current, [q.id]: selected }))
            }}
            finish={(answer) => setLeaving((all) => all.filter((item) => item !== answer))}
          />
        ))
      ) : (
        <Message>All caught up.</Message>
      )}
    </Sheet>
  )
}
