#if DEBUG
import SwiftUI

// Debug builds only: every colour, type style, surface and component of the design layer, in light and dark and at
// the largest text size, to check them against docs/app.md. Open with `-HFPlace gallery`.

struct Gallery: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.xl) {
                Text("Gallery").hfText(.display).foregroundStyle(Palette.ink)
                HStack(alignment: .top, spacing: 0) {
                    GallerySwatches().environment(\.colorScheme, .light)
                    GallerySwatches().environment(\.colorScheme, .dark)
                }
                HStack(alignment: .top, spacing: 0) {
                    GalleryType().environment(\.colorScheme, .light)
                    GalleryType().environment(\.colorScheme, .dark)
                }
                GalleryComponents().environment(\.colorScheme, .light)
                GalleryComponents().environment(\.colorScheme, .dark)
                Text("At the largest text size").hfText(.heading).foregroundStyle(Palette.ink).sideMargins()
                GalleryComponents().environment(\.colorScheme, .light).dynamicTypeSize(.accessibility5)
            }
            .padding(.vertical, Space.xl)
        }
        .background(Palette.paper.ignoresSafeArea())
    }
}

private struct GallerySwatches: View {
    private let swatches: [(String, Color)] = [
        ("Ink", Palette.ink), ("Ink 2", Palette.ink2), ("Ink 3", Palette.ink3), ("Hairline", Palette.hairline),
        ("Sheet", Palette.sheet), ("Paper", Palette.paper), ("Row", Palette.row), ("Sun", SunUse.mainButton.colour),
        ("Sun pale", Palette.sunPale), ("Gold", Palette.gold), ("Error", Palette.error), ("Night", Palette.night),
    ]
    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            ForEach(swatches, id: \.0) { name, colour in
                HStack(spacing: Space.xs) {
                    RoundedRectangle(cornerRadius: 6).fill(colour).frame(width: 36, height: 24)
                        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(Palette.hairline))
                    Text(name).hfText(.small).foregroundStyle(Palette.ink)
                }
            }
            HStack(spacing: Space.xxs) {
                ForEach(Palette.fills.indices, id: \.self) { i in Circle().fill(Palette.fills[i]).frame(width: 18, height: 18) }
            }
        }
        .padding(Space.m)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.sheet)
    }
}

private struct GalleryType: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text("Tuesday").hfText(.display)
            Text("Biscuit").hfText(.title)
            Text("Who's your vet?").hfText(.lead)
            Text("What needs you").hfText(.heading)
            Text("Book Biscuit's grooming").hfText(.item)
            Text("Every 8 weeks, next the week of November 23").hfText(.body).foregroundStyle(Palette.ink2)
            Text("9:00 · 11:00 · Nora").hfText(.small)
        }
        .foregroundStyle(Palette.ink)
        .padding(Space.m)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.sheet)
    }
}

private struct GalleryComponents: View {
    @State private var done = false
    @State private var flash = 0

    var body: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            // Pictures grow with the text: the row scrolls rather than widening the page.
            ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: Space.s) {
                PictureView(picture: "animal-01", name: "Biscuit", id: "b15c", size: .portrait)
                PictureView(picture: nil, name: "Nora", id: "5a1e04", size: .portrait).ringOfLight(trigger: flash)
                PictureView(picture: nil, name: "The Honda", id: "40da", size: .picker)
                PictureView(picture: "person-07", name: "Jo", id: "5a1e02", size: .row)
                PictureView(picture: nil, name: "Eli", id: "5a1e03", size: .event)
                HouseholdPicture(size: 32, ringed: true)
            } }
            SheetHeading(title: "Your recovery code", line: "If every phone is lost, these 24 words bring your home back.")
            HStack(alignment: .top) {
                Portrait(picture: "person-04", name: "Sam", id: "5a1e01")
                Portrait(picture: nil, name: "Nora", id: "5a1e04")
            }
            RowGroup(heading: "What needs you") {
                TodoRow(title: "Book Biscuit's grooming", line: "Due today", who: ("person-07", "Jo", "5a1e02"), done: done) { done.toggle() }
                Hairline()
                OfferRow(text: "Connect your calendars", button: "Connect") {}
            }
            RowGroup(heading: "Today") {
                EventRow(time: "9:00 am", title: "Dentist", forWhom: [(nil, "Eli", "5a1e03")], place: "Dr. Lee", calendarColour: Palette.calendar("#3F8A4E"))
                EventRow(time: "10 to 11 am", title: "Biscuit's grooming", forWhom: [("animal-01", "Biscuit", "b15c")], place: "Paws & Claws")
                EventRow(time: "1 to 2 pm", title: "Jo is busy", calendarColour: Palette.calendar("#7A4FB0"))
            }
            Text("Just added").hfText(.item).foregroundStyle(Palette.ink).addedFlash(trigger: flash)
            NotConnectedLine()
            EmptyLine(text: "Nothing on Thursday.")
            FailedLine(text: "These words don't open a household. If someone made a new code, ask them for an invite.")
            Button("Add to Thursday") { flash += 1; Haptics.success() }.buttonStyle(.main)
            HStack {
                Button("Not now") {}.borderedCapsule()
                Button("Skip") {}.plainWords()
                Button("Remove Jo", role: .destructive) {}.plainWords()
            }
            SheetOverPainting {
                Text("The sheet over a painting").hfText(.body).foregroundStyle(Palette.ink).padding(Space.l)
            }
            .background(PaintingView(painting: .evening))
        }
        .padding(Space.margin)
        .background(Palette.sheet)
    }
}

#Preview("Gallery") { Gallery() }
#endif
