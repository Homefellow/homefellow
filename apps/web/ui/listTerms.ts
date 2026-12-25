// Generated from assets/design/lists.en.json by scripts/contracts/terms.py --write.
export function listCount(count: number): string {
  if (count === 1) return `${count} list`
  return `${count} lists`
}
export function toGet(count: number): string {
  if (count === 0) return 'Nothing to get'
  return `${count} to get`
}
export function tickedOff(count: number): string {
  return `${count} ticked off`
}
export function itemsToGet(count: number): string {
  if (count === 1) return `${count} item to get`
  return `${count} items to get`
}
