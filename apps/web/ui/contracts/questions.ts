import { refine } from '../decode'
import { toAsk } from './records'

// The chips and the confirmation must refer to the same people. The core
// can omit chips for a sole subject, including a pet or vehicle.
export const guidedQuestion = refine(toAsk, (q) => {
  const { subjects, choices } = q
  if (!q.id.trim() || !q.ask.trim()) return false
  if (new Set(subjects.map((s) => s.id)).size !== subjects.length) return false
  if (choices.length || subjects.length > 1) {
    if (subjects.length !== choices.length) return false
    if (subjects.some((s, i) => s.id !== choices[i].id || s.name !== choices[i].name)) return false
  }
  if (q.answer === 'provider') return !!q.job?.trim() && q.no_action !== 'complete_list'
  return q.answer === 'none_or_names' && q.job === null && !subjects.length && q.no_action !== 'dismiss'
})
