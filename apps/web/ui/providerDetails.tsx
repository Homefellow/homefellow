import { useState } from 'react'
import { AppLink } from './shareActions'
import { Globe, LockKeyhole, LockKeyholeOpen, Mail, MapPin, Pencil, Phone, Plus } from 'lucide-react'
import { useDevice } from './deviceContext'
import { type Fact, factWords } from './factValues'
import { useReveal } from './facts'
import { type DisplayPage, isPolicy, phoneFields, sections } from './factGroups'
import { AddDetail, FactSource, useFactMenu, phonePrompt } from './pageDetails'
import { useRowMenu } from './swipe'

function nextQuestion(page: DisplayPage) {
  const field = (id: string) => page.columns.find((f: Fact) => f.id === id && f.value == null)
  const phone = field('phone')
  if (!isPolicy(page)) return phone && { label: phonePrompt(page), fact: phone }
  const coverage = page.typed_unfilled.find((f: Fact) => f.id === 'coverage_type')
  if (coverage) return { label: 'Choose coverage', fact: coverage }
  const account = field('account')
  if (account) return { label: 'Add policy number', fact: account }
  if (phone && !page.typed.some((f: Fact) => f.id === 'claims_phone'))
    return { label: 'Add support number', fact: phone }
}
function contactAction(f: Fact) {
  if (phoneFields.includes(f.id) && /\d/.test(String(f.value))) return { name: 'Call', icon: Phone }
  switch (f.id) {
    case 'email':
      return { name: 'Email', icon: Mail }
    case 'address':
      return { name: 'Directions', icon: MapPin }
    case 'website':
      return { name: 'Website', icon: Globe }
  }
}
function ProviderDetail({ page, f }: { page: DisplayPage; f: Fact }) {
  const d = useDevice()
  const [menu, show] = useState(false)
  const account = f.id === 'account'
  const editable = !page.left
  const [visible, unlock] = useReveal(account, f.value)
  const action = contactAction(f)
  const Icon = account ? (visible ? LockKeyholeOpen : LockKeyhole) : (action?.icon ?? Pencil)
  const hold = useRowMenu(!account && !menu && d.canOpenMenu, () => show(true))
  const detailMenu = useFactMenu(page, f)
  const edit = () => {
    show(false)
    if (account) unlock(false)
    d.show('fact', { id: page.id, f, unlocked: account && visible })
  }
  const open = () => {
    if (account) {
      if (visible) unlock(false)
      else
        d.show('localAction', {
          label: isPolicy(page) ? 'Show the policy or member number' : 'Show the account number',
          reveal: () => unlock(true),
        })
    } else if (action) show(!menu)
    else if (editable) edit()
    else show(!menu)
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(factWords(f))
      show(false)
      d.alert('Copied')
    } catch {
      d.alert('Select the text to copy it.')
    }
  }
  return (
    <div className="providerDetail">
      <button
        type="button"
        {...(d.layout === 'mac' || (account && editable) ? detailMenu : hold)}
        className="line"
        data-origin={'detail:' + f.id}
        aria-expanded={account ? visible : menu}
        onClick={open}
      >
        <span className="grow stack smallGap">
          <small>{f.label}</small>
          <span>{account && visible ? String(f.value) : factWords(f)}</span>
          {d.layout === 'mac' && <FactSource page={page} field={f.id} />}
        </span>
        <Icon aria-hidden="true" />
      </button>
      {account && visible && editable && (
        <button className="chip" type="button" onClick={edit}>
          {isPolicy(page) ? 'Change policy or member number' : 'Change account number'}
        </button>
      )}
      {menu && !account && (
        <div className="stack smallGap contactChoices">
          {action && (
            <small>{action.name} · Local example. Opening another app passes it this detail.</small>
          )}
          <span>{factWords(f)}</span>
          <div className="wrap">
            {action && <AppLink action={action.name} value={String(f.value)} />}
            <button className="chip" type="button" onClick={copy}>
              Copy
            </button>
            {editable && (
              <button className="chip" type="button" onClick={edit}>
                Change
              </button>
            )}
            <button className="chip" type="button" onClick={() => show(false)}>
              Close
            </button>
          </div>
        </div>
      )}
    </div>
  )
}
export function ProviderDetails({
  page,
  part,
  groups,
  add,
}: {
  page: DisplayPage
  part: 'Policy' | 'Contact'
  groups: ReturnType<typeof sections>
  add: boolean
}) {
  const d = useDevice()
  if (page.entity_type !== 'provider') return null
  const prompt = !page.left && (isPolicy(page) ? 'Policy' : 'Contact') === part && nextQuestion(page)
  const section = groups.find((s) => s.key === part)
  if (!prompt && !section) return null
  return (
    <div
      className={
        'factGrid stack providerDetails ' + (part === 'Policy' ? 'policyGroup' : 'contactGroup')
      }
    >
      {prompt && (
        <button
          className="soft nextDetail"
          type="button"
          onClick={() => d.show('fact', { id: page.id, f: prompt.fact })}
        >
          <Plus />
          {prompt.label}
        </button>
      )}
      {section && (
        <section className="stack smallGap">
          <h2 className="sectionTitle">{section.heading}</h2>
          <div className="card">
            {section.rows.map((f) => (
              <ProviderDetail key={f.id} page={page} f={f} />
            ))}
            {add && section === groups.at(-1) && <AddDetail id={page.id} />}
          </div>
        </section>
      )}
    </div>
  )
}
