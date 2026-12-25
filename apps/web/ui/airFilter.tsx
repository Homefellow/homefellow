import type { Layer } from './sheets'
import { useState } from 'react'
import { Wind } from 'lucide-react'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice, type DeviceState } from './deviceContext'
import { applianceStep, filterUnits, itemName } from './household'
import type { Fact } from './factValues'

// Never manufacture a stand-alone filter or guess which of two units it fits.
function editor(d: DeviceState, id: string): Extract<Layer, { name: 'fact' }> | undefined {
  try {
    const { page } = d.read('entity_page', { entity: id, today: d.today })
    const fact = [...page.typed, ...page.typed_unfilled].find((f: Fact) => f.id === 'filter_size')
    if (fact && !page.left) return { name: 'fact', id, f: fact }
  } catch {
    // A refresh or a removal can race the choice. Keep the unit picker usable.
  }
}
export function airFilterRoute(
  d: DeviceState,
  area?: string,
): Extract<Layer, { name: 'airFilter' | 'fact' }> {
  const units = filterUnits(d)
  const unit = units.length === 1 ? units[0] : undefined
  return (unit && editor(d, unit.id)) ?? { name: 'airFilter', area, retry: unit?.id }
}
export function showAirFilter(d: DeviceState, area?: string) {
  const { name, ...options } = airFilterRoute(d, area)
  d.show(name, options)
}
export function AirFilterSheet() {
  const d = useDevice()
  const units = filterUnits(d)
  const [failed, setFailed] = useState<string | undefined>(d.sheet?.retry)
  function choose(id: string) {
    const target = editor(d, id)
    if (!target) return setFailed(id)
    const { name, ...options } = target
    d.show(name, options)
  }
  function start(kind: string) {
    d.show('add', { step: applianceStep(kind), draft: { kind }, area: d.sheet?.area })
  }
  return (
    <Sheet title="Air filter" closeLabel="Cancel">
      {units.length ? (
        <>
          <h2>Which unit takes this filter?</h2>
          <section className="card">
            {units.map((p) => (
              <Row
                key={p.id}
                title={itemName(p)}
                note={[p.make, p.model].filter(Boolean).join(' ')}
                icon={<Wind />}
                onClick={() => choose(p.id)}
              />
            ))}
          </section>
          {failed && units.some((p) => p.id === failed) && (
            <button type="button" onClick={() => choose(failed)}>
              Couldn’t load the filter. Try again
            </button>
          )}
        </>
      ) : (
        <>
          <p>Add the unit first so you’ll know which filter fits it.</p>
          <section className="card">
            <Row title="Add a furnace" onClick={() => start('furnace')} />
            <Row title="Add an air conditioner" onClick={() => start('air_conditioner')} />
          </section>
        </>
      )}
    </Sheet>
  )
}
