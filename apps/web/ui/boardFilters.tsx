import { type DeviceState, type Entity, useDevice } from './deviceContext'
import { Face } from './faces'

// TodayBoard uses the household order until there is a chore chart.
// Then the grown-ups precede the children in chart order, followed by pets.
function boardPeople(d: DeviceState) {
  const { people, animals } = d.groups
  const children = d.appAccess.has('chores') ? d.read('chores', { on: d.today }).chores.children : []
  if (!children.length) return [...people, ...animals]
  const order = new Map(children.map(({ child }, i) => [child, i]))
  const rank = (p: Entity) => (p.kind === 'child' ? (order.get(p.id) ?? children.length) : -1)
  return [...people].sort((a, b) => rank(a) - rank(b)).concat(animals)
}
export function Filters() {
  const d = useDevice()
  const board = d.android && d.route.name === 'today'
  const people = (board ? boardPeople(d) : d.family).filter(
    (p) =>
      p.lives_here !== false &&
      !p.left &&
      (d.layout !== 'mac' || d.route.name !== 'today' || p.entity_type === 'person'),
  )
  return (
    <div className="filters peopleFilters">
      {[{ id: '', name: 'All' }, ...people].map((p) => (
        <button
          key={p.id}
          className="chip"
          aria-pressed={p.id === d.filter}
          onClick={() => d.setFilter(d.filter === p.id ? '' : p.id)}
        >
          {p.id && <Face who={p} size={d.shared ? 32 : board ? 20 : 22} ring={!board} />}
          {p.name}
        </button>
      ))}
    </div>
  )
}
