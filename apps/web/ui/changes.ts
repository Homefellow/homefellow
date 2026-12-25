type Values = Record<string, unknown>

// These editors submit text, numbers, flags and sets of row IDs. A missing
// field asks Rust to keep the current value. Explicit null clears a field.
// Compare with the opening draft, even if a sync refreshed the page.
export function changedFields<T extends Values>(before: Values, edited: T): Partial<T> {
  const updates: Partial<T> = {}
  for (const key in edited) {
    if (!Object.hasOwn(edited, key)) continue
    const next = edited[key]
    if (next === undefined) continue
    const old = before[key] ?? null
    const different =
      Array.isArray(next) && Array.isArray(old)
        ? next.length !== old.length || next.some((value) => !old.includes(value))
        : old !== next
    if (different) updates[key] = next
  }
  return updates
}

// Return only edits that are still needed. Another phone may have made
// the same edit (nothing to undo here), or changed an unrelated field.
// A different value in a field we're trying to replace needs review.
export function draftChanges<T extends Values>(before: Values, edited: T, current: Values) {
  const outstanding = changedFields(current, changedFields(before, edited))
  const concurrent = changedFields(before, current)
  return Object.keys(outstanding).some((key) => Object.hasOwn(concurrent, key)) ? null : outstanding
}
