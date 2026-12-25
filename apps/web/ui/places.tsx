import { appInfo } from './builtInApps'
import {
  Sun,
  House,
  MessageSquareText,
  LayoutGrid,
  CalendarDays,
  CalendarRange,
  PanelsTopLeft,
  Star,
  Book,
  Image as Picture,
  Settings,
  PanelTop,
  ListChecks,
  Columns3,
  ShoppingCart,
  BedDouble,
  PawPrint,
  Utensils,
  Music,
  Sprout,
  BookOpen,
  Trash2,
  Box,
  Gift,
  Clapperboard,
  CakeSlice,
  Trees,
  Gamepad2,
  ShoppingBag,
  ShoppingBasket,
  Footprints,
  Blocks,
  Bath,
  Clock3,
  type LucideIcon,
} from 'lucide-react'

export const places: Record<string, [string, LucideIcon]> = {
  today: ['Today', Sun],
  calendar: ['Planner', CalendarDays],
  home: ['Household', House],
  ask: ['Ask', MessageSquareText],
  apps: ['Apps', LayoutGrid],
  lists: [appInfo.lists.title, PanelTop],
  chores: [appInfo.chores.title, Star],
  contacts: [appInfo.contacts.title, Book],
  photos: [appInfo.photos.title, Picture],
  settings: ['Settings', Settings],
  week: ['Week', Columns3],
  month: ['Month', CalendarDays],
  todos: ['To-dos', ListChecks],
  rest: ['Rest', Clock3],
  night: ['Night', Clock3],
}
export function frameIcon(place: string) {
  if (place === 'today') return PanelsTopLeft
  if (place === 'week') return CalendarRange
  if (place === 'lists') return ListChecks
  return places[place][1]
}
export const symbols: Record<string, LucideIcon> = {
  cart: ShoppingCart,
  basket: ShoppingBasket,
  box: Box,
  bag: ShoppingBag,
  gift: Gift,
  film: Clapperboard,
  treat: CakeSlice,
  park: Trees,
  game: Gamepad2,
  home: House,
  list: ListChecks,
  bed: BedDouble,
  bowl: PawPrint,
  dish: Utensils,
  music: Music,
  table: Utensils,
  shoe: Footprints,
  plant: Sprout,
  blocks: Blocks,
  tooth: Bath,
  bin: Trash2,
  book: BookOpen,
  star: Star,
}
export function SymbolIcon({ name }: { name: string }) {
  const Icon = symbols[name] ?? Star
  return <Icon />
}
