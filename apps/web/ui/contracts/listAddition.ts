import * as d from '../decode'

// Preserve the two V1 encodings without allowing a caller to submit both.
const optionalList = { list: d.optional(d.rowId), by: d.optional(d.rowId) }
export const listAddition = d.either(
  d.shape({ ...optionalList, text: d.text, texts: d.absent }),
  d.shape({ ...optionalList, texts: d.arrayOf(d.text), text: d.absent }),
)
