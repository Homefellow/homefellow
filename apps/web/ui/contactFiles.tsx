import { maxCsvBytes } from './contracts/limits'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Download } from 'lucide-react'
import { exportFormat, type csvImported, type csvRow } from './contracts/records'
import type { Checked } from './decode'
import { download } from './download'
import { ShareButton } from './shareActions'
import { Row } from './tableRows'
import { Choice, Field, Toggle } from './formControls'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { fields, formats, isColumn, isCsv, missing, tagName, tagsOf, where, years } from './contactBook'
import { compareFile, importDelivery, inspectFile, type ImportReview } from './contactImport'

const mapFields: Record<string, string> = {
  ...fields,
  first_name: 'First name',
  last_name: 'Last name',
  tags: 'Tags',
}

export function ExportCsv() {
  const d = useDevice()
  const [format, change] = useState<Checked<typeof exportFormat>>('shutterfly')
  const [only_complete, requireComplete] = useState(true)
  const [tag, select] = useState('')
  const [year, pick] = useState<string>(d.sheet?.year || '')
  const tags = tagsOf(d.read('contacts_list').contacts)
  const result = d.read('contacts_export_csv', {
    format,
    only_complete,
    year: year || undefined,
    tag: tag || undefined,
  })
  const file = new File([result.csv], 'address-book-' + format + '.csv', {
    type: 'text/csv;charset=utf-8',
  })
  return (
    <Sheet title="Export CSV">
      <section className="card">
        <Choice
          label="Addresses for"
          options={formats}
          value={format}
          change={(v) => {
            if (exportFormat(v)) change(v)
          }}
        />
        <Choice
          label="Tag"
          value={tag}
          change={select}
          options={[['', 'All tags'], ...tags.map((t): [string, string] => [t, tagName(t)])]}
        />
        <Choice
          label="Card list"
          value={year}
          change={pick}
          options={[['', 'All households'], ...years(d)]}
        />
        <Toggle label="Only complete addresses" on={only_complete} change={requireComplete} />
      </section>
      <p>
        {result.rows} households{result.left_out ? ' · ' + result.left_out + ' left out' : ''}
        {result.missing_address ? ' · ' + result.missing_address + ' missing an address' : ''}
      </p>
      <pre className="csvPreview">{result.csv.split('\n').slice(0, 6).join('\n')}</pre>
      <button
        className="solid"
        type="button"
        disabled={!result.rows}
        onClick={() => download(file, file.name)}
      >
        <Download />
        Download CSV
      </button>
      {!!result.rows && d.layout !== 'mac' && <ShareButton label="Share CSV" data={{ files: [file] }} />}
    </Sheet>
  )
}
const sampleCsv =
  'Name,Street,City,State,ZIP,Tags\nThe Parkers,18 Oak Lane,Springfield,IL,62704,neighbors\nThe Nguyens,63 Hill Rd,Springfield,IL,62703,friends'
async function readSheet(file: File) {
  if (!isCsv(file)) throw Error('Choose a CSV or TSV file.')
  if (file.size > 2100000) throw Error('Choose a smaller file. A CSV can contain up to 1 MB of text.')
  const bytes = new Uint8Array(await file.arrayBuffer())
  const bom = bytes[0] * 256 + bytes[1]
  if (bom === 0xfeff || bom === 0xfffe)
    return new TextDecoder(bom === 0xfeff ? 'utf-16be' : 'utf-16le').decode(bytes)
  try {
    return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes)
  } catch {
    return new TextDecoder('windows-1252').decode(bytes)
  }
}
function csvProblem(problem: string) {
  const [key, field] = problem.split(':')
  switch (key) {
    case 'no_label':
      return 'No name'
    case 'ambiguous_household':
      return 'More than one household has this name and postal code. Give them distinct names.'
    case 'too_long':
      return (mapFields[field] || 'This field') + ' is too long'
    case 'bad_date':
      return 'The date can’t be read'
    case 'bad_tag':
      return 'A tag can’t be read'
    case 'too_many_tags':
      return 'Too many tags'
    case 'duplicate_of_row':
      return 'The same household as row ' + field
    default:
      return 'Can’t be read'
  }
}
function csvStatus(row: Checked<typeof csvRow>) {
  switch (row.status) {
    case 'new':
      return 'New'
    case 'unchanged':
      return 'Already here'
    case 'previously_removed':
      return 'Removed before'
    case 'invalid':
      return 'Can’t add'
    case 'update': {
      const names: string[] = row.changes.map((name: string) => {
        if (name === 'card_year') return 'card list'
        if (name === 'restored') return 'brought back'
        return mapFields[name]?.toLowerCase() ?? name.replaceAll('_', ' ')
      })
      return 'Changes ' + new Intl.ListFormat('en', { style: 'long' }).format([...new Set(names)])
    }
  }
}
export function ImportCsv({ incoming }: { incoming?: File | 'sample' }) {
  const d = useDevice(),
    year = d.sheet?.year || d.today.slice(0, 4)
  const [csv, text] = useState(incoming === 'sample' ? sampleCsv : '')
  const [file, name] = useState(incoming === 'sample' ? 'Sample households.csv' : '')
  const [mapping, update] = useState<Record<string, string | null>>({})
  const [tag, set] = useState('')
  const [card, include] = useState(false)
  const [restore_removed, restore] = useState(false)
  const [error, fail] = useState('')
  const [report, reportResult] = useState<Checked<typeof csvImported>>()
  const [limit, show] = useState(50)
  const request = useRef(0)
  const [reading, busy] = useState(false)
  const [send] = useState(importDelivery)
  const [reviewed, review] = useState<ImportReview>()
  const args = useMemo(
    () => ({
      mapping,
      csv,
      default_tag: tag.trim() || undefined,
      year: card ? year : undefined,
      restore_removed,
    }),
    [mapping, csv, tag, card, year, restore_removed],
  )
  const { current, notice } = inspectFile(d, args)
  const preview = current?.preview
  const { changed, needsReview } = compareFile(reviewed, current)
  // A new set of options presents a new preview. A sync while the same
  // options are open needs explicit approval, even for a changed match.
  useLayoutEffect(() => {
    if (current && reviewed?.args !== args && !needsReview) review(current)
  }, [args, preview?.revision, needsReview])
  const approved = current && reviewed?.args === args && !needsReview ? reviewed : undefined
  function map(header: string, field: string) {
    const all: Record<string, string | null> = Object.fromEntries(
      Object.keys(mapFields).map((k) => [k, null]),
    )
    for (const c of preview?.columns || []) if (c.header !== header && c.field) all[c.field] = c.header
    if (field) all[field] = header
    update(all)
  }
  function input(source: string, label: string) {
    ++request.current
    busy(false)
    review(undefined)
    fail('')
    name(label)
    text(source)
    update({})
    show(50)
    restore(false)
  }
  async function choose(file?: File) {
    if (!file) return
    input('', file.name)
    busy(true)
    const mine = request.current
    try {
      const source = await readSheet(file)
      if (mine !== request.current) return
      if (!source.trim()) throw Error('This file is empty. Choose a CSV or TSV with households in it.')
      if (new TextEncoder().encode(source).byteLength > maxCsvBytes)
        throw Error('Choose a smaller file. A CSV can contain up to 1 MB of text.')
      input(source, file.name)
    } catch (e) {
      if (mine !== request.current) return
      busy(false)
      fail(e instanceof Error ? e.message : 'Could not read the file.')
    }
  }
  useEffect(() => {
    if (incoming && incoming !== 'sample') void choose(incoming)
    return () => {
      ++request.current
    }
  }, [incoming])
  const finish = () => (incoming ? d.push('contacts') : d.finish())
  if (report)
    return (
      <Sheet title="Import CSV" close={finish} dismiss={finish}>
        <h2>
          Added {report.added}, updated {report.updated}
        </h2>
        <p>
          {report.unchanged} already here · {report.invalid} couldn’t be added
          {report.restored ? ' · ' + report.restored + ' brought back' : ''}
        </p>
        <button type="button" className="solid" onClick={finish}>
          Done
        </button>
      </Sheet>
    )
  return (
    <Sheet
      title="Import CSV"
      label="Import"
      disabled={
        reading ||
        !approved ||
        !preview?.has_label ||
        !preview?.rows.length ||
        preview.counts.invalid === preview.rows.length
      }
      submit={() => {
        if (!approved || reading) return
        const r = send(d, approved)
        if (r) reportResult(r)
      }}
    >
      <p>Try the sample file or choose a fictional test address book. Data stays in this browser.</p>
      <section
        className="card stack dropZone"
        onDragOver={(e) => e.preventDefault()}
        onDrop={(e) => {
          e.preventDefault()
          if (e.dataTransfer.files.length !== 1) {
            input('', '')
            fail('Choose one CSV or TSV file at a time.')
          } else void choose(e.dataTransfer.files[0])
        }}
      >
        <button className="soft" type="button" onClick={() => input(sampleCsv, 'Sample households.csv')}>
          Try a sample CSV
        </button>
        <label className="field">
          Choose a CSV or TSV
          <input
            type="file"
            accept=".csv,.tsv,text/csv,text/tab-separated-values"
            onChange={(e) => {
              void choose(e.target.files?.[0])
              e.target.value = ''
            }}
          />
        </label>
        {file && <strong>{file}</strong>}
        {reading && <p role="status">Reading the file…</p>}
      </section>
      {(notice || error) && <p role="alert">{notice || error}</p>}
      {preview && (
        <>
          {needsReview && current && (
            <section className="card stack">
              <p role="status">
                The address book changed on another device. Check what this import will replace.
              </p>
              {changed.map((row) => (
                <div key={row.id}>
                  <strong>{row.label}</strong>
                  {row.changes.filter(isColumn).map((key) => (
                    <p key={key}>
                      {fields[key]} · {current.contacts.get(row.id ?? '')?.[key] || 'Empty'} →{' '}
                      {row.fields[key] || (key === 'verified_on' ? 'Date in file' : 'Empty')}
                    </p>
                  ))}
                </div>
              ))}
              <button type="button" className="soft" onClick={() => review(current)}>
                Use this preview
              </button>
            </section>
          )}
          <h2>
            {preview.counts.new} new · {preview.counts.update} to update
          </h2>
          <small>
            {preview.counts.unchanged} already here · {preview.counts.previously_removed} removed before
            · {preview.counts.invalid} can’t be added
          </small>
          <div className="card">
            <h3>Columns</h3>
            {preview.columns.map((c) => (
              <Choice
                key={c.column}
                label={c.header || 'Column ' + (c.column + 1)}
                value={c.field ?? ''}
                change={(field) => map(c.header, field)}
                options={[['', 'Leave out'], ...Object.entries(mapFields)]}
              />
            ))}
          </div>
          {!preview.has_label && <p className="danger">Choose a column with a name.</p>}
          <Field label="Tag for everyone" value={tag} change={set} />
          <Toggle label={'Put everyone on the ' + year + ' card list'} on={card} change={include} />
          {(preview.counts.previously_removed > 0 || restore_removed) && (
            <Toggle label="Bring back removed households" on={restore_removed} change={restore} />
          )}
          <section className="card">
            <h3>Households</h3>
            {preview.rows.slice(0, limit).map((r) => (
              <Row
                key={r.row}
                title={r.label || 'Row ' + r.row}
                note={[
                  where(r.fields),
                  csvStatus(r),
                  r.problems.length ? r.problems.map(csvProblem).join(' · ') : missing(r),
                ]
                  .filter(Boolean)
                  .join(' · ')}
              />
            ))}
            {preview.rows.length > limit && (
              <button type="button" onClick={() => show(limit + 50)}>
                Show more
              </button>
            )}
          </section>
        </>
      )}
    </Sheet>
  )
}
