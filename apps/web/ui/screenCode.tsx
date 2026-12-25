import { useDevice } from './deviceContext'

export function Code({ value, set }: { value: string; set: (v: string) => void }) {
  const d = useDevice()
  return (
    <>
      <label className="field">
        Grown-up code
        <input
          type="password"
          inputMode="numeric"
          autoComplete="off"
          maxLength={4}
          value={value}
          onChange={(e) => set(e.target.value.replace(/\D/g, ''))}
        />
      </label>
      {d.status.role === 'shared' && !d.settings.code_set && (
        <small>A grown-up needs to set a code from their phone first.</small>
      )}
    </>
  )
}
