// Offline weather example. The real household setting syncs. No location
// services or geocoder, and every forecast is marked as illustrative.
import { chooseTown, clearTown, householdDelivery, type WeatherPatch } from './householdActions'
import { useState } from 'react'
import {
  MoonStar,
  CloudRainWind,
  CloudFog,
  CloudSnow,
  CloudDrizzle,
  CloudLightning,
  CloudRain,
  CloudSun,
  Sun,
  CloudMoon,
  Cloudy,
  MapPin,
  X,
} from 'lucide-react'
import { IconButton } from './toolbar'
import { Choice, SearchBox } from './formControls'
import { Sheet } from './actionSheet'
import { Row, Message } from './tableRows'
import { useDevice } from './deviceContext'
import { format, plus, time } from './date'
import { painting } from './painting'
type ForecastHome = Pick<WeatherPatch, 'weather_place' | 'weather_unit'>

const towns = [
  ['Chicago, IL', '60601', '41.88', '-87.63'],
  ['Springfield, IL', '62701', '39.80', '-89.65'],
  ['Madison, WI', '53703', '43.07', '-89.38'],
  ['Portland, OR', '97205', '45.52', '-122.68'],
  ['Denver, CO', '80202', '39.74', '-104.99'],
]
// The numbers are examples, independent of the clock or any network.
// Chicago uses WeatherForecast.preview's eight hours and seven days.
type Sky =
  | 'Clear'
  | 'Partly cloudy'
  | 'Cloudy'
  | 'Fog'
  | 'Drizzle'
  | 'Rain'
  | 'Snow'
  | 'Showers'
  | 'Snow showers'
  | 'Storm'
const sky = (name: Sky, night = false) =>
  ({
    Clear: night ? MoonStar : Sun,
    'Partly cloudy': night ? CloudMoon : CloudSun,
    Cloudy,
    Fog: CloudFog,
    Drizzle: CloudDrizzle,
    Rain: CloudRain,
    Snow: CloudSnow,
    Showers: CloudRainWind,
    'Snow showers': CloudSnow,
    Storm: CloudLightning,
  })[name]

type Week<T> = readonly [T, T, T, T, T, T, T]
type Hours<T> = readonly [...Week<T>, T]
type Sample = {
  hours: Hours<number>
  conditions: Hours<Sky>
  chances: Hours<number>
  // Each example uses the same conditions and chances for its seven days
  // as for its first seven hours, like the native Chicago preview.
  highs: Week<number>
  lows: Week<number>
}
const chicago: Sample = {
  hours: [68, 67, 66, 65, 64, 63, 62, 61],
  conditions: [
    'Partly cloudy',
    'Cloudy',
    'Rain',
    'Showers',
    'Partly cloudy',
    'Clear',
    'Clear',
    'Partly cloudy',
  ],
  chances: [0, 15, 70, 55, 10, 0, 0, 0],
  highs: [72, 66, 60, 65, 74, 78, 75],
  lows: [54, 55, 49, 52, 55, 57, 59],
}
const examples: Record<string, Sample> = {
  'Chicago, IL': chicago,
  'Springfield, IL': {
    hours: [75, 76, 77, 74, 70, 71, 72, 72],
    conditions: ['Clear', 'Partly cloudy', 'Cloudy', 'Storm', 'Rain', 'Partly cloudy', 'Clear', 'Clear'],
    chances: [0, 5, 20, 75, 55, 15, 0, 0],
    highs: [80, 83, 78, 75, 73, 74, 78],
    lows: [62, 61, 58, 57, 61, 63, 58],
  },
  'Portland, OR': {
    hours: [48, 49, 51, 52, 53, 54, 54, 55],
    conditions: ['Fog', 'Drizzle', 'Rain', 'Showers', 'Cloudy', 'Cloudy', 'Partly cloudy', 'Clear'],
    chances: [10, 35, 80, 60, 20, 15, 5, 0],
    highs: [55, 57, 55, 58, 60, 61, 66],
    lows: [42, 44, 43, 46, 44, 47, 48],
  },
  'Madison, WI': {
    hours: [36, 37, 38, 38, 39, 40, 42, 41],
    conditions: [
      'Cloudy',
      'Rain',
      'Snow showers',
      'Cloudy',
      'Partly cloudy',
      'Clear',
      'Clear',
      'Cloudy',
    ],
    chances: [15, 70, 45, 20, 0, 0, 0, 10],
    highs: [43, 40, 36, 42, 45, 44, 40],
    lows: [28, 31, 26, 30, 29, 32, 28],
  },
  'Denver, CO': {
    hours: [28, 29, 29, 30, 31, 31, 32, 32],
    conditions: [
      'Snow',
      'Snow showers',
      'Cloudy',
      'Partly cloudy',
      'Clear',
      'Clear',
      'Partly cloudy',
      'Cloudy',
    ],
    chances: [80, 70, 25, 10, 0, 0, 5, 15],
    highs: [34, 32, 36, 41, 43, 48, 49],
    lows: [18, 16, 22, 24, 29, 25, 30],
  },
}
const sampleFor = (h: ForecastHome) =>
  h.weather_place && Object.hasOwn(examples, h.weather_place) ? examples[h.weather_place] : chicago
function defaultUnit(android = false) {
  const region = new Intl.Locale(navigator.language).maximize().region
  const fahrenheit = android ? ['US', 'BS', 'KY', 'LR', 'PW', 'FM', 'MH'] : ['US', 'LR', 'MM']
  return fahrenheit.includes(region || 'US') ? 'f' : 'c'
}
// A copy may predate the saved unit. Resolve the display default without
// changing the shared record until someone chooses a town or a unit.
function useWeather(): ForecastHome {
  const d = useDevice(),
    h = d.household
  return h.weather_place && !h.weather_unit
    ? { ...h, weather_unit: defaultUnit(d.android || d.androidFrame) }
    : h
}
function tone(name: Sky, dark = false) {
  if (name === 'Clear' && !dark) return 'sun'
  return ['Clear', 'Partly cloudy', 'Cloudy', 'Fog'].includes(name) ? 'cloud' : 'wet'
}
const temp = (h: ForecastHome, value: number) =>
  Math.round(h.weather_unit === 'c' ? ((value - 32) * 5) / 9 : value) + '°'
const night = (hour: number) => hour < 7 || hour > 18
function current(h: ForecastHome, hour: number) {
  const { conditions, hours } = sampleFor(h)
  const Icon = sky(conditions[0], night(hour))
  return (
    <>
      <Icon role="img" aria-label={conditions[0]} data-sky={tone(conditions[0], night(hour))} />
      {temp(h, hours[0])}
    </>
  )
}
export function SampleWeather({ rest = false, range = false }: { rest?: boolean; range?: boolean }) {
  const d = useDevice(),
    h = useWeather()
  if (!h.weather_place) return null
  const hour = +d.wall.slice(11, 13)
  const { hours, highs, lows, conditions } = sampleFor(h)
  if (rest) return <span className="restWeather">{current(h, hour)} · Sample</span>
  if (d.layout === 'mac') {
    const label = conditions[0],
      Icon = sky(label, night(hour))
    return (
      <button
        type="button"
        className="macReadout"
        data-origin="forecast"
        onClick={() => d.show('forecast')}
      >
        <Icon />
        <span>
          <span>
            <b>{temp(h, hours[0])}</b>
            <span className="currentSky"> {label}</span>
          </span>
          <span>
            H {temp(h, highs[0])} L {temp(h, lows[0])} · {h.weather_place.split(',')[0]} · Sample
            <span className="srOnly"> weather for {h.weather_place}</span>
          </span>
        </span>
      </button>
    )
  }
  return (
    <button className="weather chip" type="button" onClick={() => d.show('forecast')}>
      {current(h, hour)}
      {range && (
        <span>
          H {temp(h, highs[0])} L {temp(h, lows[0])}
        </span>
      )}
      <small>
        Sample<span className="srOnly"> weather for {h.weather_place}</span>
      </small>
    </button>
  )
}
export function ThreeDays({ index }: { index: number }) {
  const h = useWeather()
  if (!h.weather_place) return null
  const { highs, lows, conditions } = sampleFor(h)
  const high = highs[index],
    low = lows[index],
    Icon = sky(conditions[index])
  return (
    <small className="dayHeat">
      <Icon role="img" aria-label={conditions[index]} data-sky={tone(conditions[index])} />
      {temp(h, high)} / {temp(h, low)}
    </small>
  )
}
function RangeBar({ low, high, range }: { low: number; high: number; range: Sample }) {
  const lowest = Math.min(...range.lows)
  const span = Math.max(1, Math.max(...range.highs) - lowest)
  return (
    <span className="temperatureBar" aria-hidden>
      <i
        style={{ left: ((low - lowest) * 100) / span + '%', width: ((high - low) * 100) / span + '%' }}
      />
    </span>
  )
}
export function Forecast() {
  const d = useDevice(),
    h = useWeather()
  const start = +d.wall.slice(11, 13)
  const mac = d.layout === 'mac'
  const android = d.android || d.androidFrame
  const range = sampleFor(h)
  const { hours, highs, lows, conditions, chances } = range
  const description = conditions[0],
    Icon = sky(description, night(start))
  const canEdit = !d.shared && d.adult && !d.sheet?.fromSettings
  const change = () => {
    d.close()
    d.show('weather')
  }
  if (!h.weather_place)
    return (
      <Sheet title="Weather">
        <Message>Weather has been turned off in Settings.</Message>
      </Sheet>
    )
  return (
    <Sheet
      title={android ? 'Weather' : h.weather_place}
      center={mac}
      closeLabel={d.shared ? undefined : 'Done'}
    >
      <section
        className="forecastNow stack smallGap"
        aria-label="Current conditions"
        style={{
          backgroundImage:
            'url(/art/paintings/' + painting(night(start) ? 22 : android ? 15 : start) + '.jpg)',
        }}
      >
        {(mac || android) && <h2>{h.weather_place}</h2>}
        {mac && <IconButton icon={X} label="Close" onClick={d.close} />}
        <strong>
          {temp(h, hours[0])}
          {h.weather_unit === 'c' ? 'C' : 'F'}
        </strong>
        <div className="line">
          <Icon aria-hidden="true" />
          {description}
        </div>
        <span
          role="group"
          className="wrap"
          aria-label={'High ' + temp(h, highs[0]) + ', low ' + temp(h, lows[0])}
        >
          <span>
            {android ? 'High' : 'H'}&nbsp;{temp(h, highs[0])}
          </span>
          <span>
            {android ? 'Low' : 'L'}&nbsp;{temp(h, lows[0])}
          </span>
        </span>
        {!mac && <small className="forecastNote">Sample forecast</small>}
      </section>
      <section className="forecastHours">
        <h3>Next few hours</h3>
        <div className="hourly" tabIndex={0} role="region" aria-label="Hourly weather">
          {chances.map((rain, i) => {
            const hour = (start + i) % 24
            const name = conditions[i],
              Symbol = sky(name, night(hour))
            const unit = time(String(hour).padStart(2, '0') + ':00')
            return (
              <div className="stack" key={hour}>
                <small>
                  {(mac || android) && !i
                    ? 'Now'
                    : mac
                      ? unit.replace(' am', 'a').replace(' pm', 'p')
                      : unit}
                </small>
                <Symbol role="img" aria-label={name} data-sky={tone(name, night(hour))} />
                <b>{temp(h, hours[i])}</b>
                {rain > 0 && (
                  <small className="rainChance">
                    <span className="srOnly">Chance of precipitation </span>
                    {rain}%
                  </small>
                )}
              </div>
            )
          })}
        </div>
      </section>
      <section className="forecastDays">
        <div className={mac ? '' : 'card'}>
          <h3>Daily forecast</h3>
          {highs.map((high, i) => {
            const low = lows[i],
              name = conditions[i],
              Glyph = sky(name)
            return (
              <div className="row dayHeat" key={i}>
                <span className="grow">
                  {i
                    ? format(plus(d.today, i), { weekday: mac || android ? 'short' : 'long' })
                    : 'Today'}
                </span>
                {mac ? (
                  <>
                    <Glyph role="img" aria-label={name} data-sky={tone(name)} />
                    <small className="rainChance">
                      {chances[i] > 0 && (
                        <>
                          <span className="srOnly">Chance of precipitation </span>
                          {chances[i]}%
                        </>
                      )}
                    </small>
                    <span className="muted">{temp(h, low)}</span>
                    <RangeBar low={low} high={high} range={range} />
                    <span>{temp(h, high)}</span>
                  </>
                ) : (
                  <>
                    <div className="daySymbol">
                      <Glyph role="img" aria-label={name} data-sky={tone(name)} />
                      {chances[i] > 0 && (
                        <small className="rainChance">
                          <span className="srOnly">Chance of precipitation </span>
                          {chances[i]}%
                        </small>
                      )}
                    </div>
                    <div className="temperatures">
                      <span className="muted">
                        <span className="srOnly">Low </span>
                        {temp(h, low)}
                      </span>
                      <RangeBar low={low} high={high} range={range} />
                      <span>
                        <span className="srOnly">High </span>
                        {temp(h, high)}
                      </span>
                    </div>
                  </>
                )}
              </div>
            )
          })}
        </div>
      </section>
      {mac ? (
        <footer className="line">
          <small className="grow">Sample forecast · °{h.weather_unit === 'c' ? 'C' : 'F'}</small>
          {canEdit && (
            <button type="button" onClick={change}>
              Change town
            </button>
          )}
        </footer>
      ) : (
        canEdit && (
          <button type="button" className="soft" onClick={change}>
            Weather settings
          </button>
        )
      )}
    </Sheet>
  )
}
function exampleTowns(query: string) {
  return towns.filter(([name, zip]) =>
    (name + ' ' + zip).toLowerCase().includes(query.toLowerCase().trim()),
  )
}

// The Mac setup field uses only these five examples. Selecting one makes
// the same household change as Settings, independent of calendar sharing.
export function SetupTown({
  household,
  choose,
  disabled,
}: {
  household: ForecastHome
  choose: (change: WeatherPatch) => void
  disabled: boolean
}) {
  const [query, search] = useState('')
  const [editing, open] = useState(false)
  const results = exampleTowns(query)
  const current = household.weather_place
  if (current && !editing)
    return (
      <button type="button" className="chip sampleTown" disabled={disabled} onClick={() => open(true)}>
        <CloudSun />
        {current} · Change
      </button>
    )
  function select([weather_place, , weather_lat, weather_lon]: string[]) {
    choose(
      chooseTown(
        weather_place,
        weather_lat,
        weather_lon,
        household.weather_unit ? undefined : defaultUnit(),
      ),
    )
    search('')
    open(false)
  }
  return (
    <form
      className="townSearch"
      onSubmit={(e) => {
        e.preventDefault()
        if (query.trim() && results.length && !disabled) select(results[0])
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && (editing || query)) {
          e.stopPropagation()
          e.preventDefault()
          search('')
          open(false)
        }
      }}
    >
      <div className="line">
        <label className="line grow">
          <CloudSun />
          <input
            type="search"
            placeholder="Sample town"
            aria-label="Sample town for the weather"
            autoFocus={editing}
            value={query}
            onChange={(e) => search(e.target.value)}
            disabled={disabled}
          />
        </label>
        {editing && (
          <IconButton
            icon={X}
            label="Cancel town change"
            onClick={() => {
              search('')
              open(false)
            }}
          />
        )}
      </div>
      {query.trim() && (
        <div className="stack townOptions" aria-label="Sample towns" role="group">
          {results.length ? (
            results.map((town) => (
              <button type="button" key={town[1]} onClick={() => select(town)} disabled={disabled}>
                <MapPin />
                {town[0]}
                <small>{town[1]}</small>
              </button>
            ))
          ) : (
            <small role="status">No sample town found. Try Chicago.</small>
          )}
        </div>
      )}
      {editing && current && (
        <button
          type="button"
          className="danger"
          disabled={disabled}
          onClick={() => {
            choose(clearTown())
            open(false)
            search('')
          }}
        >
          Turn off weather
        </button>
      )}
    </form>
  )
}

export function WeatherSettings() {
  const d = useDevice(),
    h = d.household
  const [query, search] = useState('')
  const results = exampleTowns(query)
  const unit = h.weather_unit || defaultUnit(d.android)
  const [save] = useState(householdDelivery)
  function update(change: WeatherPatch) {
    if (save(d, change, 'Weather settings saved')) {
      search('')
      if ('weather_place' in change && d.layout !== 'mac') d.close()
    }
  }
  return (
    <Sheet title="Weather">
      <p>
        Choose a sample town for Today and the Family Screen. All forecasts are fictional. This browser
        never asks for your location.
      </p>
      {h.weather_place && (
        <section className="card">
          <Row
            title={h.weather_place}
            note="Sample forecast"
            icon={<CloudSun />}
            onClick={() => d.show('forecast', { fromSettings: true })}
          />
          <Choice
            label="Temperature"
            value={unit}
            options={[
              ['f', 'Fahrenheit (°F)'],
              ['c', 'Celsius (°C)'],
            ]}
            disabled={!d.adult}
            change={(weather_unit) => update({ weather_unit })}
          />
          {d.adult && (
            <button type="button" className="danger" onClick={() => update(clearTown())}>
              Turn off weather
            </button>
          )}
        </section>
      )}
      {d.adult ? (
        <>
          <SearchBox value={query} change={search} placeholder="Example city or postal code" />
          {results.length ? (
            <section className="card">
              {results.map(([weather_place, zip, weather_lat, weather_lon]) => (
                <Row
                  key={zip}
                  title={weather_place}
                  note={zip}
                  icon={<MapPin />}
                  onClick={() =>
                    update(
                      chooseTown(
                        weather_place,
                        weather_lat,
                        weather_lon,
                        h.weather_unit ? undefined : unit,
                      ),
                    )
                  }
                />
              ))}
            </section>
          ) : (
            <Message>No sample town found. Try Chicago.</Message>
          )}
        </>
      ) : (
        <Message>A grown-up chooses the town and units.</Message>
      )}
    </Sheet>
  )
}

// A date in a calendar week can be outside the local seven-day example.
export function WeekWeather({ day }: { day: string }) {
  const d = useDevice()
  if (!d.household.weather_place) return null
  const index = sampleFor(d.household).highs.findIndex((_, i) => plus(d.today, i) === day)
  if (index < 0) return null
  return (
    <span className="weekWeather">
      <ThreeDays index={index} />
      <small>Sample</small>
    </span>
  )
}
