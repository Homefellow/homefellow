import { VoiceStage } from './voice/stage'
import { Ask } from './ask/view'
import { AppLibrary } from './appLibrary'
import { Photos } from './photos'
import { Contacts } from './book'
import { Settings } from './settings'
import { FrameDay, FrameWeek, Rest } from './frame'
import { Home } from './home'
import { Calendar } from './calendar'
import { Tasks } from './taskIndex'
import { useDevice } from './deviceContext'
import { Lists } from './lists'
import { Chores } from './chores'
import { Today } from './today'

export function Page() {
  const d = useDevice(),
    r = d.route
  switch (r.name) {
    case 'today':
      return <Today />
    case 'rest':
    case 'night':
      return <Rest />
    case 'week':
      return d.shared ? <FrameWeek /> : <Calendar />
    case 'day':
      return d.shared ? <FrameDay /> : <Calendar />
    case 'lists':
    case 'list':
      return <Lists />
    case 'chores':
      return <Chores />
    case 'calendar':
    case 'month':
      return <Calendar />
    case 'todos':
      return <Tasks />
    case 'settings':
      return <Settings />
    case 'apps':
      return d.shared ? <Today /> : <AppLibrary />
    case 'area':
    case 'home':
    case 'entity':
    case 'comingUp':
      return <Home />
    case 'contacts':
      return <Contacts />
    case 'photos':
      return <Photos />
    case 'ask':
      return <Ask />
    case 'askVoice':
      return <VoiceStage chat={(bar) => <Ask voiceBar={bar} />} />
    default: {
      const unknown: never = r
      throw Error('Unknown page ' + String(unknown))
    }
  }
}
