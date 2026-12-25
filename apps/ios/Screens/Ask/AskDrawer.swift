import SwiftUI

// docs/app.md section 19, Chats: the app's one drawer. It slides in from the leading edge over the chat, never over
// the tab bar, so there's always a way out of Ask; opening it lowers the keyboard. New chat, a search of the chats'
// titles and questions, the chats grouped Today, Yesterday, Earlier this week and Earlier, each with the faces of
// who and what it was about (from its own chips) and when it was last asked; swipe or long-press to delete. The
// search is the iPhone's own field (clear button, Cancel), and closing the drawer clears it. At the
// foot, that chats stay on this iPhone, and where Ask runs, which opens Ask uses. With Reduce Motion it fades in.
// AskDrawerTests.swift checks the grouping and the search.

/// The drawer itself.
struct AskDrawer: View {
    let current: RowID?
    let placeName: String
    let newChat: () -> Void
    let choose: (RowID) -> Void
    let onDeleted: (RowID) -> Void
    let openAskUses: () -> Void
    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var chats: [ChatSummary]?
    @State private var search = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button(action: newChat) {
                HStack(spacing: Space.s) {
                    Image(systemName: "square.and.pencil")
                        .font(.system(size: 17, weight: .medium))
                        .frame(width: 32, height: 32)
                        .background(Palette.ink.opacity(0.07), in: Circle())
                    Text("New chat").hfText(.item)
                }
                .foregroundStyle(Palette.ink)
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            .accessibilityIdentifier("ask:drawer:new")
            .padding(.horizontal, Space.m)

            if let chats, chats.isEmpty {
                // Nothing to search or list yet: one quiet line in the middle of the column, not a grey line over a
                // rule and a search field for nothing.
                VStack(spacing: Space.s) {
                    Image(systemName: "text.bubble").font(.system(size: 28, weight: .regular)).foregroundStyle(Palette.ink3)
                        .accessibilityHidden(true)
                    Text(AskDrawerList.noChats).hfText(.body).foregroundStyle(Palette.ink2)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                // The iPhone's own search field: its clear button while there's text, Cancel while typing.
                AskDrawerSearch(text: $search)
                    .frame(minHeight: 44)
                    .padding(.horizontal, Space.xs)

                list
            }

            VStack(alignment: .leading, spacing: 2) {
                Hairline()
                Text("Chats stay on this \(UIDevice.current.model).").hfText(.small).foregroundStyle(Palette.ink2).padding(.top, Space.s)
                Button(action: openAskUses) {
                    HStack {
                        Text(typeSize.isAccessibilitySize ? "Ask uses" : "Ask runs \(placeName)").hfText(.body).foregroundStyle(Palette.ink)
                            .accessibilityLabel("Ask runs \(placeName)")
                        Spacer()
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                    }
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
            }
            .padding(.horizontal, Space.m)
            .padding(.bottom, Space.s)
        }
        .padding(.top, Space.s)
        .task {
            #if DEBUG
            // Screenshots only: `-HFAskDrawerSearch biscuit` types into the search.
            if let words = UserDefaults.standard.string(forKey: "HFAskDrawerSearch") { search = words }
            #endif
            chats = (try? await store.read { try await $0.askChats() }) ?? []
        }
    }

    @ViewBuilder private var list: some View {
        let shown = AskDrawerList.matching(chats ?? [], search)
        let groups = AskDrawerList.groups(shown, today: store.today, zone: store.zone)
        List {
            if let message = AskDrawerList.emptyLine(all: chats, shown: shown.count, search: search) {
                Text(message).hfText(.body).foregroundStyle(Palette.ink2).listRowBackground(Color.clear)
            }
            ForEach(groups, id: \.name) { group in
                Section {
                    ForEach(group.chats) { chat in
                        row(chat)
                            .listRowBackground(chat.id == current ? Palette.ink.opacity(0.07) : Color.clear)
                            .listRowSeparator(.hidden)
                            .swipeActions { Button("Delete", role: .destructive) { delete(chat.id) } }
                            .contextMenu { Button("Delete", systemImage: "trash", role: .destructive) { delete(chat.id) } }
                    }
                } header: {
                    Text(group.name).hfText(.item).foregroundStyle(Palette.ink).textCase(nil)
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .contentMargins(.horizontal, 0, for: .scrollContent)
        .environment(\.defaultMinListRowHeight, Space.tapTarget)
    }

    private func row(_ chat: ChatSummary) -> some View {
        Button { choose(chat.id) } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text(chat.title).hfText(.item).foregroundStyle(Palette.ink).lineLimit(2)
                // At the largest sizes the faces go under the title's line, not beside it.
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: Space.xs) { faces(chat); when(chat) }
                    VStack(alignment: .leading, spacing: 2) { faces(chat); when(chat) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, Space.xxs)
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(chat.id == current ? .isSelected : [])
    }

    @ViewBuilder private func faces(_ chat: ChatSummary) -> some View {
        let about = chat.about ?? []
        if !about.isEmpty || chat.days == true {
            HStack(spacing: -4) {
                ForEach(about, id: \.entity) { a in
                    let f = store.face(a.entity)
                    PictureView(picture: f?.picture, name: f?.name ?? a.name, id: a.entity, size: .event)
                        .overlay(Circle().stroke(Palette.sheet, lineWidth: 1.5))
                }
                if chat.days == true {
                    Image(systemName: "calendar").font(.system(size: 10, weight: .medium)).foregroundStyle(Palette.ink2)
                        .frame(width: 20, height: 20)
                        .background(Palette.ink.opacity(0.07), in: Circle())
                        .overlay(Circle().stroke(Palette.sheet, lineWidth: 1.5))
                }
            }
            .accessibilityHidden(true)
        }
    }

    private func when(_ chat: ChatSummary) -> some View {
        Text(AskDrawerList.when(chat.lastAt, today: store.today, zone: store.zone)).hfText(.small).foregroundStyle(Palette.ink2)
    }

    private func delete(_ id: RowID) {
        withAnimation(Motion.or(Motion.rowRoom, reduce: Motion.reduce)) { chats?.removeAll { $0.id == id } }
        Task {
            try? await store.read { try await $0.askDeleteChat(id) }
            onDeleted(id)
        }
    }
}

/// The drawer's search: a UISearchBar, so it clears and cancels exactly as other iPhone apps' search fields do. The
/// clear button shows while there's text; Cancel shows while typing, clears the field and lowers the keyboard.
struct AskDrawerSearch: UIViewRepresentable {
    @Binding var text: String

    func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

    func makeUIView(context: Context) -> UISearchBar {
        let bar = UISearchBar()
        bar.searchBarStyle = .minimal
        bar.placeholder = "Search chats"
        bar.autocapitalizationType = .none
        bar.autocorrectionType = .no
        bar.returnKeyType = .search
        bar.searchTextField.font = UIFont(name: OnestWeight.regular.face, size: UIFontMetrics(forTextStyle: .body).scaledValue(for: 17))
        bar.searchTextField.adjustsFontForContentSizeCategory = true
        bar.delegate = context.coordinator
        bar.setContentHuggingPriority(.required, for: .vertical)
        #if DEBUG
        // Screenshots only: `-HFAskDrawerSearch …` also puts the field in use, so its Cancel shows.
        if UserDefaults.standard.string(forKey: "HFAskDrawerSearch") != nil {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { bar.becomeFirstResponder() }
        }
        #endif
        return bar
    }

    func updateUIView(_ bar: UISearchBar, context: Context) {
        if bar.text != text { bar.text = text }
    }

    final class Coordinator: NSObject, UISearchBarDelegate {
        var text: Binding<String>
        init(text: Binding<String>) { self.text = text }

        func searchBar(_ bar: UISearchBar, textDidChange searchText: String) { text.wrappedValue = searchText }
        func searchBarTextDidBeginEditing(_ bar: UISearchBar) { bar.setShowsCancelButton(true, animated: true) }
        func searchBarTextDidEndEditing(_ bar: UISearchBar) { bar.setShowsCancelButton(false, animated: true) }
        func searchBarSearchButtonClicked(_ bar: UISearchBar) { bar.resignFirstResponder() }

        /// Cancel: the field cleared and the keyboard lowered.
        func searchBarCancelButtonClicked(_ bar: UISearchBar) {
            bar.text = ""
            text.wrappedValue = ""
            bar.resignFirstResponder()
            bar.setShowsCancelButton(false, animated: true)
        }
    }
}
