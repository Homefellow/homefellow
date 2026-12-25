import { maxCsvBytes } from './contracts/limits'
import { layer } from './sheets'
import { useRef, type DragEvent, type ClipboardEvent } from 'react'
import { FileSpreadsheet, Images } from 'lucide-react'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice, type DeviceState } from './deviceContext'
import { ImportCsv } from './contactFiles'
import { isCsv } from './contactBook'
import { mayBePhoto } from './photoFolders'
import { IncomingPictures } from './incomingPictures'
import { IncomingPhotos } from './photos'

// The file itself stays in this tab and never enters route parameters, saved
// preferences or the household log. Read only after membership and role checks.
export function receiveFiles(e: DragEvent | ClipboardEvent, d: DeviceState) {
  if (e.defaultPrevented) return
  const paste = 'clipboardData' in e
  if (
    paste &&
    (!e.clipboardData.files.length ||
      (e.target instanceof Element && e.target.closest('input,textarea,[contenteditable]')))
  )
    return
  e.preventDefault()
  if (d.shared || !d.active) return
  if (d.sheet) {
    d.alert('Close this sheet before opening a shared file.')
    return
  }
  routeFiles(d, Array.from((paste ? e.clipboardData : e.dataTransfer).files), true)
}

function routeFiles(d: DeviceState, files: File[], confirmPictures = false) {
  if (d.shared || !d.active) return
  if (files.length === 1 && isCsv(files[0])) {
    if (files[0].size > maxCsvBytes) {
      d.show('incoming', { large: true })
      return
    }
    d.show('incoming', { app: 'contacts', file: files[0] })
  } else if (files.length && files.every(mayBePhoto)) {
    d.show('incoming', confirmPictures ? { imageDrop: true, files } : { app: 'photos', files })
  } else d.alert('Choose photos or a single CSV or TSV with fictional contacts.')
}

export function Handoff() {
  const d = useDevice(),
    s = layer(d.sheet, 'incoming')
  const input = useRef<HTMLInputElement>(null)
  if (d.shared) return null
  const samplePhotos = () => d.show('incoming', { app: 'photos' })
  if (s.large)
    return (
      <Sheet title="Import CSV">
        <p>This file is too large to import. Choose a CSV up to 1 MB.</p>
      </Sheet>
    )
  const files = s.files
  if (s.imageDrop && files)
    return (
      <Sheet title="Save to Photos">
        <p>Your images haven’t been read. Only use fictional photos in this preview.</p>
        <button type="button" className="solid" onClick={() => routeFiles(d, files)}>
          Review {files.length} {files.length === 1 ? 'photo' : 'photos'}
        </button>
        <button type="button" className="soft" onClick={samplePhotos}>
          Use sample photos
        </button>
      </Sheet>
    )
  if (!s.app)
    return (
      <Sheet title="Share into Homefellow">
        <p>Use fictional photos or contacts. Nothing is saved until you choose.</p>
        <input
          hidden
          multiple
          type="file"
          accept=".csv,.tsv,text/csv,application/csv,text/comma-separated-values,text/tab-separated-values,image/*"
          aria-label="Shared files"
          ref={input}
          onChange={(e) => {
            const files = Array.from(e.currentTarget.files || [])
            e.currentTarget.value = ''
            if (files.length) routeFiles(d, files)
          }}
        />
        <button type="button" className="solid" onClick={() => input.current?.click()}>
          Choose files
        </button>
        <section className="card">
          <Row
            title="Sample households.csv"
            icon={<FileSpreadsheet />}
            note="Two fictional addresses"
            onClick={() => d.show('incoming', { app: 'contacts' })}
          />
          <Row
            title="Three sample photos"
            icon={<Images />}
            note="Sam, Jo and Biscuit"
            onClick={samplePhotos}
          />
        </section>
        <small>
          Drop or paste photos or a single CSV or TSV on a personal device with no sheet open.
        </small>
      </Sheet>
    )
  const app = s.app
  const book = app === 'contacts'
  const label = book ? 'Address book' : 'Photos'
  const title = book ? 'Import CSV' : 'Save to Photos'
  if (!d.appAccess.permitted.includes(app))
    return (
      <Sheet title={title}>
        <p>This app is unavailable here.</p>
      </Sheet>
    )
  if (!d.appAccess.has(app))
    return (
      <Sheet title={title} closeLabel="Not now">
        {d.appAccess.discoverable.includes(app) ? (
          <>
            <h2>
              {book ? 'Turn on Address book to import this file?' : 'Turn on Photos to save these?'}
            </h2>
            <p>Everyone in the household will see {label} on their personal devices.</p>
            <button
              type="button"
              className="solid"
              onClick={() => d.write('set_household_app', { app, enabled: true }, false)}
            >
              Turn on {label}
            </button>
          </>
        ) : (
          <p>A grown-up can turn on {label} in Settings.</p>
        )}
      </Sheet>
    )
  if (book && !d.adult)
    return (
      <Sheet title={title}>
        <p>A grown-up can import this file from their device.</p>
      </Sheet>
    )
  return book ? (
    <ImportCsv incoming={s.file ?? 'sample'} />
  ) : s.files ? (
    <IncomingPictures files={s.files} />
  ) : (
    <IncomingPhotos />
  )
}
