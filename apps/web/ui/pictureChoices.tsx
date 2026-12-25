import { SymbolIcon } from './places'

const icons = ['cart', 'basket', 'box', 'bag', 'gift', 'home', 'list']
export function PictureChoices({
  selected,
  choose,
  items = icons,
  labels = {},
}: {
  selected: string
  choose: (val: string) => void
  items?: string[]
  labels?: Record<string, string>
}) {
  return (
    <div className="stack smallGap">
      <h3>Picture</h3>
      <div className="wrap symbols">
        {items.map((pic) => (
          <button
            type="button"
            className="chip"
            aria-pressed={pic === selected}
            aria-label={labels[pic] ?? 'Picture ' + pic}
            key={pic}
            onClick={() => choose(pic)}
          >
            <SymbolIcon name={pic} />
          </button>
        ))}
      </div>
    </div>
  )
}
