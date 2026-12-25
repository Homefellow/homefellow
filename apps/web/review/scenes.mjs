// Shared labels describe what to look for even without a matching simulator archive.
export const boardScenes = {
  byPerson: [
    'Today by person',
    'Each family member gets a column. Personal and kitchen layouts are saved separately.',
  ],
  threeDays: ['Three days', 'A three-day schedule with a fictional forecast for Chicago.'],
  basics: ['Just the basics', 'The compact preset includes the frame’s sample photos.'],
  forecast: [
    'Local forecast',
    'This seven-day example uses fictional weather. Location services stay off.',
  ],
  eventOwn: [
    'Household event',
    'Biscuit’s grooming can be edited in this household. Shared devices need a grown-up code.',
  ],
  eventBusy: [
    'Busy only',
    'Times remain visible after the calendar owner hides the event titles and places.',
  ],
}
export const personalScenes = {
  emptyToday: ['First day', 'One adult, no sample data and no connected calendars.'],
  quickAdd: [
    'Add from Today',
    'Choose an event, a to-do or a new page. The menu is anchored beside Add.',
  ],
  todaySearch: [
    'Search from Today',
    'Biscuit’s page, open to-dos and upcoming grooming appointment share one search.',
  ],
  todayChild: ['Eli’s Today', 'This is Eli’s simulated phone with child permissions.'],
  editEvent: ['Edit an event', 'Biscuit’s grooming belongs to the household calendar.'],
  editTodo: ['Edit a repeating to-do', 'The grooming interval starts from the most recent completion.'],
  booking: ['Book an appointment', 'Choose an existing event or make a new one.'],
}
export const homeScenes = {
  policy: [
    'Car insurance policy',
    'The temporary example links the Honda to Harbor Mutual. The policy number stays masked.',
  ],
  airFilter: ['Air filter', 'The Riveras have one furnace. In an empty home, choose the unit first.'],
  searchFurnace: [
    'Search by room and part',
    'Find the saved furnace by looking for its basement filter.',
  ],
  homeInsurance: [
    'Household insurance',
    'Coverage suggestions reflect the people, pets and vehicles already here.',
  ],
  homeCare: ['Family care', 'Choose a doctor or dentist for a family member.'],
  homeKitchen: ['Kitchen', 'Add an appliance and as many or as few details as you know.'],
  homeSystems: ['Home systems', 'Open the furnace or choose an air filter.'],
  homeVehicles: ['Vehicles', 'Check the Honda or add a repair shop.'],
  homePets: ['Pets', 'Open Biscuit or the practice that takes care of him.'],
  homeServices: ['Home services', 'Choose a plumber or another household service.'],
  homeUtilities: ['Utilities', 'Save a power or internet company.'],
  homeGone: [
    'No longer here',
    'The temporary example shows the Honda after a sale. Bring it back to restore its page.',
  ],
  catalogHealth: ['Add health insurance', 'Pick a company or type an unlisted name.'],
  catalogCompany: ['Save a company', 'Insurance type and coverage are optional.'],
  catalogDoctor: ['Choose a pediatrician', 'Enter a practice or use a local example.'],
  catalogVet: ['Choose a vet', 'A saved practice can take care of more than one pet.'],
  catalogFridge: [
    'Add a fridge from search',
    'The catalog opens with brands. A room alone is enough to save.',
  ],
  catalogCar: ['Add a car from search', 'Recognize a make, browse more or type it.'],
  catalogPilot: ['Add a Pilot from search', 'A model match goes directly to its model years.'],
  homeSearch: ['Search Home', 'Search for the vet returns the existing Paws & Claws page.'],
  homeMore: [
    'More questions',
    'Choose which family members a provider looks after. Not sure leaves the question open for the next visit.',
  ],
  searchVet: [
    'Add or find a vet',
    'Provider suggestions and matching household pages come from the local catalogs and core.',
  ],
  smoke: ['Smoke alarms', 'Six alarms use 9-volt batteries. Only the battery reminder is selected.'],
  water: ['Water heater', 'Fuel choices and a first flush date can be changed or skipped.'],
  labelExample: [
    'Appliance label',
    'This fictional example has selectable model and serial lines. There is no camera or OCR.',
  ],
  sam: ['Sam’s page', 'This is the device owner’s own family page.'],
  editSam: ['Edit Sam', 'The owner can edit the name, aliases and personal details here.'],
  eliBirthday: [
    'Eli’s birthday',
    'The birthday needs a month and day. The browser uses select menus in place of native wheels.',
  ],
  biscuitService: [
    'Log care',
    'Log one or more jobs for Biscuit. An exact day allows an optional to-do completion.',
  ],
  hondaService: ['Log maintenance', 'A visit can have an odometer reading, a partial date or a note.'],
  biscuitBorn: [
    'When was Biscuit born?',
    'Choose a year with an optional month and day. The browser uses select menus.',
  ],
  eli: ['Eli’s page', 'A person’s next birthday, to-dos and family links appear here.'],
  paws: ['The vet', 'The contact actions are local previews.'],
  editPaws: [
    'Edit Paws & Claws',
    'The browser uses a local confirmation to reveal a fictional account number.',
  ],
  history: ['Page history', 'Authorship and dates come from the core.'],
  vin: [
    'Vehicle identification number',
    'The North American VIN check runs locally. No camera is required.',
  ],
  pilot: ['Search for a model', 'Matching names and models come from the bundled catalog.'],
  solarBrand: ['Solar panel brand', 'Choose a bundled brand or type another.'],
  solarReview: ['Review solar panels', 'The example has 24 panels and a system size of 7.25 kW.'],
  batteryReview: ['Review a home battery', 'Choose a capacity or enter a decimal.'],
  inverterReview: ['Review an inverter', 'The type can be cleared without changing the brand.'],
  furnaceBrand: ['Furnace brand', 'Brand buttons include manual entry.'],
  furnaceAge: ['Appliance age', 'Pick an approximate age or leave it unknown.'],
  furnaceReview: ['Review a furnace', 'The browser uses manual label entry.'],
  honda: ['The Honda', 'Maintenance is organized as to-dos on the release branch.'],
  editHonda: [
    'Edit the Honda',
    'Choose Make or Model to search the catalog or type a name. A different make clears the old model and year.',
  ],
  hondaModel: [
    'Change the model',
    'Open Model on the Honda’s page. Earlier values are retained in History.',
  ],
  hondaYear: ['Change the model year', 'Choose a vehicle year, remove the current value or keep it.'],
  hondaOil: [
    'Oil change interval',
    'An interval is a count and a unit. This draft belongs to the Honda.',
  ],
  furnace: ['The furnace', 'A filter reminder belongs to the furnace.'],
  editFurnace: ['Edit the furnace', 'An exact installation date replaces the approximate age.'],
  biscuit: ['Biscuit’s page', 'The inspector includes the sample grooming and care history.'],
  pictureBiscuit: [
    'Biscuit’s picture',
    'Change the drawing or fit a bundled example. No camera or personal library.',
  ],
  fitBiscuit: [
    'Fit Biscuit’s photo',
    'Drag or pinch a sample. The browser includes keyboard and step controls on all layouts.',
  ],
  editBiscuit: ['Edit a pet', 'Photo choices and partial date controls differ from native.'],
  add: ['Add to Home', 'Search includes the bundled catalogs and existing household names.'],
  addPerson: ['Add a person', 'Only fictional data is stored. This form uses built-in portraits.'],
  addDog: ['Add a dog', 'Select a picture, colour or more details.'],
  car: ['Choose a vehicle', 'The demo supports VIN entry without a camera.'],
  carMake: ['Choose a make', 'Makes are taken from the bundled catalog.'],
  carModel: [
    'Choose a model',
    'The example already has a Honda. This build shows the last model year where known.',
  ],
  carRenewal: [
    'Registration renewal',
    'The reminder date follows the selected month and year. A rule creates the to-do after saving.',
  ],
  carAdded: [
    'Review a car',
    'Pick a registration month and year. Save records the details and any renewal to-do together.',
  ],
  carYear: ['Choose a year', 'Choose a year or enter a different one in the browser.'],
  fridge: ['Choose a fridge brand', 'Appliance brands come from the shared bundled list.'],
  fridgeQuestion: [
    'Does the fridge have a filter?',
    'The family has chosen an LG fridge less than five years old.',
  ],
  waterFilter: ['Fridge filter', 'The example has a water filter.'],
  service: ['Maintenance', 'The furnace example uses a sample size and service schedule.'],
  helper: ['Choose a provider', 'Icons use web equivalents of SF Symbols.'],
  helperFor: ['Who the vet helps', 'The example provider is ready to link to Biscuit.'],
  insurer: ['Choose an insurer', 'Business and address book choices use fictional examples.'],
  cover: ['Who is covered?', 'Save the company on its own or choose insurance and who is covered.'],
  vet: ['Which vet?', 'Business and contact lookups use local examples.'],
  links: ['Who helps', 'Existing relationships are listed above the editor.'],
  note: ['Add a note', 'The browser does not draw a software keyboard.'],
}
export const setupScenes = {
  restored: [
    'Restored without keys',
    'A fresh demo phone has records but no keys. A new local invitation, recovery or clearing the copy are available.',
  ],
  removed: [
    'Device removed',
    'A disconnected phone can read its last Home pages. Removed displays cannot open them.',
  ],
  naming: ['Name the household', 'The local preview also has a shortcut into the populated Riveras.'],
  meetEmpty: [
    'Who lives here?',
    'The empty family step. The browser leaves the keyboard to the system.',
  ],
  typingName: ['Add a grown-up', 'Sam is still being typed in this draft.'],
  familySetup: [
    'People and pets',
    'Two grown-ups, two children and Biscuit. No record is saved until the family continues.',
  ],
  parentPicture: ['Your picture', 'The first adult cannot remove themselves or choose a child role.'],
  childPicture: [
    'Child’s picture and role',
    'Eli can change role or portrait before the family starts.',
  ],
  petPicture: [
    'Pet picture and kind',
    'Biscuit’s name, kind, picture and colour are part of this draft.',
  ],
  familyWeek: [
    'Example week for a family',
    'The example uses the people and pet from setup. Skipping leaves the calendar empty.',
  ],
  familyCalendars: [
    'Choose calendar owners',
    'Preview the shared Family calendar and busy times from Work. A Mac can also choose a sample town. No account is connected.',
  ],
  calendarReview: [
    'Review the week',
    'Family shares full events. Work shares busy times only. Nothing is imported until Next.',
  ],
  familyInvite: [
    'Invite a grown-up',
    'Add a device for Sam, invite Jo or set up the kitchen in this local demo.',
  ],
  calendars: ['Example calendars', 'This browser offers a local sample. No account is connected.'],
  joinWhich: [
    'Choose your name',
    'An admitted device has a local copy and no person yet. Grown-ups and children get different choices.',
  ],
  waiting: [
    'Waiting for a copy',
    'The local mailbox has expired older deliveries. A new device asks for an encrypted copy and waits for another member. Resume local sync to continue.',
  ],
  copyArrived: [
    'Copy received',
    'Another simulated device answered the request. Continue to choose a name on the newly joined device.',
  ],
  overdue: [
    'An older copy',
    'Jo missed a month of deliveries. Ask another device, open a local encrypted backup, or carry on while waiting. Check Groceries for Ripe pears after recovery.',
  ],
  copyGap: [
    'Carry on with a gap',
    'Jo is working with an older copy. Add something, resume local sync and verify that the missing pears arrive alongside the new item.',
  ],
  copyBackup: [
    'Bring in a backup',
    'Jo opened the encrypted example backup. The missing grocery is back on this device. Sync is still paused.',
  ],
  joinPicture: [
    'A picture for you',
    'Alex joins the fictional Riveras. The face tray uses the bundled portraits.',
  ],
  joinCalendar: [
    'Match calendars',
    'The new device can link an existing calendar, add a separate example or skip.',
  ],
  join: ['Accept an invite', 'The invite joins simulated devices in this browser.'],
  recover: ['Find a household', 'The demo recovery key stays inside the browser.'],
  joinFrame: ['Set up a Family Screen', 'A fresh pairing code for two devices in this browser.'],
}
export const settingsScenes = {
  appSettings: ['Household apps', 'Only grown-ups can turn apps on or off.'],
  weather: ['Weather settings', 'A demo town can be shared with the kitchen.'],
  about: ['About', 'Local diagnostics and browser component licences.'],
  settings: ['Settings', 'Settings controls are grouped into two columns on larger displays.'],
  settingsCalendars: ['Calendar sharing', 'Sharing is applied to the example calendar readings.'],
  devices: ['Devices', 'The seeded household has four simulated devices.'],
  newPhone: [
    'A new phone of mine',
    'A simulated phone joins with this person already chosen. No scanning or remote link.',
  ],
  otherPhone: [
    'Another phone',
    'A phone has no Family Screen switch. Only a tablet or frame can be shared.',
  ],
  removePhone: [
    'Remove a phone',
    'Confirmation rotates the household key. The removed phone retains its last Home pages.',
  ],
  hub: [
    'Devices with a home hub',
    'This temporary household adds a fifth device. The hub joins without a personal page.',
  ],
  hubSettings: [
    'Home hub',
    'Grown-ups can grant four write permissions. Each device can choose a sample address.',
  ],
  screenSettings: ['Kitchen settings', 'Changes here affect the shared kitchen while it is open.'],
  pair: ['Invite someone', 'In this demo a single-use invite stays in the local simulation.'],
  recovery: ['Recovery code', 'A generated demo key and an encrypted backup can be kept locally.'],
  movingOut: ['Moving out', 'Only a grown-up can take someone through the move.'],
}
export const listExamples = {
  boardChores: [
    'Today · Chores and groceries',
    'Scroll the cards while the date, people and search stay at the top.',
  ],
  boardDraft: [
    'Today · Adding groceries',
    'Apricots is ready to add. Return keeps the field in view as the list grows.',
  ],
  groceryDraft: [
    'Typing a grocery',
    'Pears is an unsent draft. Return adds it and keeps focus in the field.',
  ],
  groceryEdit: ['Saved item', 'Cheddar was changed to Pears ripe. Undo is available above the list.'],
  groceryCheck: ['Checked item', 'Pears ripe has just moved to Ticked off.'],
  groceryUndo: ['Undo a check', 'Pears ripe is back in the shopping list.'],
  packingList: ['An empty list', 'A second shared list has just been created.'],
  renamedList: ['A renamed list', 'Packing was renamed Packing checklist.'],
}
export const familyScenes = {
  handoff: [
    'Share into Homefellow',
    'Try opening pictures or a CSV from the browser’s file picker, or use examples.',
  ],
  openCsv: ['Open a shared CSV', 'Preview and map two fictional addresses before choosing Import.'],
  savePhotos: [
    'Save to Photos',
    'Select which sample pictures to save and choose an existing collection or make a new one.',
  ],
  privateList: [
    'Private list',
    'This fictional gift list is only available to permitted personal devices. The Family Screen cannot read it.',
  ],
  listOptions: [
    'List actions',
    'The private list has a control for showing it on Family Screens. Its name stays off the frame until sharing changes.',
  ],
  deleteList: [
    'Delete a list',
    'Deletion requires confirmation. Undo restores a deleted list and its contents.',
  ],
  itemMenu: [
    'Grocery item actions',
    'See who last added the item. Editing and removal are for grown-ups.',
  ],
  editItem: [
    'Edit an item',
    'Save changes through the household log. The browser leaves the keyboard to the system.',
  ],
  listSwipe: [
    'Swipe a grocery',
    'Swipe left to reveal Edit and Remove. Hold the item or use its menu to see who added it.',
  ],
  tickedItems: ['Ticked off', 'The drawer has its own scroll area and leaves the list visible.'],
  shareList: [
    'Share a list',
    'Copy or save the remaining items locally. Private lists have no share action.',
  ],
  editList: [
    'Edit Groceries',
    'Groceries can change its name and picture. This built-in list cannot be made private or deleted.',
  ],
  addList: ['New list', 'Choose a picture and whether to keep it off Family Screens.'],
  listen: [
    'Add several items',
    'Type or edit a local example, or install Listen to review recordings or save an item at each pause.',
  ],
  newChore: ['New chore', 'The illustrated suggestions and icons differ from native.'],
  newReward: ['New reward', 'Suggestions use the core’s star choices.'],
  rewardReached: [
    'Reward reached',
    'After two chores Eli has earned Movie night. Reduced motion keeps the ring and hides the falling stars.',
  ],
}
export const frameScenes = {
  frameAllDay: [
    'All-day plans',
    'School holiday appears once above the people. Shared Day includes a to-do row when something is due.',
  ],
  type: [
    'Type groceries',
    'This sheet keeps the last additions in view. A software keyboard appears on touch devices.',
  ],
  filter: ['Filter by Eli', 'Personal and shared filters are independent.'],
  who: ['Who did it?', 'Records a to-do completion on behalf of a family member.'],
  ticked: ['A finished chore', 'Feed Biscuit has earned two stars on this screen.'],
  code: [
    'Grown-up code',
    'A grown-up can approve taking back a star here. No system keyboard is shown.',
  ],
  rewardReached: [
    'Reward reached',
    'Eli completed two chores to earn Movie night. Reduced motion keeps the celebration still.',
  ],
  give: ['Mark given', 'The grown-up code is required before the goal restarts.'],
  dimmed: ['After dark', 'Simulated dimming affects the app palette only.'],
  help: [
    'Keeping the screen on',
    'The browser can request a wake lock. App pinning and Guided Access stay with the device.',
  ],
  framePhotoGate: [
    'Photo frame access',
    'The shared example asks for its code before showing the local selection.',
  ],
  framePhotos: [
    'Photo frame',
    'The temporary Kitchen accepts 2468 through the core. Local picks, paintings and frame collections stay separate.',
  ],
  framePicker: [
    'Choose resting photos',
    'Choose a file from this device or select a sample. These choices stay on one screen.',
  ],
  photoRest: [
    'Resting with a photo',
    'Skipping stones was chosen from the local sample album. The picture fills the display in either orientation.',
  ],
  hubFrame: [
    'Photo frame with a hub',
    'Choose Example hub in this temporary household for three local albums. No photo server is contacted.',
  ],
}
export const formScenes = {
  beforeTodo: [
    'Before another to-do',
    'Choosing the task again reopens the list. Changes to its deadline also move the linked to-do.',
  ],
  firstDue: [
    'First due date',
    'Choosing Not sure allows a first due date without recording a past completion.',
  ],
  eventCalendar: [
    'Choose another day',
    'The calendar uses the household week start. Arrow keys move the focus and Return chooses a date.',
  ],
  todoAbout: [
    'What’s the to-do about?',
    'Choose people, pets and household items. Done applies the links to the draft. Escape cancels them.',
  ],
}
export const macPhotoScenes = {
  photoSources: ['Add photos on Mac', 'Choose fictional files or try the bundled examples.'],
  sampleFiles: ['From files', 'Select local pictures or try the examples by name.'],
  curate: [
    'Choose a folder',
    'Choose or drop fictional pictures, or open a sample folder. The first 300 pictures are compared locally.',
  ],
  curateFolder: [
    'Curate a folder',
    'People, relevance and similar shots use labels for the supplied artwork.',
  ],
}
export const collectionScenes = {
  missingAddress: [
    'Missing addresses',
    'The Nguyens have an incomplete address. Filters apply to the current address book.',
  ],
  bookMenu: ['Address book options', 'On Mac this menu also acts on the selected household.'],
  addressCheck: ['Address check', 'Read or copy an example address request. No messages are sent.'],
  removeContact: [
    'Remove a household',
    'A confirmation appears before removal. Undo restores this address and its cards.',
  ],
  collectionMenu: [
    'Collection options',
    'On Mac the menu also offers an export for a holiday card collection.',
  ],
  contacts: ['Address book', 'Sample households are fictional. The address book is separate from Home.'],
  editContact: ['Edit a household', 'Edit a fictional mailing address.'],
  contact: ['Mailing address', 'The Miller family record uses the example address on file.'],
  addContact: ['Add a household', 'Address checks use the browser’s local copy controls.'],
  importCsv: ['Import addresses', 'Try the built-in rows or a CSV with fictional names and addresses.'],
  exportCsv: ['Export addresses', 'The exported list reflects the chosen card year.'],
  hubPhotos: [
    'Photos with a home library',
    'This phone has chosen the example hub. Other devices make their own choice.',
  ],
  hubLibrary: [
    'Home library',
    'The library uses ten bundled illustrations with sample dates and tags. No home network is contacted.',
  ],
  hubSelection: [
    'Selecting from the library',
    'Filters can be combined, and photos already in the collection are skipped.',
  ],
  hubPhoto: ['Library preview', 'This example photo can be added to a household collection.'],
  photos: ['Photos', 'Use the Rivera photos or add fictional pictures from this device.'],
  collection: ['Holiday collection', 'Votes and order belong to the selected collection.'],
  photoFilter: [
    'Show photos',
    'The touch layout keeps the filters in a sheet. Mac shows them above the grid.',
  ],
  photoGroups: [
    'Group shots',
    'Three or more people. The Rivera examples have labels. Other proofs are checked on this device.',
  ],
  editCollection: ['Edit a collection', 'The name, notes and card year belong to this collection.'],
  shot: ['One photo', 'A sample image opens at the available browser size.'],
  newCollection: ['New collection', 'The browser asks for a name and collection type.'],
  addPhotos: ['Choose photos', 'Only small copies of the pictures you choose reach the household.'],
  cardKit: ['Holiday card kit', 'Review the selection and optional addresses before sharing or saving.'],
  ask: ['Ask', 'The local model is optional. A clean browser has no downloaded model or chats.'],
  askDemo: [
    'Ask about the weekend',
    'This temporary example starts with an editable draft. The visitor’s three recorded suggestions work without a model download.',
  ],
  askUntagged: [
    'Calendar with names in the titles',
    'This isolated calendar adds Mango and Dr Okafor. The extra appointments mention family members in their titles without linking them as attendees.',
  ],
  askVoice: [
    'Voice',
    'The browser waits for you to start recording and review the transcript. There is no wake word.',
  ],
  voiceSettings: [
    'Voice settings',
    'Downloads are separate for dictation and read-aloud. The optional preview files determine availability.',
  ],
  askAbout: [
    'Ask about Biscuit',
    'The question stays on this device. Compact Mac windows use a sheet. Large Mac windows show it beside the page.',
  ],
  chats: [
    'Chats',
    'History starts empty. The browser includes a Close button in the drawer and uses a local model.',
  ],
  askModel: [
    'Ask settings',
    'Availability depends on whether the local server has the verified model file.',
  ],
  askHelp: ['How Ask works', 'Voice is optional. The computer and hub choices use local examples.'],
}
