export const painting = (hour: number, atRest = false) =>
  hour < 5 || hour >= 21
    ? atRest
      ? 'ending-night'
      : 'plate-night'
    : hour < 10
      ? 'hero-plate'
      : hour < 13
        ? 'plate-day'
        : hour < 17
          ? 'plate-midday'
          : 'golden-plate'
