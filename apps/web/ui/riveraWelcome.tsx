import { useLayoutEffect, useRef, useState } from 'react'
import { useCloseRequest } from './androidBack'
import {
  ArrowRight,
  CalendarDays,
  ChevronLeft,
  CircleCheck,
  Film,
  IceCreamCone,
  Link2,
  Sparkles,
  Star,
} from 'lucide-react'

const chapters = [
  {
    art: 'norasam',
    caption: 'Nora & Dad',
    alt: 'Sam and his daughter Nora sharing a look at the breakfast table.',
    title: 'Meet Sam',
    text: 'You’ll explore as Sam, dad to Eli and Nora. He can name a movie from three notes on the piano. Remembering the swim bag takes a little help.',
    detail: (
      <>
        <CircleCheck />
        <span>
          <small>Sam’s to-do · Today</small>Pack Eli’s swim bag
        </span>
      </>
    ),
  },
  {
    art: 'joeli',
    caption: 'Mom & Eli',
    alt: 'Jo at the kitchen table with her son Eli.',
    title: 'Meet Jo',
    text: 'Jo, the kids’ mom, keeps track of school dates. She’s put parent-teacher night on the family calendar so Sam can see it too.',
    detail: (
      <>
        <CalendarDays />
        <span>
          <small>Family calendar · 6 pm</small>Parent-teacher evening
        </span>
      </>
    ),
  },
  {
    art: 'children',
    caption: 'Breakfast for Biscuit',
    alt: 'Eli pours breakfast into Biscuit’s bowl while Nora laughs.',
    title: 'Eli & Nora',
    text: 'Eli, 8, feeds Biscuit. Nora, 5, sets the table. If they both make their beds too, they’ll each earn enough stars for a reward.',
    detail: (
      <div className="riveraRewards">
        <div>
          <Film /> Eli · Movie night{' '}
          <strong>
            12 / 15 <Star />
          </strong>
        </div>
        <div>
          <IceCreamCone /> Nora · Ice cream{' '}
          <strong>
            8 / 10 <Star />
          </strong>
        </div>
      </div>
    ),
  },
  {
    art: 'biscuit',
    caption: 'Five more minutes',
    alt: 'Biscuit, the family spaniel, resting beside a pair of yellow boots.',
    title: 'And Biscuit',
    text: 'Biscuit gets a trim every eight weeks. Jo usually books it. If Sam needs to call, he can ask Homefellow for the number.',
    detail: (
      <>
        <Sparkles />
        <span>
          <small>Ask Homefellow</small>“What’s the number for Biscuit’s groomer?”
        </span>
      </>
    ),
  },
  {
    art: 'breakfast',
    caption: 'The Riveras',
    alt: 'The Riveras gathered in their kitchen, with Biscuit hoping for a bite.',
    title: 'The week ahead',
    text: 'Eli’s class is off to the Science Museum. Try moving his field trip in the calendar. The reminder to pack his lunch moves with it.',
    detail: (
      <>
        <Link2 />
        <span>
          <small>Day before Eli’s field trip</small>Pack a lunch for Eli
        </span>
      </>
    ),
  },
]

export function RiveraWelcome({
  close,
  enter,
  android,
}: {
  close: () => void
  enter: () => void
  android: boolean
}) {
  const [index, setIndex] = useState(0)
  const chapter = chapters[index]
  const last = index === chapters.length - 1
  const region = useRef<HTMLElement>(null)
  const body = useRef<HTMLDivElement>(null)
  const pointer = useRef<{ id: number; x: number; y: number } | undefined>(undefined)
  useLayoutEffect(() => {
    region.current?.focus({ preventScroll: true })
  }, [])
  useLayoutEffect(() => {
    body.current?.scrollTo(0, 0)
  }, [index])
  const back = () => (index === 0 ? close() : setIndex(index - 1))
  useCloseRequest(android, back)
  return (
    <section
      className="riveraWelcome"
      role="region"
      aria-roledescription="carousel"
      aria-label="Meet the Riveras"
      ref={region}
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.ctrlKey || e.metaKey || e.altKey) return
        if (e.key === 'Escape') android ? back() : close()
        else if (e.key === 'ArrowLeft') back()
        else if (e.key === 'ArrowRight' && !last) setIndex(index + 1)
        else return
        e.preventDefault()
      }}
      onPointerDown={(e) => {
        if (!e.isPrimary || e.button !== 0 || (e.target as Element).closest('button')) return
        pointer.current = { id: e.pointerId, x: e.clientX, y: e.clientY }
        e.currentTarget.setPointerCapture(e.pointerId)
      }}
      onPointerCancel={() => {
        pointer.current = undefined
      }}
      onPointerUp={(e) => {
        const start = pointer.current
        if (start?.id !== e.pointerId) return
        pointer.current = undefined
        const dx = e.clientX - start.x
        if (Math.abs(dx) < 45 || Math.abs(dx) < 1.5 * Math.abs(e.clientY - start.y)) return
        if (dx > 0 && index > 0) setIndex(index - 1)
        if (dx < 0 && !last) setIndex(index + 1)
      }}
    >
      <figure className="riveraPrint">
        <div className="riveraPainting">
          {chapters.map(
            ({ art, alt }, i) =>
              Math.abs(i - index) <= 1 && (
                <img
                  key={art}
                  src={'/art/riveras/' + art + '.webp'}
                  alt={alt}
                  draggable={false}
                  aria-hidden={i !== index}
                  fetchPriority={i === index ? 'high' : 'low'}
                />
              ),
          )}
        </div>
        <figcaption aria-hidden="true">{chapter.caption}</figcaption>
      </figure>
      <div className="riveraControls">
        <button type="button" aria-label="Back" onClick={back}>
          <ChevronLeft />
        </button>
        <span>The Riveras</span>
        {!last && (
          <button type="button" onClick={enter}>
            Skip intro
          </button>
        )}
      </div>
      <div className="riveraBody" ref={body} aria-live="polite" aria-atomic="true">
        <div key={chapter.art} className="riveraChapter">
          <span className="srOnly">
            {index + 1} of {chapters.length}
          </span>
          <h1>{chapter.title}</h1>
          <p>{chapter.text}</p>
          <div className="riveraDetail">{chapter.detail}</div>
        </div>
      </div>
      <div className="riveraFoot">
        <div className="riveraDots" aria-hidden="true">
          {chapters.map(({ art }, i) => (
            <i key={art} className={i === index ? 'here' : ''} />
          ))}
        </div>
        <button type="button" className="solid" onClick={() => (last ? enter() : setIndex(index + 1))}>
          {last ? 'Open Homefellow' : 'Next'}
          <ArrowRight />
        </button>
      </div>
    </section>
  )
}
