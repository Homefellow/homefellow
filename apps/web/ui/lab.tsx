import { trackKeyboard } from './viewport'
import { useLayoutEffect } from 'react'
import { scenario } from './store'
import { useLabOptions } from './labOptions'
import { useLabSession } from './labSession'
import { useLabLayout } from './labLayout'
import { LabControls } from './labControls'
import { LabPanes } from './labPanes'
import { LabWarnings } from './labWarnings'

export function Lab() {
  useLayoutEffect(trackKeyboard, [])

  const options = useLabOptions()
  const session = useLabSession(options)
  const display = useLabLayout(options, session)
  const { theme, index } = options
  const { loading } = session
  const { layoutFor } = display
  return (
    <main className={'lab ' + theme + (scenario ? ' scenario' : '')}>
      <LabControls options={options} session={session} display={display} />
      <LabWarnings session={session} />
      <LabPanes options={options} session={session} display={display} />
      <div
        className={loading ? 'launch splash' : 'launch'}
        data-layout={layoutFor(index)}
        role={loading ? 'status' : undefined}
        aria-hidden={!loading}
      >
        <img src="/crane.svg" width="120" height="68" alt="Homefellow" />
        {loading && <small>{loading}</small>}
      </div>
    </main>
  )
}
