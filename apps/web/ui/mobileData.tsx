import { useDevice } from './deviceContext'
import { restriction, type LimitedNetwork } from './network'
import { useId } from 'react'

export function DownloadOnce({
  file,
  size,
  inline,
  disabled,
  start,
}: {
  file: string
  size: string
  inline?: boolean
  disabled?: boolean
  start: (once: LimitedNetwork) => void
}) {
  const d = useDevice()
  const label = useId()
  const network = restriction()
  if (d.shared || d.layout === 'mac' || d.layout === 'frame' || !network || network === 'offline')
    return null
  return (
    <div className="stack smallGap">
      <small id={label}>
        Download {file} once ({size}). Data charges may apply.
        {inline && ' Your question stays in the draft.'}
      </small>
      <button
        type="button"
        className="soft"
        disabled={disabled}
        aria-describedby={label}
        onClick={() => {
          if (restriction() === network) start(network)
        }}
      >
        {network === 'cellular'
          ? inline
            ? 'Use mobile data'
            : 'Download now on mobile data'
          : 'Download once on this connection'}
      </button>
    </div>
  )
}
