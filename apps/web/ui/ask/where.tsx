import { useEffect, useRef, useState } from 'react'
import { MessageSquare } from 'lucide-react'
import { Row } from '../tableRows'
import { Toggle, Field } from '../formControls'
import { useDevice } from '../deviceContext'
import { offeredHub, selectedHub, throughHub } from './hub'
import { conversation, type useModel } from './controller'
import { addressAsUsed, computerExample, computerPreference, usingComputer } from './computer'

type Model = ReturnType<typeof useModel>
type Options = { model: Model; computer: boolean; show: (computer: boolean) => void }

export function Where({ model, computer, show }: Options) {
  const d = useDevice()
  const talk = conversation(d)
  const change = (on: boolean) => {
    if (talk.queued) talk.finishDownload()
    talk.openSetup(false)
    if (!on) d.setPref(computerPreference, '')
    show(on)
  }
  return (
    <section className="card stack smallGap">
      <h3>Where Ask runs</h3>
      <div className="askModels" role="group" aria-label="Where Ask runs">
        <button type="button" aria-pressed={!computer} onClick={() => change(false)}>
          On this browser
        </button>
        <button
          type="button"
          aria-pressed={computer}
          disabled={!!model.controller}
          onClick={() => change(true)}
        >
          A computer at home
        </button>
      </div>
      {offeredHub(d) && (
        <>
          <Toggle
            label="Ask through Home hub"
            on={!!selectedHub(d)}
            change={(on) => {
              if (talk.queued) talk.finishDownload()
              talk.openSetup(false)
              d.setPref(throughHub, on)
            }}
          />
          <small>
            New chats look up records on your home hub. They can’t change anything. Chats started on this
            device stay here.
          </small>
          <small>
            This temporary hub uses the model you choose on this browser. Keep this tab open. Reloading
            clears the example and its questions.
          </small>
        </>
      )}
      <Row title="How Ask works" icon={<MessageSquare />} onClick={() => d.show('askHelp')} />
    </section>
  )
}

export function Computer({
  model: m,
  open,
  setup,
}: {
  model: Model
  open: () => void
  setup: () => void
}) {
  const d = useDevice()
  const talk = conversation(d)
  const using = usingComputer(d, m.release.model)
  const [address, setAddress] = useState(using ? computerExample : '')
  const [name, setName] = useState(using ? m.release.model : '')
  const [result, report] = useState('')
  const [working, busy] = useState(false)
  const current = useRef<AbortController | null>(null)
  const used = addressAsUsed(address)
  const names = d.groups.people
    .filter((p) => !p.left)
    .map((p) => p.name)
    .slice(0, 4)
  const correct = used === computerExample && name.trim() === m.release.model
  const cancel = () => {
    current.current?.abort()
    current.current = null
  }
  useEffect(() => cancel, [d.status.device])
  useEffect(() => {
    if (!d.active) {
      cancel()
      busy(false)
    }
  }, [d.active])
  function edit(next: string, set: (s: string) => void) {
    report('')
    set(next)
  }
  async function test() {
    if (!used) {
      report('Check the address. Use http:// or https:// without a password.')
      return
    }
    if (used !== computerExample) {
      report('This preview can only reach the example computer. Nothing was sent to that address.')
      return
    }
    if (!correct) {
      report('Check the model name. This example uses ' + m.release.model + '.')
      return
    }
    if (!m.ready) {
      report('Get the model on this browser before testing the example.')
      return
    }
    const c = (current.current = new AbortController())
    busy(true)
    report('')
    try {
      const seconds = await talk.testComputer(c)
      if (!c.signal.aborted) {
        d.setPref(computerPreference, m.release.model)
        report('It answered in ' + seconds.toFixed(1) + ' s.')
      }
    } catch {
      if (current.current === c)
        report('Couldn’t reach the example computer. Check the model and try again.')
    } finally {
      if (current.current === c) {
        current.current = null
        busy(false)
      }
    }
  }
  return (
    <section className="card stack" aria-label="Computer at home">
      <h3>Computer at home</h3>
      <p>
        Try a local example with {m.release.model}. This preview uses the browser’s model and never
        contacts the address you enter.
      </p>
      <button
        type="button"
        className="soft"
        disabled={working}
        onClick={() => {
          setAddress(computerExample.slice(0, -3))
          edit(m.release.model, setName)
        }}
      >
        Use example
      </button>
      <Field
        label="Address"
        placeholder="For example, https://computer.example"
        type="url"
        value={address}
        disabled={working}
        change={(s) => edit(s, setAddress)}
      />
      <Field
        label="Model"
        placeholder="Model name"
        value={name}
        disabled={working}
        change={(s) => edit(s, setName)}
      />
      {used && used !== address.trim() && <small>Ask will use {used}</small>}
      <small>
        A home computer would receive your question, household names
        {names.length ? ' including ' + names.join(', ') : ''} and whatever Ask looks up. The test uses a
        one-word request with no household details.
      </small>
      {working ? (
        <button
          type="button"
          className="soft"
          onClick={() => {
            cancel()
            busy(false)
            report('Test stopped.')
          }}
        >
          Stop test
        </button>
      ) : (
        <button
          type="button"
          className="solid"
          disabled={
            !address.trim() ||
            !name.trim() ||
            !!m.speaking ||
            !!m.controller ||
            !!m.queued ||
            m.switching ||
            !m.checked
          }
          onClick={() => void test()}
        >
          Test
        </button>
      )}
      {(working || result) && <p role="status">{working ? 'Testing…' : result}</p>}
      {!m.ready && (
        <button type="button" className="soft" onClick={setup}>
          Set up on this browser
        </button>
      )}
      {using && m.ready && (
        <>
          <small>Ask uses the example computer on this device.</small>
          <button type="button" className="soft" disabled={working} onClick={open}>
            Open Ask
          </button>
        </>
      )}
    </section>
  )
}
