import SwiftUI

#if os(macOS)
private typealias PickerPalette = MacPalette
#else
private typealias PickerPalette = Palette
#endif

/// Only already-authorized destinations enter the shell. A stable app key marks an optional
/// destination. The wall and personal shells use different ID types, even on the same tablet.
struct ShellItem<ID: Hashable>: Identifiable {
    let id: ID
    let name: String
    let symbol: String
    var count = 0
    var app: BuiltInApp?
    var appKey: String? { app?.rawValue }
    var libraryDetail: String { app?.detail ?? "" }

    func matches(_ query: String) -> Bool {
        query.isEmpty || name.localizedCaseInsensitiveContains(query) || libraryDetail.localizedCaseInsensitiveContains(query)
    }

    var setupMessage: String {
        app == .contacts
            ? "Everyone in your household can use the address book on personal devices. Contacts stay off shared devices and Family Screens."
            : "This turns on \(name) for your household. You can turn it off again in household settings."
    }

    /// An app keeps its color as the household changes which apps appear.
    var pickerColor: Color {
        switch app {
        case .lists: PickerPalette.fills[1]
        case .chores: PickerPalette.fills[2]
        case .contacts: PickerPalette.fills[3]
        case .photos: PickerPalette.fills[4]
        default: PickerPalette.fill(for: appKey ?? name)
        }
    }
}

extension HomeStore {
    var canManageHouseholdApps: Bool {
        deviceApps.canManage
    }
}

enum AppShortcuts {
    static func listLinks(_ lists: [ListSummary], search: String) -> [ListSummary] {
        if !search.isEmpty { return lists.filter { $0.name.localizedCaseInsensitiveContains(search) } }
        return Array(lists.lazy.filter { $0.toGet > 0 }.prefix(3))
    }

    static let preference = "navigation.favoriteApps"
    static let limit = 2
    static let symbol = "square.grid.2x2"
}

/// Capacity excludes the profile, Settings, and any other platform controls. The picker
/// stays available even when every app fits, including on a Family Screen with two apps.
struct AppLayout<ID: Hashable> {
    let primary: [ShellItem<ID>]
    let shortcuts: [ShellItem<ID>]
    let picker: [ShellItem<ID>]

    init(_ items: [ShellItem<ID>], favorites: String, capacity: Int, expanded: Bool = false) {
        let core = items.filter { $0.appKey == nil }
        let apps = items.filter { $0.appKey != nil }
        var ordered: [ShellItem<ID>] = []
        for key in favorites.split(separator: ",") {
            if let item = apps.first(where: { $0.appKey == String(key) }), !ordered.contains(where: { $0.id == item.id }) {
                ordered.append(item)
            }
        }
        ordered += apps.filter { item in !ordered.contains { $0.id == item.id } }
        let slots = max(0, capacity - (apps.isEmpty && core.count <= capacity ? 0 : 1))
        primary = expanded ? core : Array(core.prefix(slots))
        shortcuts = expanded ? ordered : Array(ordered.prefix(min(AppShortcuts.limit, max(0, slots - core.count))))
        picker = Array(core.dropFirst(primary.count)) + apps
    }

    func inPicker(_ id: ID) -> Bool {
        picker.contains { $0.id == id } && !shortcuts.contains { $0.id == id }
    }
}

/// The app grid for iPad and Mac popovers. Editing is local to a
/// personal tablet or Mac. Choosing an app goes through the same route as its shortcut.
struct AppPicker<ID: Hashable>: View {
    let items: [ShellItem<ID>]
    let selection: ID?
    var editable = false
    var wall = false
    let choose: (ID) -> Void
    let close: () -> Void

    @SwiftUI.AppStorage(AppShortcuts.preference) private var favorites = ""
    @State private var editing = false
    @State private var replacement: ID?
    @State private var query = ""
    @Environment(\.dynamicTypeSize) private var typeSize

    private var apps: [ShellItem<ID>] { items.filter { $0.appKey != nil } }
    private var pins: [ShellItem<ID>] {
        AppLayout(apps, favorites: favorites, capacity: AppShortcuts.limit + 1).shortcuts
    }
    private var pending: ShellItem<ID>? { apps.first { $0.id == replacement } }
    private var visible: [ShellItem<ID>] {
        let pool = editing ? apps : items
        return pool.filter { item in
            query.isEmpty || item.name.localizedCaseInsensitiveContains(query) ||
                item.appKey?.localizedCaseInsensitiveContains(query) == true
        }
    }

    // Keep the button and popover anchor still through editing and replacement.
    private var panelHeight: CGFloat {
        if items.count > 4 || typeSize.isAccessibilitySize { return 494 }
        if items.count <= 2 { return wall ? 232 : editable ? 286 : 215 }
        return wall ? 362 : 394
    }

    var body: some View {
        VStack(spacing: 14) {
            HStack {
                Text(editing ? "Edit shortcuts" : "Apps")
                    .font(.custom("Gloock-Regular", size: wall ? 32 : 26, relativeTo: .title))
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Button {
                    if replacement != nil { replacement = nil }
                    else if editing { finishEditing() }
                    else { close() }
                } label: {
                    Image(systemName: replacement != nil ? "chevron.backward" : "xmark")
                        .frame(width: 44, height: 44)
                        .background(PickerPalette.paper, in: Circle())
                }
                .accessibilityLabel(replacement != nil ? "Back" : editing ? "Cancel" : "Close")
                .keyboardShortcut(.cancelAction)
            }
            ScrollView {
                VStack(spacing: 14) {
                    if let pending {
                        Text("Which shortcut should \(pending.name) replace?")
                        ForEach(pins) { pin in
                            Button {
                                save(pins.map { $0.id == pin.id ? pending : $0 })
                            } label: {
                                Label(pin.name, systemImage: pin.symbol)
                                    .frame(maxWidth: .infinity, minHeight: 48)
                                    .background(PickerPalette.paper, in: RoundedRectangle(cornerRadius: 14))
                            }
                            .accessibilityIdentifier("replaceShortcut.\(pin.appKey ?? pin.name)")
                        }
                    } else {
                        if editing {
                            Text("Pick an app to pin, or choose a numbered app to swap the two shortcuts.")
                                .font(.callout).foregroundStyle(PickerPalette.ink2)
                        } else if items.count >= 7 {
                            TextField("Find an app", text: $query)
                                .textFieldStyle(.plain).padding(12)
                                .background(PickerPalette.paper, in: RoundedRectangle(cornerRadius: 14))
                        }
                        let columns = items.count <= 4 || wall ? 2 : 3
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: typeSize.isAccessibilitySize ? 1 : columns), spacing: 8) {
                            ForEach(visible) { item in pickerTile(item) }
                        }
                        if visible.isEmpty { Text("No matching apps").padding() }
                        if editable && apps.count >= 2 && !editing {
                            Button {
                                query = ""
                                editing = true
                            } label: {
                                Label("Edit shortcuts", systemImage: "arrow.left.arrow.right")
                                    .frame(maxWidth: .infinity, minHeight: 46)
                                    .background(PickerPalette.paper, in: RoundedRectangle(cornerRadius: 14))
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .buttonStyle(.plain)
        .font(.custom("Onest-SemiBold", size: wall ? 19 : 15, relativeTo: .body))
        .foregroundStyle(PickerPalette.ink)
        .padding(18)
        .frame(idealWidth: wall ? 424 : 380, idealHeight: panelHeight, alignment: .top)
        .background(PickerPalette.sheet.ignoresSafeArea())
        .onChange(of: items.map(\.id)) { _, ids in
            finishEditing()
            if ids.isEmpty { close() }
        }
    }

    private func pickerTile(_ item: ShellItem<ID>) -> some View {
        let rank = editing ? pins.firstIndex { $0.id == item.id } : nil
        let active = !editing && item.id == selection
        return Button {
            if !editing {
                close()
                if !active { choose(item.id) }
            } else if rank != nil {
                save(Array(pins.reversed()))
            } else {
                replacement = item.id
            }
        } label: {
            VStack(spacing: 8) {
                Image(systemName: item.symbol)
                    .font(.system(size: wall ? 28 : 23, weight: .medium))
                    .foregroundStyle(PickerPalette.fixedInk)
                    .frame(width: wall ? 60 : 50, height: wall ? 60 : 50)
                    .background(item.pickerColor, in: RoundedRectangle(cornerRadius: 16))
                    .overlay(alignment: .topTrailing) {
                        if let rank {
                            Text("\(rank + 1)").font(.caption.bold())
                                .frame(width: 21, height: 21).foregroundStyle(PickerPalette.sheet)
                                .background(PickerPalette.ink, in: Circle()).offset(x: 7, y: -5)
                        }
                    }
                Text(item.name).multilineTextAlignment(.center)
            }
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity)
            .background(rank != nil ? PickerPalette.sunPale : active ? PickerPalette.paper : Color.clear, in: RoundedRectangle(cornerRadius: 16))
            .overlay { if active { RoundedRectangle(cornerRadius: 16).strokeBorder(PickerPalette.ink, lineWidth: 1.5) } }
            .contentShape(Rectangle())
        }
        .accessibilityLabel(item.name)
        .accessibilityIdentifier("appPicker.\(item.appKey ?? item.name)")
        .accessibilityValue(rank.map { "Shortcut \($0 + 1)" } ?? "")
        .accessibilityAddTraits(active ? .isSelected : [])
    }

    private func save(_ shortcuts: [ShellItem<ID>]) {
        favorites = shortcuts.compactMap(\.appKey).joined(separator: ",")
        finishEditing()
    }

    private func finishEditing() {
        editing = false
        replacement = nil
        query = ""
    }
}
