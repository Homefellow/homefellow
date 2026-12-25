import type { Args, Reply } from './contracts'
import { questionSaved } from './contracts/generated'
import type { DeviceState } from './deviceContext'
import { checkedDelivery } from './saveDelivery'

export type Card = Reply<'guided_questions'>['questions'][number]
type Submission = Args<'answer_question'>

export function questions(d: DeviceState): Card[] {
  if (d.shared || d.status.state !== 'member') return []
  return d.read('guided_questions', { limit: 20 }).questions
}

// Preserve a draft across sync. A newly eligible subject is never picked by
// default. If the sole remaining name was not selected, show it as a choice.
export function recipients(q: Card, chosen: string[]) {
  const selected = q.subjects.filter((s) => chosen.includes(s.id))
  const canSave = !q.subjects.length || !!selected.length
  const choices = canSave ? q.choices : q.subjects
  return { choices, canSave, selected: selected.map((s) => s.id) }
}

export function providers(d: DeviceState, q: Card) {
  return q.job ? d.groups.providers.filter((p) => p.kind === q.job).slice(0, 4) : []
}

export function splitProvider(typed: string) {
  const at = typed.toLowerCase().lastIndexOf(' at ')
  return at > 0 && typed.slice(at + 4).trim()
    ? { name: typed.slice(0, at).trim(), place: typed.slice(at + 4).trim() }
    : null
}

const list = new Intl.ListFormat('en-GB')
function filedWords(d: DeviceState, q: Card, name: string, selected: string[]) {
  const names = q.subjects
    .filter((s) => selected.includes(s.id))
    .map((item) => item.name.replace(/^The /, 'the '))
  const owner = names.length ? list.format(names) : 'the household'
  const job = d
    .read('choices', { table: 'provider', column: 'does' })
    .choices.find((r) => r.id === q.job)
  const what = owner + (owner.endsWith('s') ? '’ ' : '’s ') + (job?.label.toLowerCase() || 'provider')
  return { line: name + ', ' + what, note: name + ' is ' + what + '.' }
}

export function questionDelivery() {
  const deliver = checkedDelivery((submission: Submission) => submission, questionSaved)
  function save(d: DeviceState, args: Submission, fail: (message: string) => void) {
    return deliver(args, (request, token, refused) =>
      d.write(
        'answer_question',
        request,
        request.answer.answer === 'provider' ? false : 'Saved',
        (error) => {
          refused()
          fail(
            error.code === 'not_for_this_question' && request.answer.answer === 'provider'
              ? 'Check the saved provider and address. Choose an existing provider or enter a distinct name.'
              : error.message,
          )
        },
        token,
      ),
    )
  }
  return {
    decline(d: DeviceState, q: Card, fail: (message: string) => void) {
      if (q.no_action === 'dismiss') return 'dismissed'
      const answer =
        q.no_action === 'complete_list'
          ? ({ answer: 'complete_list' } as const)
          : ({ answer: 'none' } as const)
      if (save(d, { question: q.id, revision: q.revision, answer }, fail)) return 'saved'
    },
    provider(
      d: DeviceState,
      q: Card,
      chosen: string[],
      name: string,
      existing: string | undefined,
      place: string | undefined,
      fail: (message: string) => void,
    ) {
      const { selected, canSave } = recipients(q, chosen)
      if (!canSave || !name.trim() || !q.job) return
      const words = filedWords(d, q, name, selected)
      const receipt = save(
        d,
        {
          question: q.id,
          revision: q.revision,
          place,
          answer: {
            answer: 'provider',
            name: existing ? undefined : name.trim(),
            existing,
            for_whom: selected,
          },
        },
        fail,
      )
      if (!receipt) return
      return {
        ...words,
        id: receipt.id,
        entry: receipt.entry,
        hideFor: selected.length < q.subjects.length ? selected : undefined,
      }
    },
  }
}
