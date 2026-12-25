import { useState } from 'react'
import { Copy } from 'lucide-react'
import { Row } from '../tableRows'
import { useDevice } from '../deviceContext'
import type { ChatLine, TrailItem } from './trail'
import type { Run } from './activity'

const seconds = (ms: number) => (ms / 1000).toFixed(1) + ' s'
function label(row: TrailItem) {
  return [
    row.lookup + (row.args ? ' ' + row.args : ''),
    row.found ? 'found' : 'found nothing',
    row.matched,
    row.ms != null ? row.ms + ' ms' : '',
    row.rows != null ? row.rows + (row.rows === 1 ? ' row' : ' rows') : '',
  ]
    .filter(Boolean)
    .join(' · ')
}
function details(run?: Run) {
  if (!run?.model) return []
  const rounds = run.timings || []
  return [
    run.model,
    run.elapsed != null ? seconds(run.elapsed) + (run.recorded ? ' playback' : ' total') : undefined,
    ...rounds.map((r, i) =>
      [
        'Call ' + (i + 1),
        r.cache_n + ' reused',
        r.prompt_n + ' prompt tokens in ' + seconds(r.prompt_ms),
        r.predicted_n + ' generated in ' + seconds(r.predicted_ms),
      ].join(' · '),
    ),
    ...(run.recorded ? ['Recorded calls · ' + run.recorded.map(seconds).join(', ')] : []),
  ].filter((measurement) => measurement !== undefined)
}

export function Working({
  line,
  question,
  run,
  menu = false,
}: {
  line: ChatLine
  question?: string
  run?: Run
  menu?: boolean
}) {
  const d = useDevice()
  const [select, show] = useState(false)
  if (d.shared || !d.active || !d.pref('testing.askWorking', false)) return null
  const measurements = [...details(run), ...(line.timings ? [line.timings] : [])]
  const lookups = line.looked_up.map(label)
  const trace = [question, ...measurements, ...lookups, line.text, line.ending]
    .filter(Boolean)
    .join('\n')
  async function copy() {
    try {
      await navigator.clipboard.writeText(trace)
      if (menu) d.close()
      d.alert('Copied')
    } catch {
      show(true)
    }
  }
  return (
    <div className="askWorking stack smallGap">
      {!menu && (
        <>
          {lookups.map((text, i) => (
            <code key={i}>{text}</code>
          ))}
          {measurements.map((text, i) => (
            <small key={i}>{text}</small>
          ))}
        </>
      )}
      <Row icon={<Copy />} title="Copy the workings" onClick={() => void copy()} />
      {select && (
        <label>
          Select and copy this trace
          <textarea
            aria-label="Workings"
            readOnly
            value={trace}
            rows={6}
            onFocus={(e) => e.currentTarget.select()}
          />
        </label>
      )}
    </div>
  )
}
