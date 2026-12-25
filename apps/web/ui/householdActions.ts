import type { Args, Call, Request } from './contracts'
import { householdSaved } from './contracts/generated'
import type { DeviceState } from './deviceContext'
import { checkedDelivery } from './saveDelivery'
import type { Household } from './store'

type HouseholdPatch = Args<'set_household'>['change']
export type WeatherPatch = Pick<
  HouseholdPatch,
  'weather_place' | 'weather_lat' | 'weather_lon' | 'weather_unit'
>

export function chooseTown(
  weather_place: string,
  weather_lat: string,
  weather_lon: string,
  initialUnit?: string,
): WeatherPatch {
  return {
    weather_place,
    weather_lat,
    weather_lon,
    ...(initialUnit && { weather_unit: initialUnit }),
  }
}

export function clearTown(): WeatherPatch {
  return { weather_place: null, weather_lat: null, weather_lon: null }
}

export function householdDelivery() {
  const deliver = checkedDelivery(
    (change: HouseholdPatch): Request<'set_household'> => ({ op: 'set_household', args: { change } }),
    householdSaved,
  )
  return (
    d: DeviceState,
    change: HouseholdPatch,
    message = 'Household updated',
    report?: (problem: string) => void,
  ) =>
    deliver(change, ({ op, args }, token, refused) =>
      d.write(
        op,
        args,
        message,
        (error) => {
          refused()
          if (report) report(error.message)
          else d.alert(error.message)
        },
        token,
      ),
    )
}

// Seed and setup run before a device editor is mounted.
export function setupHousehold(call: Call, change: HouseholdPatch) {
  return call('set_household', { change })
}
export function setupChoice(home: Household, index: number, change: HouseholdPatch) {
  home.write(index, 'set_household', { change })
}
