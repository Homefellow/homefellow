// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.
import * as d from '../decode'
import {
  addedWith,
  agenda,
  applianceChoices,
  cardYearChange,
  contact,
  contactChange,
  contactsFilter,
  csvExport,
  csvExported,
  csvImport,
  csvImported,
  csvPreview,
  detailField,
  dueTodo,
  entityPage,
  entityType,
  guidedAnswer,
  householdChange,
  listForm,
  newContact,
  newEntity,
  newPhotoCollection,
  newTodo,
  pageEdit,
  photoCollection,
  photoCollectionChange,
  photoCollectionPage,
  photoCollectionsFilter,
  reminder,
  serviceDraft,
  todoChange,
} from './records'
import { wire } from './wire'
import { serviceDelivery } from './serviceDelivery'
import { serviceReceipt } from './serviceReceipt'
import { eventAdded, eventCreation } from './events'
import { listAddition } from './listAddition'
import { guidedQuestion } from './questions'
import { selection } from './selectedPhotos'

export const saved = d.shape({ id: d.rowId, entry: d.nullable(d.rowId), repeated: d.optional(d.flag) })
const createdCollection = d.refine(
  d.both(saved, d.shape({ collection: d.rowId })),
  (v) => v.collection === v.id,
)
export const householdSaved = d.shape({
  id: d.oneOf('household'),
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
})
export const questionSaved = d.either(saved, householdSaved)
const merged = d.both(saved, d.shape({ entry: d.rowId, merged_access: d.optional(d.revision) }))
const completed = d.both(saved, d.shape({ next: d.nullable(dueTodo) }))
const ticked = d.refine(d.both(completed, d.shape({ tick: d.rowId })), (v) => v.tick === v.id)

export const generatedOperations = {
  undo: {
    write: true,
    args: d.shape({
      entry: d.rowId,
    }),
    reply: d.shape({ entry: d.rowId, undoes: d.rowId }),
  },
  add_event: {
    write: true,
    args: eventCreation,
    reply: eventAdded,
  },
  set_household: {
    write: true,
    args: d.shape({
      change: householdChange,
    }),
    reply: householdSaved,
  },
  plan_registration: {
    write: false,
    args: d.shape({
      today: d.fullDate,
      expires: d.optional(d.partial),
    }),
    reply: wire.plan_registration.reply,
  },
  plan_appliance: {
    write: false,
    args: d.shape({
      entity: newEntity,
      with: d.optional(addedWith),
      choices: applianceChoices,
    }),
    reply: wire.plan_appliance.reply,
  },
  add_entity: {
    write: true,
    args: d.shape({
      entity: newEntity,
      with: d.optional(addedWith),
    }),
    reply: d.refine(saved, (r) => r.entry !== null),
  },
  edit_entity: {
    write: true,
    args: d.shape({
      entity: d.rowId,
      edit: pageEdit,
    }),
    reply: saved,
  },
  merge_people: {
    write: true,
    args: d.shape({
      from: d.rowId,
      into: d.rowId,
    }),
    reply: merged,
  },
  add_uses: {
    write: true,
    args: d.shape({
      provider: d.rowId,
      job: d.text,
      entities: d.arrayOf(d.nullable(d.rowId)),
    }),
    reply: saved,
  },
  service_delivery: {
    write: false,
    args: d.shape({
      entity: d.rowId,
    }),
    reply: serviceDelivery,
  },
  acknowledge_service: {
    write: true,
    args: d.shape({
      entity: d.rowId,
      delivery: d.text,
    }),
    reply: d.shape({ acknowledged: d.yes }),
  },
  save_service: {
    write: true,
    args: d.shape({
      entity: d.rowId,
      service: serviceDraft,
      revision: d.optional(d.revision),
      track_delivery: d.optional(d.flag),
    }),
    reply: serviceReceipt,
  },
  restock_supply: {
    write: true,
    args: d.shape({
      entity: d.rowId,
      list: d.rowId,
      detail: d.nonempty,
      item: d.nonempty,
    }),
    reply: saved,
  },
  remove_service: {
    write: true,
    args: d.shape({
      revision: d.revision,
      service: d.rowId,
    }),
    reply: serviceReceipt,
  },
  entity_page: {
    write: false,
    args: d.shape({
      entity: d.rowId,
      today: d.fullDate,
    }),
    reply: d.shape({ page: entityPage }),
  },
  details_for: {
    write: false,
    args: d.shape({
      type: entityType,
      kind: d.optional(d.text),
    }),
    reply: d.shape({ details: d.arrayOf(detailField) }),
  },
  guided_questions: {
    write: false,
    args: d.shape({
      limit: d.optional(d.natural),
    }),
    reply: d.shape({ questions: d.arrayOf(guidedQuestion) }),
  },
  answer_question: {
    write: true,
    args: d.shape({
      question: d.nonempty,
      answer: guidedAnswer,
      place: d.optional(d.nullable(d.text)),
      revision: d.optional(d.revision),
    }),
    reply: questionSaved,
  },
  add_todo: {
    write: true,
    args: newTodo,
    reply: d.refine(d.both(saved, d.shape({ todo: d.rowId })), (v) => v.id === v.todo),
  },
  change_todo: {
    write: true,
    args: d.shape({
      todo: d.rowId,
      change: todoChange,
    }),
    reply: saved,
  },
  tick: {
    write: true,
    args: d.shape({
      todo: d.rowId,
      on: d.fullDate,
      done_by: d.optional(d.rowId),
      reminder: d.optional(reminder),
    }),
    reply: ticked,
  },
  skip: {
    write: true,
    args: d.shape({
      todo: d.rowId,
      on: d.fullDate,
      reminder: d.optional(reminder),
    }),
    reply: completed,
  },
  remove_todo: {
    write: true,
    args: d.shape({
      todo: d.rowId,
      revision: d.revision,
    }),
    reply: saved,
  },
  agenda: {
    write: false,
    args: d.shape({
      from: d.moment,
      to: d.moment,
      include_cancelled: d.optional(d.nullable(d.flag)),
      include_gone: d.optional(d.nullable(d.flag)),
      for_display: d.optional(d.nullable(d.flag)),
    }),
    reply: d.shape({ agenda }),
  },
  save_list: {
    write: true,
    args: d.shape({
      form: listForm,
    }),
    reply: saved,
  },
  remove_list: {
    write: true,
    args: d.shape({
      list: d.rowId,
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  add_list_items: {
    write: true,
    args: listAddition,
    reply: saved,
  },
  tick_list_item: {
    write: true,
    args: d.shape({
      item: d.rowId,
      ticked: d.optional(d.flag),
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  remove_list_item: {
    write: true,
    args: d.shape({
      item: d.rowId,
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  edit_list_item: {
    write: true,
    args: d.shape({
      item: d.rowId,
      text: d.text,
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  clear_ticked: {
    write: true,
    args: d.shape({
      list: d.rowId,
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  tick_chore: {
    write: true,
    args: d.shape({
      chore: d.rowId,
      child: d.rowId,
      on: d.fullDate,
      revision: d.optional(d.revision),
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  take_back_star: {
    write: true,
    args: d.shape({
      tick: d.rowId,
      entry: d.optional(d.rowId),
      code: d.optional(d.text),
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  give_reward: {
    write: true,
    args: d.shape({
      reward: d.rowId,
      on: d.fullDate,
      revision: d.optional(d.revision),
      code: d.optional(d.text),
      by: d.optional(d.rowId),
    }),
    reply: saved,
  },
  undo_on_screen: {
    write: true,
    args: d.shape({
      entry: d.rowId,
    }),
    reply: saved,
  },
  contacts_list: {
    write: false,
    args: contactsFilter,
    reply: d.shape({ contacts: d.arrayOf(contact) }),
  },
  contact_get: {
    write: false,
    args: d.shape({
      contact: d.rowId,
    }),
    reply: d.shape({ contact }),
  },
  add_contact: {
    write: true,
    args: d.shape({
      contact: newContact,
    }),
    reply: d.refine(d.both(saved, d.shape({ contact: d.rowId })), (v) => v.id === v.contact),
  },
  change_contact: {
    write: true,
    args: d.shape({
      contact: d.rowId,
      change: contactChange,
    }),
    reply: saved,
  },
  remove_contact: {
    write: true,
    args: d.shape({
      contact: d.rowId,
    }),
    reply: saved,
  },
  set_contact_tags: {
    write: true,
    args: d.shape({
      contact: d.rowId,
      tags: d.arrayOf(d.text),
    }),
    reply: saved,
  },
  set_card_year: {
    write: true,
    args: d.both(cardYearChange, d.shape({ contact: d.rowId, year: d.nonempty })),
    reply: saved,
  },
  contacts_preview_csv: {
    write: false,
    args: csvImport,
    reply: d.shape({ preview: csvPreview }),
  },
  contacts_import_csv: {
    write: true,
    args: csvImport,
    reply: csvImported,
  },
  contacts_export_csv: {
    write: false,
    args: csvExport,
    reply: csvExported,
  },
  photo_collections: {
    write: false,
    args: photoCollectionsFilter,
    reply: d.shape({ collections: d.arrayOf(photoCollection) }),
  },
  photo_collection: {
    write: false,
    args: d.shape({
      collection: d.rowId,
    }),
    reply: photoCollectionPage,
  },
  add_photo_collection: {
    write: true,
    args: d.shape({
      collection: newPhotoCollection,
    }),
    reply: createdCollection,
  },
  change_photo_collection: {
    write: true,
    args: d.shape({
      collection: d.rowId,
      change: photoCollectionChange,
    }),
    reply: saved,
  },
  remove_photo_collection: {
    write: true,
    args: d.shape({
      collection: d.rowId,
      revision: d.revision,
    }),
    reply: saved,
  },
  add_photo_pick: {
    write: true,
    args: d.both(d.shape({ collection: d.rowId }), selection),
    reply: d.refine(d.both(saved, d.shape({ pick: d.rowId })), (v) => v.pick === v.id),
  },
  remove_photo_pick: {
    write: true,
    args: d.shape({
      pick: d.rowId,
    }),
    reply: saved,
  },
  toggle_photo_vote: {
    write: true,
    args: d.shape({
      pick: d.rowId,
      on: d.optional(d.flag),
    }),
    reply: d.both(saved, d.shape({ voted: d.flag })),
  },
} as const
