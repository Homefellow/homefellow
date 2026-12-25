import Foundation

// Settings's preview fixtures and answers (Core/Preview/PreviewRunner.swift, `PreviewArea`). Add the data your
// screens need here: `add(to:)` changes the Riveras once; `answer` answers your own commands your own way.
enum SettingsPreview: PreviewArea {
    static func add(to riveras: PreviewRiveras) {}

    static func answer(_ command: String, _ fields: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? { nil }
}
