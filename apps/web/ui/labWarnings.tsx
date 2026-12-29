import { OpenFailed, TemporaryDemo } from './removed'
import { storageFull } from './store'
import { blank } from './setupMembers'
import type { LabSession } from './labSession'

export function LabWarnings({ session }: { session: LabSession }) {
  const {
    preferencesLost,
    warn,
    unsaved,
    retrySave,
    fail,
    error,
    held,
    home,
    retry,
    temporary,
    launch,
    offerRetry,
    sync,
    failed,
    showFailure,
    markNew,
    setDraft,
    leave,
  } = session
  return (
    <>
      {preferencesLost && (
        <div className="labError" role="status">
          <span>
            Browser preferences are blocked. Setup drafts and device preferences may be lost on reload.
          </span>
          <button onClick={() => warn(false)}>Dismiss</button>
        </div>
      )}
      {unsaved ? (
        <div className="labError diskFull" role="alert">
          <span>{storageFull}</span>
          <button
            autoFocus
            disabled={!retrySave}
            onClick={() => {
              fail('')
              retrySave?.()
            }}
          >
            {retrySave ? 'Try saving again' : 'Saving…'}
          </button>
        </div>
      ) : (
        !held &&
        (error || home?.error) && (
          <div className="labError" role="alert">
            <span>{error || home?.error}</span>
            {retry && <button onClick={() => launch(retry.slot, retry.index)}>Try again</button>}
            {temporary && <TemporaryDemo />}
            {home?.error ? (
              <button onClick={() => location.reload()}>Reload</button>
            ) : (
              <button
                onClick={() => {
                  offerRetry(undefined)
                  fail('')
                }}
              >
                Dismiss
              </button>
            )}
          </div>
        )
      )}
      {!unsaved && !error && !home?.error && home?.syncError && (
        <div className="labError" role="alert">
          <span>{home.syncError} You can keep editing locally.</span>
          <button onClick={sync}>Retry sync</button>
        </div>
      )}
      {failed && (
        <OpenFailed
          failure={failed.copy}
          retry={() => launch(failed.copy.slot, failed.requested)}
          close={(problem) => {
            showFailure(undefined)
            // The notice behind this dialog still has to say why.
            if (held) fail(problem)
          }}
          cleared={() => {
            showFailure(undefined)
            if (failed.copy.count > 1) {
              void launch(failed.copy.slot, failed.copy.index, true)
              return
            }
            if (failed.copy.slot === 'new') {
              markNew(false)
              setDraft(blank)
            }
            if (!home) leave()
          }}
        />
      )}
    </>
  )
}
