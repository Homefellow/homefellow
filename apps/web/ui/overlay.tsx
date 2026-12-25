import { AirFilterSheet } from './airFilter'
import { Reminders } from './reminders'
import { TodoMenu } from './todoRowActions'
import { HubPhoto } from './hubLibrary'
import { Handoff } from './handoff'
import { VoiceStage } from './voice/stage'
import { VoiceSettings } from './voice/controls'
import { MoreQuestions } from './questions'
import { Forecast, WeatherSettings } from './weather'
import { WhoDidIt } from './pad'
import { AskSheet } from './ask/view'
import { AppPicker } from './apps'
import { EnableApp } from './appLibrary'
import { PhotoSheet } from './photos'
import { BookSheet } from './book'
import { SettingsSheet } from './settings'
import { FrameHelp } from './frame'
import { Add } from './add'
import { HomeSheet, SearchHome, LocalAction } from './home'
import { DayMenu, EventDetail, EventForm, EventAnnotation } from './calendar'
import { TaskAboutSheet } from './personalFields'
import { TaskDetail, TaskForm, Booking } from './tasks'
import { CalendarDays, ListChecks, House } from 'lucide-react'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { ListSheet } from './lists'
import { ChoreSheet } from './chores'
import { Customize } from './today'

export function Overlay() {
  const d = useDevice(),
    s = d.sheet!
  switch (s.name) {
    case 'hubPhoto':
      return <HubPhoto />
    case 'incoming':
      return <Handoff />
    case 'weather':
      return <WeatherSettings />
    case 'voiceSettings':
    case 'removeVoice':
      return <VoiceSettings />
    case 'askVoice':
      return <VoiceStage modal />
    case 'forecast':
      return <Forecast />
    case 'askSettings':
    case 'chats':
    case 'replyMenu':
    case 'deleteChat':
    case 'askHelp':
    case 'askAbout':
    case 'removeModel':
    case 'editProposal':
      return <AskSheet />
    case 'picker':
      return <AppPicker />
    case 'enableApp':
      return <EnableApp />
    case 'editCollection':
    case 'sampleFiles':
    case 'photoSources':
    case 'photoFilter':
    case 'curate':
    case 'addPhotos':
    case 'pickedPhotos':
    case 'collectionMenu':
    case 'shot':
    case 'removeCollection':
    case 'cardKit':
      return <PhotoSheet />
    case 'editContact':
    case 'removeContact':
    case 'contactMenu':
    case 'bookMenu':
    case 'addressCopy':
    case 'importCsv':
    case 'exportCsv':
      return <BookSheet />
    case 'help':
    case 'framePhotos':
    case 'frameNote':
      return <FrameHelp />
    case 'airFilter':
      return <AirFilterSheet />
    case 'add':
      return <Add />
    case 'customize':
      return <Customize />
    case 'dayMenu':
    case 'dayAdd':
      return <DayMenu />
    case 'create':
      return (
        <Sheet title="Add">
          <section className="card">
            <Row
              title={d.android ? 'New event' : 'Add an event'}
              icon={!d.android && <CalendarDays />}
              onClick={() => {
                d.close()
                d.show('newEvent')
              }}
            />
            <Row
              title={d.android ? 'New to-do' : 'Add a to-do'}
              icon={!d.android && <ListChecks />}
              onClick={() => {
                d.close()
                d.show('newTodo')
              }}
            />
            <Row
              title={d.android ? 'Add to Home' : 'Add to home…'}
              icon={!d.android && <House />}
              onClick={() => {
                d.close()
                d.show('add')
              }}
            />
          </section>
        </Sheet>
      )
    case 'itemMenu':
    case 'shareList':
    case 'item':
    case 'type':
    case 'addList':
    case 'editList':
    case 'listMore':
    case 'removeList':
    case 'listen':
      return <ListSheet />
    case 'takeStar':
    case 'give':
    case 'chore':
    case 'reward':
    case 'choreMenu':
    case 'rewardMenu':
    case 'plusChore':
    case 'reached':
      return <ChoreSheet />
    case 'who':
      return <WhoDidIt />
    case 'event':
    case 'eventMenu':
      return <EventDetail />
    case 'newEvent':
    case 'editEvent':
    case 'removeEvent':
      return <EventForm />
    case 'eventNote':
    case 'eventPeople':
      return <EventAnnotation />
    case 'taskAbout':
      return <TaskAboutSheet />
    case 'newTodo':
    case 'editTodo':
      return <TaskForm />
    case 'todo':
      return <TaskDetail />
    case 'todoMenu':
      return <TodoMenu />
    case 'booking':
      return <Booking />
    case 'reminders':
      return <Reminders />
    case 'search':
      return <SearchHome />
    case 'moreQuestions':
      return <MoreQuestions />
    case 'localAction':
      return <LocalAction />
    case 'service':
    case 'restock':
    case 'editEntity':
    case 'comingUp':
    case 'vehiclePicker':
    case 'entityMore':
    case 'fact':
    case 'factMenu':
    case 'newFact':
    case 'links':
    case 'addToPage':
    case 'picture':
    case 'allFaces':
    case 'fitPicture':
    case 'note':
    case 'noteMenu':
    case 'gone':
    case 'merge':
    case 'deleteEntity':
    case 'history':
      return <HomeSheet />
    case 'pair':
    case 'settingsDevice':
    case 'screenCode':
    case 'resetLocal':
    case 'removeDevice':
    case 'newRecovery':
    case 'recoveryWords':
    case 'recovery':
    case 'devices':
    case 'movingOut':
    case 'moveUnlock':
    case 'household':
    case 'timeZone':
    case 'licences':
    case 'people':
    case 'calendars':
    case 'about':
    case 'appSettings':
      return <SettingsSheet />
    default: {
      const unknown: never = s
      throw new Error('Unknown sheet ' + String(unknown))
    }
  }
}
