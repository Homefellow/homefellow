import { checkedVIN } from './reader/vin'
import vehicles from '../../../assets/lists/vehicles.json'
import brands from '../../../assets/lists/brands.json'
export const carMakes = vehicles.car.makes
export function makes(kind: string, all = false): string[] {
  return kind === 'bicycle'
    ? vehicles.bicycle.makes
    : kind === 'motorcycle'
      ? vehicles.motorcycle.makes
      : all
        ? carMakes.map((m) => m.name)
        : vehicles.car.common
}
export function models(kind: string, make: string): { name: string; body: string; years: number[][] }[] {
  return kind === 'motorcycle'
    ? vehicles.motorcycle.styles.map((name) => ({
        name,
        body: name === 'Scooter' ? 'scooter' : 'motorcycle',
        years: [],
      }))
    : carMakes.find((m) => m.name === make)?.models || []
}
const applianceBrands: Readonly<Record<string, string[]>> = brands.brands
export const brandsFor = (kind: string): string[] =>
  Object.hasOwn(applianceBrands, kind) ? applianceBrands[kind] : []
export function yearsFor(
  draft: { kind?: string | null; make?: string | null; model?: string | null },
  year: number,
) {
  const spans = models(draft.kind ?? '', draft.make ?? '').find((m) => m.name === draft.model)?.years
  if (!spans?.length) return Array.from({ length: year + 2 - 1980 }, (_, i) => year + 1 - i)
  return spans
    .flatMap(([a, b]) => Array.from({ length: b - a + 1 }, (_, i) => a + i))
    .filter((y) => y <= year + 1)
    .sort((a, b) => b - a)
}
const bodyFor: Readonly<Record<string, string>> = {
  car: 'suv',
  motorcycle: 'motorcycle',
  bicycle: 'bicycle',
  boat: 'boat',
  trailer: 'trailer',
}
export function vehicleBody(v: { kind?: string; body?: string }) {
  return v.body || (v.kind && Object.hasOwn(bodyFor, v.kind) && bodyFor[v.kind]) || 'other'
}

const vinMakes: Readonly<Record<string, string>> = vehicles.vin_makes
// Offline North American VIN check and model year cycle, following VehicleIdentification.swift.
export function decodeVIN(input: string, currentYear: number) {
  const vin = checkedVIN(input)
  if (!vin) return
  const code = 'ABCDEFGHJKLMNPRSTVWXY123456789'.indexOf(vin[9])
  let year = 1980 + code + (/[A-Z]/.test(vin[6]) ? 30 : 0)
  if (year > currentYear + 1) year -= 30
  return {
    vin,
    year: code < 0 ? undefined : year,
    make: vinMakes[vin.slice(0, 3)],
  }
}

export function exampleModel(vin: string, make: string) {
  const example =
    vin === '1HGCM82633A004352' ? 'Accord' : vin === '5FNYF6H59KB047312' ? 'Pilot' : undefined
  if (example && make === 'Honda') return models('car', make).find((row) => row.name === example)
}

// Additional public vPIC names from the same refresh as vehicles.json.
// Includes trims and commercial models that have no drawing or year data.
export function extraModels(make: string, additional: string) {
  const brand = carMakes.find((row) => row.name.toLowerCase() === make.trim().toLowerCase())
  if (!brand) return []
  const seen = new Set(brand.models.map((m) => m.name.toLowerCase()))
  const prefix = brand.name + ' '
  const names: string[] = []
  for (const line of additional.split(/\r?\n/)) {
    if (!line.startsWith(prefix)) continue
    const model = line.slice(prefix.length).trim()
    if (!model || seen.has(model.toLowerCase())) continue
    seen.add(model.toLowerCase())
    names.push(model)
  }
  return names.sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
}
