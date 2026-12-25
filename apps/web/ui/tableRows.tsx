import { useRowMenu } from './swipe'
import React, { type ReactNode } from 'react'
import { ChevronRight } from 'lucide-react'
import { useDevice } from './deviceContext'

function MenuButton({
  menu,
  ...button
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { menu: () => void }) {
  const d = useDevice()
  const handlers = useRowMenu(d.canOpenMenu, menu)
  return <button {...button} {...handlers} />
}
export function Row({
  title,
  note,
  onClick,
  onMenu,
  icon,
  children,
  arrow = true,
  section,
  origin,
  current,
  className = '',
}: {
  title: ReactNode
  note?: ReactNode
  onClick?: () => void
  onMenu?: () => void
  icon?: ReactNode
  children?: ReactNode
  arrow?: boolean
  section?: string
  origin?: string
  current?: boolean
  className?: string
}) {
  const content = (
    <>
      {icon}
      <span className="grow">
        {title}
        {note && <small>{note}</small>}
      </span>
      {children}
      {onClick && arrow && <ChevronRight className="arrow" />}
    </>
  )
  if (!onClick) return <div className={'row ' + className}>{content}</div>
  const props = {
    type: 'button' as const,
    'data-section': section,
    'data-origin': origin,
    'aria-current': current || undefined,
    onClick,
    className: 'row ' + className,
  }
  return onMenu ? (
    <MenuButton {...props} menu={onMenu}>
      {content}
    </MenuButton>
  ) : (
    <button {...props}>{content}</button>
  )
}
export function Message({ children }: { children: ReactNode }) {
  return <p className="muted empty">{children}</p>
}
