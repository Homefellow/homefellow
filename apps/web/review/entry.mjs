// Begin in the real Add sheet so each saved form is also tested through
// the preceding catalog and person choices, including the Back path.
const car = [/^A car or bike/]
const make = [...car, 'Car']
const model = [...make, 'Honda']
const appliance = [/^Something at home/]
const furnace = [...appliance, 'Furnace']
const age = [...furnace, 'Carrier']
const changeFilter = { toggle: 'Remind me to change the filter' }
const service = [...age, '5 to 10 years', '16 × 25 × 1', changeFilter, '3 to 6 months ago']
const fridge = [...appliance, 'Fridge']
const helper = [/^Someone who helps/]
const vet = [...helper, 'Vet']
const steps = {
  addPerson: [/^Someone In the family/],
  addDog: ['A pet', 'Dog'],
  car,
  carMake: make,
  carModel: model,
  carAdded: [...model, 'Pilot'],
  carRenewal: [...model, 'Pilot'],
  vin: [...car, /^(Enter a VIN|Type the VIN)$/],
  helper,
  vet,
  insurer: [...helper, 'Insurer'],
  cover: [...helper, 'Insurer'],
  helperFor: [...vet, 'Type a name'],
  smoke: [...appliance, 'Smoke alarm', 'First Alert', 'Don’t know'],
  water: [
    ...appliance,
    'Water heater',
    'Rheem',
    'More than 10',
    'Gas',
    'Tank',
    { toggle: 'Remind me to flush the tank yearly' },
    'Never',
  ],
  solarBrand: [...appliance, 'Solar panels'],
  solarReview: [...appliance, 'Solar panels', 'Canadian Solar', '24'],
  inverterReview: [...appliance, 'Inverter', 'Enphase'],
  batteryReview: [...appliance, 'Home battery', 'Tesla'],
  furnaceBrand: furnace,
  furnaceAge: age,
  service,
  furnaceReview: [...service, 'Next', 'Basement'],
  labelExample: [
    ...age,
    'Don’t know',
    changeFilter,
    '1 to 3 months ago',
    'Next',
    'Basement',
    /Add the label/,
    'Pick from an example label',
  ],
  fridge,
  fridgeQuestion: [...fridge, 'LG', 'Under 5 years'],
  waterFilter: [...fridge, 'LG', 'Under 5 years', 'Yes', changeFilter, '1 to 3 months ago'],
}
export async function entryJourney({ page, button, scene, start }) {
  if (!Object.hasOwn(steps, scene)) return false
  await start('add')
  const form = page.getByRole('dialog')
  const tap = (name) => button(form, name).click()
  for (const name of steps[scene]) {
    if (name.toggle) await form.getByRole('switch', { name: name.toggle }).check()
    else await tap(name)
  }
  if (scene === 'waterFilter' || scene === 'service') {
    // Confirm the proposed job below the last-change choice, then revisit
    // the answers at the top, just as when opening the draft from its link.
    const task = scene === 'service' ? /Change the furnace.s filter/ : /Change the fridge.s water filter/
    await form.getByText(task).first().waitFor()
    await form.locator('.sheetBody').evaluate((el) => el.scrollTo(0, 0))
  }
  if (scene === 'addDog') {
    await form.getByLabel('Name', { exact: true }).fill('Pepper')
    await tap('More about Pepper')
    await form.getByLabel('Name', { exact: true }).focus()
    await form.locator('.sheetBody').evaluate((el) => el.scrollTo(0, 0))
  }
  if (scene === 'solarReview') await form.getByLabel('System size (kW)', { exact: true }).fill('7.25')
  if (scene === 'cover') {
    await form.getByLabel('Name', { exact: true }).fill('Prairie Cover')
    await tap('Next')
  }
  if (scene === 'helperFor') {
    await form.getByLabel('Name', { exact: true }).fill('Riverside Vets')
    await tap('Next')
  }
  if (scene === 'carAdded' || scene === 'carRenewal') {
    await tap('2019')
    if (scene === 'carRenewal') {
      await tap('Registration renewal (optional)')
      await tap('Mar')
      // Revisit the summary, which now includes the selected renewal.
      await form.locator('.sheetBody').evaluate((el) => el.scrollTo(0, 0))
    }
  }
  if (scene === 'smoke') {
    await form.getByLabel('How many smoke alarms?').fill('6')
    await tap('9-volt')
    await form.getByRole('switch', { name: 'Remind me to change the batteries yearly' }).check()
    await tap('Last year')
  }
  return true
}
