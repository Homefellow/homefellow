import { address } from './hubAccess'
import { decode } from './decode'
import { removalTarget } from './sheets'
import { Server } from 'lucide-react'
import { Choice, Toggle } from './formControls'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import type { Reply } from './contracts'

const switches = [
  ['lists', 'Lists', 'Can add to lists and tick them off'],
  ['calendars', 'Calendars', 'Can keep subscribed calendars up to date'],
  ['todos', 'To-dos', 'Can add and tick to-dos'],
  ['home', 'Home details', 'Can add details and notes'],
] as const
export function HubSettings({ member }: { member: Reply<'devices'>['devices'][number] }) {
  const d = useDevice()
  const device = member.device
  return (
    <Sheet title={member.name || 'Home hub'}>
      <section className="card">
        <Row
          title="Always-on Homefellow"
          note="Simulated device in this temporary household"
          icon={<Server />}
        />
      </section>
      {d.adult && (
        <section className="card">
          <h3>What it can do</h3>
          {switches.map(([key, label, note]) => (
            <Toggle
              key={key}
              label={label}
              note={note}
              on={member.node_writes[key]}
              change={(value) =>
                d.write(
                  'set_node_settings',
                  { device, change: { ['write_' + key]: value } },
                  'Home hub permissions saved',
                )
              }
            />
          ))}
          <small>It never removes anything.</small>
        </section>
      )}
      <section className="card stack smallGap">
        <h3>Home hub address</h3>
        <p>
          Choose a local example for the home library in Photos and the hub option in Ask. This choice
          stays on this device. This preview doesn’t contact a real hub.
        </p>
        <Choice
          label="Address"
          options={[
            ['', 'Not set'],
            ['example', 'Example hub'],
            ['albums', 'Albums only'],
            ['unavailable', 'Offline example'],
          ]}
          value={address(d, device)}
          change={(value) => d.setPref('library.' + device, value)}
        />
        {address(d, device) && (
          <small>
            {address(d, device) === 'unavailable'
              ? 'The offline example shows what happens when the library is unreachable.'
              : address(d, device) === 'albums'
                ? 'Search these albums by year and favorites. This example has no people or word search.'
                : d.appAccess.has('photos')
                  ? 'Look for Home library in Photos.'
                  : 'Turn on Photos for this household to see the library.'}
          </small>
        )}
      </section>
      {d.adult && (
        <button
          type="button"
          className="danger"
          onClick={() => d.show('removeDevice', { p: decode(removalTarget, member) })}
        >
          Remove {member.name}
        </button>
      )}
    </Sheet>
  )
}
