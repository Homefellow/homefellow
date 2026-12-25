import { useState } from 'react'
import { ExternalLink } from 'lucide-react'
import { useDevice } from './deviceContext'
import large from './ask/release.json'
import compact from './ask/compact.json'

const fonts = [
  ['Gloock', 'art/fonts/OFL-gloock.txt'],
  ['Onest', 'art/fonts/OFL-onest.txt'],
]
const libraries = [
  ['Browser WASI shim', 'WASI-LICENSE.txt'],
  ['fflate', 'ZIP-LICENSE.txt'],
  ['Homefellow Rust core (MIT)', 'homefellow-license.txt'],
  ['Homefellow Rust core (Apache 2.0)', 'ask/model-license.txt'],
  ['oi-kit-agent and oi-kit-provider-types', 'ask/model-license.txt'],
  ['Wllama and Wllama compatibility runtime', 'ask/runtime-license.txt'],
  ['Noble hashes', 'ask/hash-license.txt'],
  ['React', 'react-license.txt'],
  ['Lucide', 'lucide-license.txt'],
  ['ZXing WASM', 'reader/code-license.txt'],
  ['ZXing-C++ and its WebAssembly bindings', 'ask/model-license.txt'],
  ['Tesseract.js Core', 'reader/text-license.txt'],
  ['English text recognition package', 'english-package.txt'],
]

function LicenceLink({ title, file }: { title: string; file: string }) {
  return (
    <a className="line" href={'/' + file} target="_blank" rel="noreferrer">
      {title}
      <ExternalLink aria-hidden />
    </a>
  )
}

function Font({ name, file }: { name: string; file: string }) {
  const [open, show] = useState(false)
  const [text, set] = useState('')
  const [error, fail] = useState(false)
  async function toggle() {
    show(!open)
    if (open || text) return
    fail(false)
    try {
      const source = await fetch('/' + file, { redirect: 'error' })
      if (!source.ok) throw Error()
      set((await source.text()).replaceAll('\r', ''))
    } catch {
      fail(true)
    }
  }
  return (
    <section className="stack smallGap">
      <button type="button" className="row" aria-expanded={open} onClick={() => void toggle()}>
        <span className="grow">
          {name}
          <small>SIL Open Font License 1.1</small>
        </span>
        <span>{open ? 'Hide' : 'Read'}</span>
      </button>
      {open && (
        <div className="stack fontLicence">
          {error ? (
            <small role="status">Couldn’t load the licence. Close it and try again.</small>
          ) : !text ? (
            <small role="status">Opening…</small>
          ) : (
            text.split(/\n\s*\n/).map((part, i) => {
              const lines = part
                .trim()
                .split('\n')
                .map((s) => s.trim())
                .filter((s) => s && !/^[-=*_]+$/.test(s))
              const header =
                lines.length && /^[A-Z][A-Z &]+(?: Version .*)?$/.test(lines[0]) ? lines.shift() : null
              return (
                <div key={i}>
                  {header && <strong>{header}</strong>}
                  {lines.length > 0 && <p>{lines.join(' ')}</p>}
                </div>
              )
            })
          )}
          <LicenceLink title={'Open ' + name + ' licence'} file={file} />
        </div>
      )}
    </section>
  )
}

export function Licences() {
  const mac = useDevice().layout === 'mac'
  return (
    <>
      <section className="card stack">
        <h3>Ask models</h3>
        {[large, compact].map((m) => (
          <div className="stack smallGap" key={m.model}>
            <LicenceLink title={m.model} file="ask/model-license.txt" />
            <small>{m.notice}</small>
          </div>
        ))}
      </section>
      <section className="card stack">
        <h3>Fonts</h3>
        {fonts.map(([title, file]) =>
          mac ? (
            <Font key={title} name={title} file={file} />
          ) : (
            <div className="stack smallGap" key={title}>
              <LicenceLink title={title} file={file} />
              <small>SIL Open Font License 1.1</small>
            </div>
          ),
        )}
      </section>
      <section className="card stack">
        <h3>Browser libraries</h3>
        {libraries.map(([title, file]) => (
          <LicenceLink key={title} title={title} file={file} />
        ))}
      </section>
    </>
  )
}
