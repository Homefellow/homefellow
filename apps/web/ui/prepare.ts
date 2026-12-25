// Each fresh Riveras session generates new identities and a new mailbox.
// Do the CPU-heavy membership, signing and initial sync off the UI thread.
// Only the fictional household is constructed here. A previous snapshot,
// user-entered draft or local Ask chat never needs to enter this worker.
import { untaggedCalendar } from './untagged'
import { largeHousehold } from './scale'
import { prepareRiveras } from './riveras'
import { seed } from './contracts/storage'

self.onmessage = async ({ data }: MessageEvent<unknown>) => {
  try {
    if (!seed(data)) throw Error('Invalid device request.')
    const core = await prepareRiveras(
      data.module,
      data.at,
      data.day,
      (stage) => self.postMessage({ stage }),
      data.large ? largeHousehold : data.untagged ? untaggedCalendar : undefined,
    )
    const image = core.snapshot()
    self.postMessage({ image }, { transfer: image.files.map(([, bytes]) => bytes.buffer) })
  } catch (e) {
    self.postMessage({
      error: e instanceof Error ? e.message : 'Couldn’t prepare the example household.',
    })
  }
}
