// Browser actions use the client vocabulary. Keep the V1 WASI ABI independently
// callable for compatibility tests, including old forms and Rust refusals
// before argument decoding. No selected files or callbacks cross that ABI.
import { open as openWasi, Refusal } from './core'
import { accepts, known, returns } from './contracts'
import { matchesAnswer } from './contracts/operations'
import { sameCard } from './contracts/ask'
import type { Command, Payload, Result } from './contracts'
export type { Call } from './contracts'

export async function open(...input: Parameters<typeof openWasi>) {
  const engine = await openWasi(...input)
  function call<K extends Command>(
    op: K,
    ...[fields, index, token, access]: Payload<
      NoInfer<K>,
      [index?: number, token?: string, access?: string]
    >
  ): Result<K> {
    if (!known(op)) throw new Refusal('unknown_command', 'This action is unavailable.', op)
    const args = fields === undefined ? {} : fields
    if (!accepts(op, args))
      throw new Refusal('bad_argument', 'Check this change and reopen the latest copy.', op)
    const result: unknown = engine.call(op, args, index, token, access)
    // Local calendar sources and selected backup files exist only on this
    // side of WASI. Validate the complete result before giving it to a view.
    if (!returns(op, result) || (op !== 'group' && !matchesAnswer(op, args, result)))
      throw Error('Couldn’t read this change. Close it and reopen the latest copy.')
    if (
      (op === 'ask_confirm_proposal' || op === 'ask_dismiss_proposal' || op === 'ask_undo_proposal') &&
      !sameCard(args, result)
    )
      throw Error('Couldn’t match the change. Reopen the conversation.')
    return result
  }
  return {
    call,
    snapshot: engine.snapshot,
    picture: engine.picture,
    get count() {
      return engine.count
    },
  }
}
export type Core = Awaited<ReturnType<typeof open>>
