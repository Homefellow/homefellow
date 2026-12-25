import SwiftUI

// The calendar sheet from Today's offer and the agenda's invitation (docs/app.md section 4, the
// iPhone's CalendarsSheet): the same first page as setup's, the household's hour painted beside it (only the
// painting: each page says its own name), an example week in the family's own faces and where the calendars are
// (or "Homefellow can't see your calendars." with Open System Settings, or "This Mac has no calendars yet."); then
// "Which calendars, and whose are they?": each calendar with the family's faces beside it, a click on a face switching
// it on as that person's, the week above filling in their colour; and, only while the household hasn't said, where
// new events go, in one line with Change. Setup's own pieces, so the words are one.

struct MacCalendarsSheet: View {
    let store: HomeStore
    let router: MacRouter

    @Environment(\.dismiss) private var dismiss
    @State private var listing = false

    private var hourPainting: String { MacAssets.bannerPainting(hour: WallTime(.now, in: store.zone).hour) }
    /// Past the connect page: the calendars and whose each is.
    private var choosing: Bool { listing || (store.calendars.access == .full && store.calendars.nothingToConnect) }

    /// The sheet fits the window it comes from (never wider than it): the painting narrows first.
    private var width: CGFloat { min(900, max(680, router.windowWidth - 60)) }
    private var paintingWidth: CGFloat { width >= 840 ? 300 : 240 }

    var body: some View {
        // The household's hour painted beside the page, as setup's own calendars step stands its
        // painting.
        HStack(spacing: 0) {
            // Only the painting: each page beside it says its own name.
            MacSetupPainting(hour: hourPainting, hourShown: true, width: paintingWidth)
                .frame(width: paintingWidth)
                .clipped()
            Group {
                if choosing {
                    MacCalendarsChooser(store: store, router: router, asksWhereNewEventsGo: store.household?.newEventsCalendar == nil,
                                        doneTitle: "Done", done: { dismiss() }, notNow: { dismiss() })
                } else {
                    MacConnectCalendarsPage(store: store, connected: { listing = true }, notNow: { dismiss() })
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .environment(\.macSetupGround, MacPalette.paper)
        }
        // Every modal's close, at its top trailing corner (Escape too).
        .overlay(alignment: .topTrailing) {
            MacModalClose(escapes: true) { dismiss() }
                .padding(.top, MacModal.closeInset)
                .padding(.trailing, MacModal.closeInset)
        }
        .macModal(width: width, height: 620)
    }
}
