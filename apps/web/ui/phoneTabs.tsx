// Filled, high-contrast marks for the five phone destinations. Use the
// same foreground as the label. The other layouts have outlined symbols.
export function PhoneMark({ name }: { name: string }) {
  if (name === 'ask')
    return (
      <span aria-hidden="true" className="craneMark">
        <i style={{ mask: 'url(/crane.svg) center / contain no-repeat' }} />
      </span>
    )
  return (
    <svg
      viewBox="0 0 24 24"
      aria-hidden="true"
      fill="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {name === 'today' ? (
        <>
          <circle cx="12" cy="12" r="5.7" />
          <path
            d="M12 1v2 M12 21v2 M1 12h2 M21 12h2 M4.1 4.1l1.5 1.5 M18.4 18.4l1.5 1.5 M4.1 19.9l1.5-1.5 M18.4 5.6l1.5-1.5"
            fill="none"
            stroke="currentColor"
          />
        </>
      ) : name === 'calendar' ? (
        <>
          <rect x="1" y="4" width="22" height="19" rx="4" />
          <path d="M7 2v4M17 2v4" stroke="currentColor" strokeWidth="3" />
          <path d="M2 9h20" stroke="var(--sheet)" strokeWidth="1.5" />
          {[6, 12, 18].map((x) => (
            <circle key={x} cx={x} cy="15" r="1.6" fill="var(--sheet)" />
          ))}
        </>
      ) : name === 'home' ? (
        <>
          <path d="M1 11.5 11 2.8Q12 1.8 13 2.8L23 11.5" fill="none" stroke="currentColor" />
          <path d="M3.5 11.2 12 4l8.5 7.2v8.6q0 1.9-1.9 1.9h-4.2v-6.1q0-.8-.8-.8h-3.2q-.8 0-.8.8v6.1H5.4q-1.9 0-1.9-1.9zM17 5.7v-3h2.8v5.6" />
        </>
      ) : (
        <>
          {[2, 13.2].flatMap((x) =>
            [2, 13.2].map((y) => (
              <rect key={x + '-' + y} x={x} y={y} width="8.8" height="8.8" rx="2.2" />
            )),
          )}
        </>
      )}
    </svg>
  )
}
