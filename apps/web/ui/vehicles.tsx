// Same 120 by 60 paths and colours as apps/ios/Design/VehicleArt.swift.
type Car = {
  body: string
  windows: string[]
  wheels: number[]
  radius?: number
  seam?: string
  top?: string
}
const cars: Record<string, Car> = {
  sedan: {
    body: 'M6 46V37q0-3.5 4-4l18-2 13-10.5q2-1.7 5-1.7h24q3 0 5 1.7l14 10.5 19 2q6 .8 6 6.5V46Z',
    windows: ['M32.5 31l10.5-8.5h13V31Z', 'M59.5 31v-8.5h12.5l11 8.5Z'],
    wheels: [28, 92],
  },
  suv: {
    body: 'M6 46V27q0-4 4-4.5l4-10q1-2.5 4-2.5h60q3 0 5 2.2L95 25l14 2q5 1 5 6V46Z',
    windows: ['M17 24l3.5-9H38v9Z', 'M41 24v-9h19v9Z', 'M63 24v-9h14.5q1.5 0 2.5 1.2L88 24Z'],
    wheels: [28, 92],
    radius: 10,
  },
  minivan: {
    body: 'M6 46V19q0-8 8-8h58q5 0 9 3.5L98 28l11 2q5 1 5 6V46Z',
    windows: ['M12 26v-9q0-2 2-2h14v11Z', 'M31 26V15h20v11Z', 'M54 26V15h17q3 0 5 2l9 9Z'],
    wheels: [26, 94],
    seam: 'M52 30v14',
  },
  pickup: {
    body: 'M6 46V30h46V14q0-3 3-3h22q3 0 5 2.5L93 28l16 2q5 1 5 6V46Z',
    windows: ['M56 27V15h10v12Z', 'M69 27V15h7.5q1.5 0 2.5 1.2L88 27Z'],
    wheels: [26, 94],
    radius: 10,
  },
  hatchback: {
    body: 'M14 46V28q0-4 3-6.5l10-7.5q2-1.5 5-1.5h31q3 0 5 2l16 14 18 2q5 1 5 6V46Z',
    windows: ['M21 27.5l8.5-11.5H44v11.5Z', 'M47 27.5V16h16q2 0 3.5 1.5L77 27.5Z'],
    wheels: [32, 88],
  },
  wagon: {
    body: 'M6 46V30q0-5 3-8l5-4q2-1.5 5-1.5h52q3 0 5 1.7l14 12.3 19 2q5 1 5 6V46Z',
    windows: ['M13 29.5V21l3-2.5h18v11Z', 'M37 29.5v-11h17v11Z', 'M57 29.5v-11h13q2 0 3.5 1.3l10 9.7Z'],
    wheels: [28, 92],
  },
  coupe: {
    body: 'M6 46V38q0-3.5 4-4l16-2q12-12 26-12h12q4 0 8 2.5L86 32l22 2.5q6 .8 6 6V46Z',
    windows: ['M33 31.5q8-8.5 19-8.5h4v8.5Z', 'M59 31.5V23h5q3 0 6 2l9.5 6.5Z'],
    wheels: [28, 92],
  },
  convertible: {
    body: 'M6 46V36q0-3 4-3h72l8-9.5h2.5L86 33l22 1.5q6 .5 6 6.5V46Z',
    windows: [],
    wheels: [28, 92],
    top: 'M12 33q2-6 9-6h11q4 0 5 6Z',
  },
  van: {
    body: 'M6 46V14q0-5 5-5h74q4 0 6 3l9 14 10 2q4 1 4 5V46Z',
    windows: ['M80 24V13h6q2 0 3 1.5L96 24Z'],
    wheels: [26, 94],
    radius: 10,
    seam: 'M60 12v32',
  },
}
function Wheel({ x, r = 9 }: { x: number; r?: number }) {
  return (
    <>
      <circle cx={x} cy={46} r={r} fill="var(--tyre)" />
      <circle cx={x} cy={46} r={r * 0.38} fill="var(--hub)" />
    </>
  )
}
export function Drawing({ body = 'suv' }: { body?: string }) {
  const car = Object.hasOwn(cars, body) ? cars[body] : undefined
  return (
    <svg
      className="drawing"
      viewBox="0 0 120 60"
      aria-hidden
      fill="var(--bodywork)"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <ellipse
        cx={60}
        cy={55.5}
        rx={body === 'boat' ? 0 : 49}
        ry={2.6}
        fill="var(--tyre)"
        opacity={0.13}
      />
      {car ? (
        <>
          <path d={car.body} />
          {car.top && <path d={car.top} fill="var(--tyre)" />}
          {car.windows.map((w) => (
            <path key={w} d={w} fill="var(--glasswork)" />
          ))}
          {car.seam && <path d={car.seam} stroke="var(--tyre)" opacity={0.35} />}
          <path d="M104 37h6" stroke="var(--glasswork)" strokeWidth={2.4} />
          {car.wheels.map((x) => (
            <Wheel key={x} x={x} r={car.radius} />
          ))}
        </>
      ) : body === 'motorcycle' ? (
        <>
          <path
            d="M26 46 46 34h22l26 12M80 22l14 24M77 15h10"
            stroke="var(--tyre)"
            fill="none"
            strokeWidth={3.4}
          />
          <path d="M48 33q2-10 13-10h9q5 0 6 4l-3 6ZM28 30q1-4 6-4h14l-1 6H30ZM52 35h16l-3 8H55Z" />
          <circle cx="83" cy="25" r="2.4" fill="var(--glasswork)" />
          <Wheel x={26} r={10.5} />
          <Wheel x={94} r={10.5} />
        </>
      ) : body === 'scooter' ? (
        <>
          <path d="M84 18 92 46M80 18h10" stroke="var(--tyre)" fill="none" strokeWidth={3.2} />
          <path d="M30 40q0-9 9-11h12l4 7h22l6-14q2-3 5-2l2 1-8 23q-1 2-3 2H34q-4 0-4-6Z" />
          <path d="M30 26q1-4 5-4h17q3 0 3 3v2H32Z" fill="var(--tyre)" />
          <Wheel x={34} r={8.5} />
          <Wheel x={92} r={8.5} />
        </>
      ) : body === 'bicycle' ? (
        <>
          <g fill="none" stroke="var(--tyre)" strokeWidth={3}>
            <circle cx={28} cy={41} r={13} />
            <circle cx={92} cy={41} r={13} />
            <path
              d="M28 41h24l25-17M52 41 45 21M28 41l17-20h30M77 24l15 17M77 24l-2-7h8M40 19.5h10"
              stroke="var(--bodywork)"
            />
          </g>
        </>
      ) : body === 'trailer' ? (
        <>
          <path d="M101 40h14" stroke="var(--tyre)" strokeWidth={3} />
          <path d="M16 43V17q0-3 3-3h79q3 0 3 3v26Z" />
          <path d="M26 20h64" stroke="var(--glasswork)" strokeWidth={2} />
          <Wheel x={52} r={8} />
          <Wheel x={70} r={8} />
        </>
      ) : body === 'boat' ? (
        <>
          <path d="M38 35l7-13h26q3 0 5 3l7 10Z" fill="var(--tyre)" />
          <path d="M47 33l4-8h19l4 8Z" fill="var(--glasswork)" />
          <path d="M6 35h108l-10 13q-2 2-5 2H24q-3 0-5-2Z" />
          <path d="M14 41h92" stroke="var(--glasswork)" strokeWidth={2} />
        </>
      ) : (
        <rect
          x="30"
          y="14"
          width="60"
          height="34"
          rx="10"
          stroke="var(--hint)"
          fill="none"
          strokeDasharray="4 4"
        />
      )}
    </svg>
  )
}
