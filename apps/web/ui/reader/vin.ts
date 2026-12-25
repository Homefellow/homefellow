// VIN.swift and Android VinDecoder. Validate keyboard, optical and barcode
// input alike before offering the year or changing the draft.
export const vinCharacters = (input: string) => input.toUpperCase().replace(/[^A-Z0-9]/g, '')
export function checkedVIN(input: string) {
  const vin = vinCharacters(input)
  if (!/^[0-9A-HJ-NPR-Z]{17}$/.test(vin)) return
  const weights = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2]
  const value = (ch: string) =>
    /[0-9]/.test(ch) ? +ch : '12345678123457923456789'['ABCDEFGHJKLMNPRSTUVWXYZ'.indexOf(ch)]
  const check = Array.from(vin).reduce((sum, c, i) => sum + weights[i] * Number(value(c)), 0) % 11
  if (vin[8] !== String(check === 10 ? 'X' : check)) return
  return vin
}

// A printed VIN can include spaces or a prefix. Try the same runs of up
// to four words as the native clients, without guessing at OCR errors.
export function findVIN(text: string) {
  const words = text
    .toUpperCase()
    .split(/[^A-Z0-9]+/)
    .filter(Boolean)
  for (let i = 0; i < words.length; i++) {
    const word = words[i]
    if (word.length > 17) {
      for (let offset = 0; offset <= word.length - 17; offset++) {
        const vin = checkedVIN(word.slice(offset, offset + 17))
        if (vin) return vin
      }
    } else {
      let joined = ''
      for (let j = i; j < words.length && j < i + 4; j++) {
        joined += words[j]
        if (joined.length >= 17) {
          const vin = checkedVIN(joined)
          if (vin) return vin
          break
        }
      }
    }
  }
}
