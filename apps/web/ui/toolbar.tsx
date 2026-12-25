import type { ReactNode } from 'react'
import {
  ArrowLeft,
  ChevronLeft,
  Plus,
  Search,
  Ellipsis,
  EllipsisVertical,
  type LucideIcon,
} from 'lucide-react'
import { useDevice } from './deviceContext'

export function IconButton({
  label,
  origin,
  icon: Icon,
  onClick,
  className = '',
  disabled = false,
  pressed,
}: {
  label: string
  origin?: string
  icon: LucideIcon
  onClick: () => void
  className?: string
  disabled?: boolean
  pressed?: boolean
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      data-origin={origin}
      aria-pressed={pressed}
      className={'icon ' + className}
      onClick={onClick}
      disabled={disabled}
    >
      <Icon />
    </button>
  )
}
export function Back({ action, label = 'Back' }: { action?: () => void; label?: string }) {
  const d = useDevice()
  // Before a device exists, setup provides its own action and text button.
  if ((d?.layout === 'phone' || d?.android) && label === 'Back')
    return (
      <IconButton
        className="back pill"
        icon={d.android ? ArrowLeft : ChevronLeft}
        label={label}
        onClick={action || d.back}
      />
    )
  return (
    <button className="back" type="button" onClick={action || d.back}>
      <ChevronLeft />
      {label}
    </button>
  )
}
export function SetupBack({ action }: { action: () => void }) {
  return (
    <div className="setupBack">
      <Back action={action} />
    </div>
  )
}
export function Header({
  title,
  subtitle,
  back = false,
  children,
}: {
  title: ReactNode
  subtitle?: ReactNode
  back?: boolean | 'icon' | (() => void)
  children?: ReactNode
}) {
  const d = useDevice()
  return (
    <header
      className="pageHeader"
      data-app-heading={
        (d?.android &&
          ['list', 'lists', 'apps', 'photos', 'contacts', 'chores', 'todos'].includes(d.route.name)) ||
        undefined
      }
    >
      {back === 'icon' ? (
        <IconButton
          className="back pill"
          icon={d.android ? ArrowLeft : ChevronLeft}
          label="Back"
          onClick={d.back}
        />
      ) : (
        back && <Back action={typeof back === 'function' ? back : undefined} />
      )}
      <div className="grow">
        <h1>{title}</h1>
        {subtitle && <p>{subtitle}</p>}
      </div>
      <div className="line">{children}</div>
    </header>
  )
}
export function IndexAdd({
  label,
  onClick,
  grouped,
}: {
  label: string
  onClick: () => void
  grouped?: boolean
}) {
  const d = useDevice()
  if (d.android && !d.wide && !d.largeType && d.pageWidth >= 600)
    return (
      <button type="button" className="sun" onClick={onClick}>
        {label}
      </button>
    )
  return <IconButton className={grouped ? '' : 'pill'} icon={Plus} label={label} onClick={onClick} />
}
export function Actions({ search }: { search: () => void }) {
  const d = useDevice()
  return (
    <div className="line actions">
      <div className="pill">
        <IconButton
          icon={Plus}
          label="Add"
          onClick={() => d.show(d.route.name === 'home' ? 'add' : 'create')}
        />
        <IconButton icon={Search} label="Search" onClick={search} />
      </div>
      {d.layout === 'phone' && (
        <button className="pill household" aria-label="Settings" onClick={() => d.push('settings')}>
          <span />
        </button>
      )}
    </div>
  )
}
export function More({ onClick }: { onClick: () => void }) {
  return (
    <IconButton
      icon={useDevice()?.android ? EllipsisVertical : Ellipsis}
      label="More"
      onClick={onClick}
      className="pill"
    />
  )
}
