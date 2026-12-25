// The quantities keep their printed decimal separator. Only panel_count is a
// number in the shared schema. A partly typed count must never become null.
export function invalidPanelCount(raw?: string) {
  const text = raw?.trim()
  return !!text && (!/^\d+$/.test(text) || !Number.isSafeInteger(Number(text)) || Number(text) < 1)
}
export const energyFields: Record<string, string[]> = {
  solar_panels: ['panel_count', 'system_size', 'monitoring_app'],
  inverter: ['inverter_type', 'monitoring_app'],
  home_battery: ['storage_capacity', 'monitoring_app'],
}
