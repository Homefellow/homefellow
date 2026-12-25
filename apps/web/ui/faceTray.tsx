import { useRef, useState, useLayoutEffect, type ReactNode, type CSSProperties } from 'react'
import { Grid3X3, Check } from 'lucide-react'
import tokens from '../../../assets/design/tokens.json'
import { Face, colour, initial as firstLetter, type PortraitSubject } from './faces'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { trayFaces, groupedFaces, type Portrait } from './faceCatalog'
import { SamplePictures, type PortraitOptions } from './fitPicture'

type Pick = (id: string) => void
export type PortraitChange = { picture?: string | null; colour?: string }
export type FaceChoices = {
  current?: string
  first?: string
  pick: Pick
}

function PaintedTile({ face, current, pick }: { face: Portrait; current?: string; pick: Pick }) {
  return (
    <button
      className="portraitTile"
      type="button"
      aria-pressed={current === face.id}
      onClick={() => pick(face.id)}
      aria-label={face.label}
      title={face.label}
    >
      <Face who={{ picture: face.id }} size={56} ring={false} />
    </button>
  )
}

export function AllFaces({ choices, close }: { choices: FaceChoices; close: () => void }) {
  const { first, current, pick } = choices
  function choose(id: string) {
    pick(id)
    close()
  }
  return (
    <Sheet title="All faces" close={close} closeLabel="Cancel">
      <div className="stack allFaces">
        {groupedFaces(first).map(({ title, items }) => (
          <section key={title} className="stack smallGap">
            <h2>{title}</h2>
            <div>
              {items.map((f) => (
                <PaintedTile key={f.id} face={f} current={current} pick={choose} />
              ))}
            </div>
          </section>
        ))}
      </div>
    </Sheet>
  )
}

export function Faces({
  member,
  update,
  photos,
  automatic,
  browse,
  used,
  self,
  android,
  oneRow = false,
  heading = 'Picture',
  headingTag: Heading = 'h3',
}: {
  member: PortraitSubject
  update: (patch: PortraitChange) => void
  photos: PortraitOptions
  automatic?: { active: boolean; choose: () => void }
  browse?: (options: FaceChoices) => void
  used?: Set<string>
  self?: boolean
  android?: boolean
  oneRow?: boolean
  heading?: ReactNode
  headingTag?: 'h2' | 'h3'
}) {
  const d = useDevice()
  const mac = photos.mac ?? d?.layout === 'mac'
  const short = oneRow && mac
  const type = member.entity_type ?? member.type ?? 'person'
  const kind = (type === 'person' ? (member.role ?? member.group ?? member.kind) : member.kind) ?? ''
  const current = member.picture ?? undefined
  const picked = automatic?.active ? null : member.colour
  const initial = useRef(current)
  const [limit, restrict] = useState<number>()
  const tray = useRef<HTMLDivElement>(null)
  // A Mac add form fits a single row between fields. The other trays
  // wrap on Mac or scroll sideways over two rows on a touch device.
  useLayoutEffect(() => {
    const box = tray.current
    if (!box || !short) return
    const measure = () => restrict(Math.max(1, Math.floor((box.clientWidth + 12) / (84 + 12)) - 3))
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    return () => observer.disconnect()
  }, [short])
  const { items, first } = trayFaces({
    type,
    kind,
    initial: initial.current,
    current,
    used,
    mac,
    android: android ?? !!d?.android,
    limit: short ? limit : undefined,
  })
  const letter = mac && type === 'animal' ? 'A paw' : self ? 'Your letter' : 'Their letter'
  const pick = (picture: string | null) => update({ picture })
  function all() {
    const choices = { current, first, pick }
    if (browse) browse(choices)
    else d.show('allFaces', { choices })
  }
  useLayoutEffect(() => {
    const box = tray.current
    if (!box || !current || mac) return
    const selected = box.querySelector<HTMLElement>('[aria-pressed=true]')
    if (
      selected &&
      (selected.offsetLeft < box.scrollLeft ||
        selected.offsetLeft + selected.offsetWidth > box.scrollLeft + box.clientWidth)
    )
      box.scrollLeft = selected.offsetLeft + selected.offsetWidth / 2 - box.clientWidth / 2
  }, [current, mac])
  return (
    <>
      {heading && <Heading>{heading}</Heading>}
      <SamplePictures
        {...photos}
        tray={(tile) => (
          <div
            ref={tray}
            className={'facePicker' + (short ? ' oneRow' : '')}
            role="group"
            aria-label="Choose a picture"
            style={{ '--columns': Math.ceil((items.length + 3) / 2) } as CSSProperties}
          >
            {tile}
            <button
              type="button"
              className="trayCaption"
              aria-pressed={!current}
              aria-label={
                mac && type === 'person' ? firstLetter(member.name || '?') + ' ' + letter : letter
              }
              onClick={() => pick(null)}
            >
              <Face who={{ ...member, entity_type: type, picture: null }} size={56} ring={false} />
              {mac && <span>{' ' + letter}</span>}
            </button>
            {items.map((f) => (
              <PaintedTile key={f.id} current={current} face={f} pick={pick} />
            ))}
            <button className="trayCaption" type="button" onClick={all}>
              <span className="traySymbol">
                <Grid3X3 aria-hidden />
              </span>
              <span>All faces</span>
            </button>
          </div>
        )}
      />
      {['person', 'animal'].includes(type) && (
        <>
          <Heading>Colour</Heading>
          <div className="wrap faceColours">
            {automatic && (
              <button
                type="button"
                className="chip"
                aria-pressed={automatic.active}
                onClick={automatic.choose}
              >
                Automatic
              </button>
            )}
            {Object.keys(tokens.person).map((c) => (
              <button
                key={c}
                type="button"
                aria-label={c}
                aria-pressed={picked === c}
                className="swatch"
                style={colour(c)}
                onClick={() => update({ colour: c })}
              >
                {picked === c && <Check aria-hidden />}
              </button>
            ))}
          </div>
        </>
      )}
    </>
  )
}
