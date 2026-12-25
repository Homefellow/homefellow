import { Drawing } from './vehicles'
import type { CSSProperties } from 'react'
import {
  Flame,
  Wind,
  AlarmSmoke,
  Microwave,
  Refrigerator,
  WashingMachine,
  Shirt,
  CookingPot,
  BatteryFull,
  Zap,
  Sun,
  PawPrint,
  Bath,
  type LucideIcon,
} from 'lucide-react'
import { scenario } from './store'
import tokens from '../../../assets/design/tokens.json'
import { paintedFace } from './faceCatalog'
import { type DeviceState, useDevice } from './deviceContext'

export type PortraitSubject = {
  id?: string
  draftId?: string
  type?: string
  entity_type?: string
  name?: string | null
  picture?: string | null
  colour?: string | null
  kind?: string | null
  role?: string | null
  group?: string | null
}
export function colour(name?: string | null): CSSProperties {
  const swatch = tokens.person[name as keyof typeof tokens.person] ?? tokens.person.teal
  return { '--tint-light': swatch.light, '--tint-dark': swatch.dark } as CSSProperties
}
const appliances: Record<string, LucideIcon> = {
  furnace: Flame,
  fridge: Refrigerator,
  air_conditioner: Wind,
  washer: WashingMachine,
  dryer: Shirt,
  dishwasher: Microwave,
  smoke_alarm: AlarmSmoke,
  water_heater: Bath,
  oven: CookingPot,
  solar_panels: Sun,
  inverter: Zap,
  home_battery: BatteryFull,
}
// Palette.fill(for:) uses FNV-1a over the stable UTF-8 id. In a temporary
// review scenario fresh devices and rows have random ids on each visit.
// Use the fixture's colour or label for its display only.
const utf8 = new TextEncoder()
export function faceFill(who: PortraitSubject) {
  if (who.picture?.startsWith('body-')) return tokens.fills[5]
  const fallback = who.colour || who.name || '?'
  const id = scenario ? fallback : who.id || who.draftId || fallback
  let hash = 2166136261
  for (const byte of utf8.encode(id)) hash = Math.imul(hash ^ byte, 16777619)
  return tokens.fills[(hash >>> 0) % tokens.fills.length]
}
export function initial(name: string) {
  const words = name.trim().split(/\s+/)
  const word = words.length > 1 && words[0].toLowerCase() === 'the' ? words[1] : words[0]
  return Array.from(word)[0]?.toUpperCase() || '?'
}
export function faceImage(d: DeviceState, id?: string | null) {
  if (!id) return
  const painted = paintedFace(id)
  if (painted) return painted
  // Only portraits included in this device's visible Home projection.
  if (/^[a-f0-9]{32}$/.test(id) && d?.entities.some((person) => person.picture === id))
    return d.home.picture(d.index, id)
}
export function Face({
  who,
  size = 30,
  ring = true,
  preview,
}: {
  who?: PortraitSubject
  size?: number
  ring?: boolean
  preview?: string
}) {
  const d = useDevice()
  if (!who) return null
  const name = who.name ?? '?'
  const pic = who.picture
  // Setup and joining show the draft or this device's own local copy
  // before it has a full household view.
  const image = !d && preview?.startsWith('data:image/jpeg;base64,') ? preview : faceImage(d, pic)
  const fill = faceFill(who)
  const Appliance = who.entity_type === 'appliance' && who.kind && appliances[who.kind]
  return (
    <span
      aria-hidden
      className={'face' + (ring ? ' ring' : '') + (!image && !pic && who.colour ? ' ownColour' : '')}
      style={{
        width: size,
        height: size,
        fontSize: Math.round(size * 0.42),
        backgroundColor: 'var(--face-wash, ' + fill + ')',
        ...colour(who.colour),
      }}
    >
      {pic?.startsWith('body-') ? (
        <Drawing body={pic.slice(5)} />
      ) : image ? (
        <img alt="" src={image} />
      ) : Appliance ? (
        <Appliance style={{ width: '54%', height: '54%', color: '#14203a' }} />
      ) : (
        <>
          {(who.entity_type === 'animal' || who.type === 'animal') && (
            <PawPrint aria-hidden className="petPaw" />
          )}
          <span className="faceLetter">{initial(String(name))}</span>
        </>
      )}
    </span>
  )
}
