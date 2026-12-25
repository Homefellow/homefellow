import Foundation

// The unified composable Today Bento board (ADR 006), mirroring crates/core/src/today_board.rs.
// Shared across macOS, iOS/iPadOS, and Family Screen so every platform speaks the exact same layout contract.

/// Grid footprint of one card in the landscape 12×2 Bento grid.
/// Portrait tablets/frames map these onto a 6×3 grid; phones stack cards vertically in order.
enum WidgetSize: String, Codable, Hashable, CaseIterable, Sendable {
    case leftHalf = "6x2"
    case topWide = "12x1"
    case wide = "8x1"
    case medium = "6x1"
    case compact = "4x1"
    case quarter = "3x1"

    /// Columns spanned in the landscape 12-column grid.
    var columns: Int {
        switch self {
        case .leftHalf: 6
        case .topWide: 12
        case .wide: 8
        case .medium: 6
        case .compact: 4
        case .quarter: 3
        }
    }

    /// Rows spanned in the landscape 2-row grid.
    var rows: Int {
        switch self {
        case .leftHalf: 2
        case .topWide, .wide, .medium, .compact, .quarter: 1
        }
    }

    /// Columns spanned in the portrait 6-column grid.
    var portraitColumns: Int {
        switch self {
        case .leftHalf, .topWide, .wide: 6
        case .medium, .compact, .quarter: 3
        }
    }
}

/// One card placement on a Today Bento board.
struct WidgetPlacement: Codable, Hashable, Identifiable, Sendable {
    var id: String
    var on: Bool
    var variant: String
    var size: WidgetSize
}

/// A saved Today Bento configuration stored in device_settings.today_board.
struct TodayBoard: Codable, Hashable, Sendable {
    var preset: String?
    var widgets: [WidgetPlacement]
}

/// One selectable style variant for a card.
struct VariantOption: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let label: String
}

/// One selectable grid size for a card.
struct SizeOption: Codable, Hashable, Identifiable, Sendable {
    let size: WidgetSize
    let label: String
    var id: String { size.rawValue }
}

/// Metadata describing one built-in Today card and its supported variants and sizes.
struct WidgetSpec: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let name: String
    let app: String?
    let variants: [VariantOption]
    let sizes: [SizeOption]
}

/// Metadata for a starter Bento preset offered in Customize.
struct PresetSpec: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let label: String
    let description: String
}

/// The resolved Today Bento board for one device, ready for any app to render.
struct ResolvedTodayBoard: Codable, Hashable, Sendable {
    let device: RowID
    let customized: Bool
    var preset: String?
    var widgets: [WidgetPlacement]
    let presets: [PresetSpec]
    let catalog: [WidgetSpec]

    /// Visible cards, in order.
    var activeWidgets: [WidgetPlacement] {
        widgets.filter(\.on)
    }

    /// Looks up the catalog specification for a card id.
    func spec(for id: String) -> WidgetSpec? {
        catalog.first { $0.id == id }
    }

    /// Returns a `TodayBoard` payload suitable for `set_today_board`.
    func asBoard(preset: String? = nil) -> TodayBoard {
        TodayBoard(preset: preset, widgets: widgets)
    }

    /// Fallback default board used only before the first FFI read completes.
    static func fallback(device: RowID = "") -> ResolvedTodayBoard {
        ResolvedTodayBoard(
            device: device,
            customized: false,
            preset: "family",
            widgets: [
                WidgetPlacement(id: "schedule", on: true, variant: "timeline", size: .leftHalf),
                WidgetPlacement(id: "todos", on: true, variant: "list", size: .medium),
                WidgetPlacement(id: "groceries", on: true, variant: "list", size: .medium),
            ],
            presets: [
                PresetSpec(id: "family", label: "Young family", description: "Timeline beside to-dos, chores, and groceries"),
                PresetSpec(id: "nori", label: "By person", description: "One calendar column per family member across the top"),
                PresetSpec(id: "skylight", label: "3-day glance", description: "Three days with weather across the top, lists below"),
                PresetSpec(id: "minimal", label: "Calm & minimal", description: "Today's timeline beside to-dos and a quiet note"),
            ],
            catalog: [
                WidgetSpec(
                    id: "schedule",
                    name: "Calendar",
                    app: nil,
                    variants: [
                        VariantOption(id: "timeline", label: "Timeline"),
                        VariantOption(id: "person", label: "By person"),
                        VariantOption(id: "threeday", label: "3-day"),
                    ],
                    sizes: [
                        SizeOption(size: .leftHalf, label: "Left half"),
                        SizeOption(size: .topWide, label: "Top wide"),
                        SizeOption(size: .wide, label: "Wide"),
                    ]
                ),
                WidgetSpec(
                    id: "todos",
                    name: "To-dos",
                    app: nil,
                    variants: [
                        VariantOption(id: "list", label: "Checklist"),
                        VariantOption(id: "compact", label: "Compact"),
                    ],
                    sizes: [
                        SizeOption(size: .medium, label: "Half"),
                        SizeOption(size: .compact, label: "Third"),
                        SizeOption(size: .quarter, label: "Quarter"),
                    ]
                ),
                WidgetSpec(
                    id: "chores",
                    name: "Chores & stars",
                    app: "chores",
                    variants: [
                        VariantOption(id: "dots", label: "Stars & dots"),
                        VariantOption(id: "list", label: "Checklist"),
                    ],
                    sizes: [
                        SizeOption(size: .medium, label: "Half"),
                        SizeOption(size: .compact, label: "Third"),
                        SizeOption(size: .quarter, label: "Quarter"),
                    ]
                ),
                WidgetSpec(
                    id: "groceries",
                    name: "Groceries",
                    app: "lists",
                    variants: [
                        VariantOption(id: "list", label: "Checklist"),
                        VariantOption(id: "twocol", label: "2-column"),
                    ],
                    sizes: [
                        SizeOption(size: .quarter, label: "Quarter"),
                        SizeOption(size: .compact, label: "Third"),
                        SizeOption(size: .medium, label: "Half"),
                    ]
                ),
                WidgetSpec(
                    id: "photo",
                    name: "Family photo",
                    app: "photos",
                    variants: [
                        VariantOption(id: "frame", label: "Frame"),
                    ],
                    sizes: [
                        SizeOption(size: .quarter, label: "Quarter"),
                        SizeOption(size: .compact, label: "Third"),
                    ]
                ),
                WidgetSpec(
                    id: "note",
                    name: "Family note",
                    app: nil,
                    variants: [
                        VariantOption(id: "sticky", label: "Note"),
                    ],
                    sizes: [
                        SizeOption(size: .quarter, label: "Quarter"),
                        SizeOption(size: .compact, label: "Third"),
                    ]
                ),
            ]
        )
    }
}
