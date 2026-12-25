import { useEffect, useState } from 'react'
import { SwitchCamera as SwitchIcon } from 'lucide-react'

// Only enumerate after permission and a successful preview. Some browsers
// hide device IDs even then. The original camera still works in that case.
export function SwitchCamera({
  preview,
  select,
}: {
  preview: HTMLVideoElement | null
  select: (device: string) => void
}) {
  const stream = preview?.srcObject
  const [next, set] = useState('')
  useEffect(() => {
    if (!(stream instanceof MediaStream)) return
    const track = stream.getVideoTracks()[0]
    const current = track?.getSettings?.().deviceId
    if (!current || !navigator.mediaDevices?.enumerateDevices) return
    let active = true
    navigator.mediaDevices
      .enumerateDevices()
      .then((inputs) => {
        if (!active || track.readyState !== 'live') return
        const cameras = inputs.filter((input) => input.kind === 'videoinput' && input.deviceId)
        const index = cameras.findIndex((camera) => camera.deviceId === current)
        if (cameras.length > 1 && index >= 0) set(cameras[(index + 1) % cameras.length].deviceId)
      })
      .catch(() => {})
    return () => {
      active = false
    }
  }, [stream])
  return next ? (
    <button
      type="button"
      className="switchCamera"
      aria-label="Switch camera"
      title="Switch camera"
      onClick={() => select(next)}
    >
      <SwitchIcon aria-hidden="true" />
    </button>
  ) : null
}
