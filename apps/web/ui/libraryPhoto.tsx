import { House } from 'lucide-react'
import { useDevice } from './deviceContext'
import type { PhotoPick } from './photoActions'
import { samples, sampleUrl } from './sampleLibrary'

export function Photo({
  pick,
  decorative = false,
  captioned = false,
}: {
  pick?: Pick<PhotoPick, 'ref_key'> & Partial<Pick<PhotoPick, 'file' | 'caption'>>
  decorative?: boolean
  captioned?: boolean
}) {
  const d = useDevice()
  const key = pick?.ref_key.startsWith('sample:') ? pick.ref_key.slice(7) : ''
  const proof = pick?.file && d.home.picture(d.index, pick.file)
  const home = pick?.ref_key?.startsWith('immich:') && !pick.file
  return proof || (key && samples.includes(key)) ? (
    <img
      className="sample"
      alt={decorative || captioned ? '' : pick?.caption || (key ? 'Sample photo' : 'Photo')}
      src={proof || sampleUrl(key)}
    />
  ) : pick && !decorative ? (
    <span className="waitingPhoto">
      {home ? (
        <>
          <House />
          In the photo library at home
        </>
      ) : (
        'Catching up'
      )}
    </span>
  ) : null
}
