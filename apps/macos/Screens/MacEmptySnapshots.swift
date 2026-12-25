import SwiftUI

#if DEBUG
/// The places' empty states for the walk-through (`-HFMacSnapshotExtras 1`, names beginning `empty-`): the preview
/// home is a full one, so a place with nothing in it never shows in the places' own pictures. Each is drawn with the
/// view and the words its place uses, on the paper as the place stands it.
@MainActor
enum MacEmptySnapshots {
    static func capture(store: HomeStore, router: MacRouter, snapshot: (String, CGSize?, AnyView) async -> Void) async {
        func onPaper<V: View>(_ view: V) -> AnyView {
            AnyView(view.padding(MacPage.margin).frame(maxWidth: .infinity, maxHeight: .infinity).background(MacPalette.paper))
        }
        let place = CGSize(width: 900, height: 460)

        // A place with nothing in it yet: one card in its middle.
        await snapshot("empty-todos", place, onPaper(MacZeroCard {
            MacEmptyState(symbol: "checkmark", title: "All caught up", line: MacAllTodosView.caughtUpLine(canChange: true), centred: true, sunny: true) {
                Button {} label: { MacHeaderLabel("New to-do") }.buttonStyle(.macHeaderQuiet)
            }
        }))
        await snapshot("empty-contacts", place, onPaper(MacZeroCard {
            MacEmptyState(symbol: "envelope", title: ContactsWords.emptyList(anyAtAll: false), line: MacContactsPane.zeroLine(canChange: true), centred: true) {
                Button {} label: { MacHeaderLabel("Add household") }.buttonStyle(.macHeaderQuiet)
                Button {} label: { MacHeaderLabel("Import CSV…", symbol: "square.and.arrow.down") }.buttonStyle(.macHeaderQuiet)
            }
        }))
        await snapshot("empty-photos", place, onPaper(MacZeroCard {
            MacEmptyState(symbol: "photo.on.rectangle.angled", title: PhotosWords.noCollections,
                          line: MacPhotosZero.line(onlyFrames: false, canManage: true), centred: true) {
                Button {} label: { MacHeaderLabel("Holiday cards", symbol: "envelope") }.buttonStyle(.macHeaderQuiet)
                Button {} label: { MacHeaderLabel(PhotosWords.newCollection) }.buttonStyle(.macHeaderQuiet)
            }
        }))
        await snapshot("empty-today-hidden", place, onPaper(MacZeroCard {
            MacEmptyState(symbol: "square.grid.2x2", title: "All cards are hidden.",
                          line: "Today can show the day's schedule, to-dos, chores, groceries and a photo. Choose the ones you want.", centred: true) {
                Button {} label: { MacHeaderLabel("Customize Today", symbol: "slider.horizontal.3") }.buttonStyle(.macHeaderQuiet)
            }
        }))

        // A collection with no photos yet, in its card.
        await snapshot("empty-photo-drop", CGSize(width: 860, height: 340), onPaper(
            MacPhotoDropZone(targeted: false) {
                Button(PhotosWords.fromApplePhotos) {}
                Button(PhotosWords.fromFiles) {}
                Button(PhotosWords.curateFolder) {}
            }
            .padding(MacCard.roomy)
            .macCard()))

        // A list with nothing to get: cleared (with things to add again), and new.
        let cleared = FamilyList(id: "g", name: "Groceries", icon: "cart", groceries: true, made: false, toGet: [],
                                 ticked: [ListItem(id: "1", text: "Eggs", ticked: true, added: nil)], chips: ["Bread", "Apples"])
        let fresh = FamilyList(id: "c", name: "Camping", icon: "bag", groceries: false, made: true, toGet: [], ticked: [], chips: [])
        await snapshot("empty-list", CGSize(width: 760, height: 300), onPaper(VStack(spacing: MacPage.gutter) {
            ForEach([cleared, fresh]) { list in
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    MacCardHeading("To get")
                    MacListAllClear(icon: list.icon ?? "list", state: MacListPage.emptyState(list, canChange: true, offersAgain: !list.chips.isEmpty))
                }
                .padding(MacCard.roomy)
                .macCard()
            }
        }))

        // Chores: no children yet, and nothing to save for yet.
        await snapshot("empty-chores", CGSize(width: 900, height: 280), onPaper(VStack(spacing: MacPage.gutter) {
            MacEmptyState(symbol: "star", title: "Chores are for the children in your home.",
                          line: "Add children on Home first, then build their daily chart here.", sunny: true) {
                Button {} label: { MacHeaderLabel("Go to Home", symbol: "house") }.buttonStyle(.macHeaderQuiet)
            }
            .padding(MacCard.roomy)
            .macCard()
            VStack(alignment: .leading, spacing: MacSpace.s) {
                MacCardHeading("Saving for")
                MacEmptyState(symbol: "star.fill", title: "Nothing to save for yet", line: MacChoresRules.noRewardsLine(grownUp: true), sunny: true) {
                    Button {} label: { MacHeaderLabel("New reward") }.buttonStyle(.macHeaderQuiet)
                }
                .padding(.vertical, MacSpace.xxs)
            }
            .padding(.horizontal, MacCard.padding)
            .padding(.top, MacSpace.s)
            .padding(.bottom, MacCard.padding)
            .macCard()
        }))

        // Today's cards with nothing in them, each in a card the size the board gives it.
        func card<V: View>(_ title: String, @ViewBuilder _ content: () -> V) -> some View {
            VStack(alignment: .leading, spacing: 0) {
                MacCardHeading(title)
                content()
            }
            .padding(MacCard.padding)
            .frame(width: 296, height: 280, alignment: .topLeading)
            .macCard()
        }
        await snapshot("empty-today-cards", CGSize(width: 1296, height: 330), onPaper(HStack(spacing: MacPage.gutter) {
            card("Today's schedule") {
                MacEmptyState(symbol: "sun.max", title: "A clear day ahead.", line: "Nothing on the calendar for today.",
                              centred: true, sunny: true, compact: true) {
                    Button {} label: { MacHeaderLabel("New event") }.buttonStyle(.macCapsule)
                }
                .frame(maxHeight: .infinity)
            }
            card("Today's schedule") {
                MacEmptyState(symbol: "calendar", title: "Everyone's week, in one place.",
                              line: "Connect the calendars you already use so everyone sees what's ahead.", centred: true, sunny: true, compact: true) {
                    Button("Connect calendars") {}.buttonStyle(.macCapsule)
                }
                .frame(maxHeight: .infinity)
            }
            card("To-dos") {
                MacEmptyState(symbol: "checkmark", title: "Nothing needs you right now.", line: "To-dos land here as they come due.",
                              centred: true, sunny: true, compact: true) {
                    Button {} label: { MacHeaderLabel("New to-do") }.buttonStyle(.macCapsule)
                }
                .frame(maxHeight: .infinity)
            }
            card("Groceries") {
                MacEmptyState(symbol: "checkmark", title: "All clear", line: "Nothing to get. Add the next thing below.",
                              centred: true, sunny: true, compact: true)
                    .frame(maxHeight: .infinity)
            }
        }))

        // The Calendar's empty day: its card over the hours, with the way to the calendars while there are none.
        await snapshot("empty-calendar-day", CGSize(width: 520, height: 260), onPaper(
            MacEmptyState(symbol: "sun.max", title: "Nothing on \(TodayWords.weekday(store.today)).",
                          line: "Connect the calendars you already use and what's on them shows here.", centred: true, sunny: true, compact: true) {
                Button {} label: { MacHeaderLabel("Add to today") }.buttonStyle(.macCapsule)
                Button("Connect calendars") {}.buttonStyle(.macCapsule)
            }
            .padding(.vertical, MacSpace.xxs)
            .frame(maxWidth: 380)
            .macCard()))

        // Home's groups before anything is in them: what belongs there, by example, over the add row.
        func group(_ heading: String, _ hint: String, _ add: String) -> some View {
            MacPanel(heading) {
                Text(hint).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                    .padding(.bottom, MacSpace.xxs)
                MacAddRow(add) {}
            }
        }
        await snapshot("empty-home", CGSize(width: 1100, height: 190), onPaper(HStack(alignment: .top, spacing: MacPage.gutter) {
            group("Getting around", MacHomeHints.gettingAround, "Add a car or bike")
            group("Around the house", MacHomeHints.aroundTheHouse, "Add something at home")
            group("Who helps", MacHomeHints.whoHelps, "Add someone who helps")
        }))
    }
}
#endif
