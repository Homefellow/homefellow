import { useLayoutEffect, useRef, useState } from 'react'
import { Field } from './formControls'
import { Row } from './tableRows'
import { exampleModel, extraModels } from './equipmentCatalog'
import additional from '../../../assets/lists/vpic-left-out.txt'

type Choose = (name: string, body?: string) => void

function focusHeading(node: HTMLElement | null) {
  node?.focus({ preventScroll: true })
  node?.scrollIntoView({ block: 'start' })
}

// The demo stays local. Only its two example numbers have a model
// response. The actual VIN check, make and year work for any number.
export function FindExampleModel({ vin, make, choose }: { vin: string; make: string; choose: Choose }) {
  const [miss, failed] = useState(false)
  function find() {
    const listed = exampleModel(vin, make)
    if (listed) choose(listed.name, listed.body)
    else failed(true)
  }
  return (
    <section className="card stack smallGap">
      <small>Look up a model locally for the demo’s two example VINs.</small>
      <button type="button" className="soft" onClick={find}>
        Find the model
      </button>
      {miss && (
        <small ref={focusHeading} tabIndex={-1} role="status">
          No local match. Choose the model below or type it in.
        </small>
      )}
    </section>
  )
}

export function MoreModels({ make, choose }: { make: string; choose: Choose }) {
  const [open, show] = useState(false)
  const [results, found] = useState<string[]>()
  const [filter, edit] = useState('')
  const trigger = useRef<HTMLButtonElement>(null)
  const returning = useRef(false)
  const heading = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => {
    if (open) focusHeading(heading.current)
    else if (returning.current) trigger.current?.focus()
  }, [open, results])
  if (!open)
    return (
      <button ref={trigger} type="button" className="chip" onClick={() => show(true)}>
        Search more
      </button>
    )
  const list = results?.filter((name) => name.toLowerCase().includes(filter.toLowerCase().trim()))
  return (
    <section className="card stack smallGap" aria-label="More models">
      {!results ? (
        <>
          <p ref={heading} tabIndex={-1}>
            Search NHTSA’s local list for {make} beyond the bundled models? Nothing is sent.
          </p>
          <div className="wrap">
            <button type="button" className="solid" onClick={() => found(extraModels(make, additional))}>
              Search
            </button>
            <button
              type="button"
              className="chip"
              onClick={() => {
                returning.current = true
                show(false)
              }}
            >
              Not now
            </button>
          </div>
        </>
      ) : (
        <>
          <p ref={heading} tabIndex={-1} role="status">
            {results.length
              ? 'More for ' + make + ', including trims and commercial vehicles'
              : 'Nothing more for ' + make + '. You can type a model instead.'}
          </p>
          {results.length > 8 && <Field label="Filter additional models" value={filter} change={edit} />}
          {list?.map((name) => (
            <Row key={name} title={name} note="From the local vPIC list" onClick={() => choose(name)} />
          ))}
          {!!results.length && !list?.length && (
            <small>No match. Clear the filter or type a model.</small>
          )}
        </>
      )}
    </section>
  )
}
