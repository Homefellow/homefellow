import SwiftUI

// Today's first-day card (ADR 006 section 5, "Lights on"; docs/app.md section 8): where Today's one quiet offer
// sits, for the first week on the Mac that set up or joined. Start an empty day or bring people and devices in:
// everyone's faces, the household's greeting, and at most two things to do, each one click: invite a grown-up who
// has no device yet, add this Mac's own person's phone while the Mac is the household's only device, connect the
// calendars if setup didn't. Drawn by the app from what the household already holds and kept nowhere in it
// (`FirstDay`): nothing of it reaches anyone else's phone. Not now puts it away for good; it goes by itself after a
// week.

struct MacFirstDayCard: View {
    let store: HomeStore
    let actions: [FirstDay.Action]
    let act: (FirstDay.Action) -> Void
    let putAway: () -> Void

    /// Everyone who lives here, then the animals: the faces the family just made, once more at size.
    private var faces: [EntitySummary] {
        store.lists.people.filter { $0.livesHere != false } + store.lists.animals
    }

    var body: some View {
        HStack(alignment: .center, spacing: MacSpace.m) {
            HStack(spacing: -6) {
                ForEach(faces.prefix(8)) { p in
                    MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, ring: MacPalette.person(p.colour), size: 34)
                        // Each face stands clear of the one behind it.
                        .background(Circle().fill(MacPalette.row).padding(-1.5))
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(ListFormatter.localizedString(byJoining: faces.map(\.name)))
            Text(actions.first == .event ? "What’s coming up first?" : FirstDay.greeting(store.household?.name))
                .macText(.lead)
                .foregroundStyle(MacPalette.ink)
                .lineLimit(1)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: MacSpace.xs)
            ForEach(Array(actions.enumerated()), id: \.offset) { _, action in
                if action == .event {
                    Button(action.words) { act(action) }.buttonStyle(.macHeaderSun)
                } else {
                    Button(action.words) { act(action) }.buttonStyle(.macCapsule)
                }
            }
            Button("Not now", action: putAway)
                .buttonStyle(.macPanelLink)
                .macText(.small)
                .fixedSize()
                .padding(.leading, MacSpace.xxs)
                .help("Puts this card away. It goes by itself after a week.")
        }
        .padding(.horizontal, MacSpace.m)
        .padding(.vertical, MacSpace.s)
        .macCard(radius: MacTodayBoard.radius + 2, tint: MacPalette.sunPale.opacity(0.5))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Your first day")
    }
}
