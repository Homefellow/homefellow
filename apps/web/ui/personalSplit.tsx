import { useLayoutEffect, type CSSProperties } from 'react'
import { ChevronRight, PanelLeft } from 'lucide-react'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'

// A regular iPad window always owns a detail. PersonalLayout makes room
// for the index beside it only after subtracting the actual sidebar.
export function usePersonalSplit(title: string) {
  const d = useDevice()
  const tablet = d.layout === 'tablet' && !d.android && !d.shared
  const folded = tablet && d.pageWidth < (d.largeType ? 900 : 640)
  const [showing, choose] = usePageState('showIndex', false)
  const browsing = folded && showing
  useLayoutEffect(() => {
    if (!folded && showing) choose(false)
  }, [folded, showing, choose])
  const label = browsing ? 'Show selection' : 'Browse ' + title
  const Icon = browsing ? ChevronRight : PanelLeft
  return {
    panes: tablet
      ? {
          'data-panes': folded ? (browsing ? 'index' : 'detail') : 'both',
          style: {
            '--index-width': Math.min(344, Math.max(248, Math.round(d.pageWidth * 0.36))) + 'px',
          } as CSSProperties,
        }
      : {},
    index: !folded || browsing,
    browsing,
    reveal: () => {
      if (browsing) choose(false)
    },
    toggle: folded && (
      <IconButton
        className="pill paneToggle"
        label={label}
        icon={Icon}
        onClick={() => choose(!browsing)}
      />
    ),
  }
}
