import { useEffect, useRef, useState } from 'react'
import { Sheet } from './actionSheet'
import type { Reply } from './contracts'
import { householdStamp } from './date'
import { useDevice } from './deviceContext'
import { FileBackup, recoveryNotice } from './recovery'
import { resumeSync } from './store'

export function Recovery() {
  const d = useDevice(),
    state = d.read('recovery_info'),
    copy = state.backup,
    daily = state.daily
  const [report, set] = useState('')
  const [joined, ready] = useState<number>()
  const offer = useRef(!!state.waiting)
  const showWords = () =>
    state.version === null
      ? d.alert('Review your devices before opening the recovery code.')
      : d.show('recoveryWords', { version: state.version })
  useEffect(() => {
    if (!offer.current || !d.active) return
    offer.current = false
    if (state.kept && state.waiting) showWords()
  }, [d.active])
  function loaded(result?: Reply<'load_demo'>) {
    if (!result) set('')
    else
      set(
        result.added
          ? result.added + ' entries brought back.'
          : 'All entries in this backup were already here.',
      )
  }
  function recover() {
    const result = d.write(
      'recover_demo',
      { adult: true, person: d.me?.id, name: d.me?.name + '’s recovered phone' },
      'Device recovered',
    )
    if (result) ready(d.home.count - 1)
  }
  return (
    <Sheet title="Recovery code">
      <section className="card stack">
        <h2>{state.has_code ? 'Your household has a recovery code.' : 'No recovery code yet'}</h2>
        {state.made && (
          <small>
            {state.made.person
              ? 'Made by ' + state.made.person
              : state.made.by
                ? 'Made on ' + state.made.by
                : 'Made'}{' '}
            · {householdStamp(d, state.made.at)}
          </small>
        )}
        {state.kept ? (
          <p>This browser keeps the demo key locally. The real words stay inside the local household.</p>
        ) : state.pending ? (
          <p>Waiting for the recovery key from another grown-up’s device.</p>
        ) : (
          <p>If every phone is lost, these 24 words bring your home back.</p>
        )}
        {state.changed && (
          <>
            <p>{recoveryNotice(state)}</p>
            <button
              type="button"
              className="soft"
              onClick={() => d.write('recovery_change_seen_demo', {}, false)}
            >
              Got it
            </button>
          </>
        )}
        {state.kept && (
          <button type="button" className="solid" onClick={showWords}>
            {d.layout === 'mac'
              ? 'Show words'
              : d.wide
                ? 'Show the recovery words'
                : 'Write down the recovery words'}
          </button>
        )}
        {state.kept && joined == null && (
          <button className="soft" type="button" disabled={d.home.paused} onClick={recover}>
            Recover to another local phone
          </button>
        )}
        {joined != null && (
          <button
            className="solid"
            type="button"
            onClick={() => {
              d.finish()
              d.switchDevice(joined)
            }}
          >
            Open recovered phone
          </button>
        )}
      </section>
      {state.has_code && (
        <section className="card stack">
          <h2>Backups</h2>
          <p>
            Demo backups include changes confirmed on this device. Let it catch up first. Photos and
            device settings stay out of the file. Only this household in this browser can open it.
          </p>
          {daily ? (
            <>
              <h3>Automatic backup</h3>
              <small>{householdStamp(d, daily.at)} · In this browser</small>
              {!daily.ready && <small>Some changes may be missing from this earlier backup.</small>}
              {daily.current && daily.maker_belongs ? (
                <button
                  type="button"
                  className="soft"
                  disabled={!state.kept}
                  onClick={() => loaded(d.write('load_daily_demo', {}, 'Backup opened'))}
                >
                  Open automatic backup
                </button>
              ) : (
                <p>This automatic backup needs to be replaced.</p>
              )}
            </>
          ) : (
            <p>No automatic backup yet.</p>
          )}
          {d.home.backupIssue && <small>{d.home.backupIssue}</small>}
          <small>
            Updated about once a day while you use this browser. Resetting the household or clearing
            browser data erases local copies.
          </small>
          <h3>Saved by hand</h3>
          <div className="manualBackupStatus">
            <p aria-hidden={!d.home.pending}>Saving changes in this browser…</p>
            <div className="stack" aria-hidden={d.home.pending}>
              {copy ? (
                <>
                  <h3>
                    {householdStamp(d, copy.at)} · {Math.ceil(copy.size / 1024)} KB
                  </h3>
                  {!copy.ready && <small>Some changes may be missing from this earlier backup.</small>}
                  <small>
                    {!copy.current
                      ? 'Made with the previous key. Make a fresh backup.'
                      : !copy.maker_belongs
                        ? 'The device that made this backup was removed.'
                        : copy.signed
                          ? 'Signed by this household.'
                          : 'Encrypted local copy.'}
                  </small>
                </>
              ) : (
                <p>No local backup yet.</p>
              )}
            </div>
          </div>
          <button
            type="button"
            className="soft"
            onClick={() => {
              if (d.write('backup_demo', {}, 'Encrypted backup saved')) set('')
            }}
          >
            {copy ? 'Replace local backup' : 'Make a local backup'}
          </button>
          {copy && (
            <button
              className="soft"
              type="button"
              disabled={!copy.current || !copy.maker_belongs || !state.kept}
              onClick={() => loaded(d.write('load_demo', {}, 'Backup opened'))}
            >
              Bring in this backup
            </button>
          )}
          {state.kept && <FileBackup key={state.version} loaded={loaded} />}
          {report && <p role="status">{report}</p>}
        </section>
      )}
      <section className="card stack">
        <button
          type="button"
          disabled={d.home.paused || !!d.home.syncError}
          onClick={() =>
            state.version === null
              ? d.alert('Review your devices before making a new code.')
              : d.show('newRecovery', { version: state.version, first: !state.has_code })
          }
        >
          {state.has_code ? 'Make a new recovery code' : 'Make one'}
        </button>
        {state.has_code && (
          <small>
            Making a new code stops the old words working for everyone. Share the new words with the
            other grown-ups.
          </small>
        )}
        {(d.home.paused || d.home.syncError) && <small>{d.home.syncError || resumeSync}</small>}
      </section>
    </Sheet>
  )
}
