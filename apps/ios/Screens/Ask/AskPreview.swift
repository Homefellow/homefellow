import Foundation

// Ask's preview fixtures and answers (Core/Preview/PreviewRunner.swift, `PreviewArea`): a model at an address is
// chosen, and any question is answered as the Riveras' grooming question is, in three steps (looking at
// Biscuit's page, the words forming, the answer), so the chat can be looked at with no model and no core.
enum AskPreview: PreviewArea {
    private static let biscuit = "b15c0000000000000000000000000001"

    static func add(to riveras: PreviewRiveras) {
        riveras.extra["ask.lines"] = [[String: Any]]()
        riveras.extra["ask.steps"] = 0
    }

    static func answer(_ command: String, _ fields: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? {
        let chat = "c4a70000000000000000000000000001"
        var lines = riveras.extra["ask.lines"] as? [[String: Any]] ?? []
        func line(_ speaker: String, _ text: String, looked: [[String: Any]] = [], ending: String? = nil) -> [String: Any] {
            var l: [String: Any] = ["id": UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased(), "speaker": speaker, "text": text, "at": "2026-11-24T18:02:07.120Z", "looked_up": looked]
            if let ending { l["ending"] = ending }
            return l
        }
        let page: [String: Any] = ["lookup": "entity_page", "asked": "Biscuit", "entity": biscuit, "name": "Biscuit", "found": true]
        let todos: [String: Any] = ["lookup": "todos", "asked": "Biscuit", "entity": biscuit, "name": "Biscuit", "found": true]
        switch command {
        case "ask_model":
            return ["model": ["kind": "address", "url": "http://192.168.1.20:8080/v1", "model": "qwen3.5:2b"]]
        case "set_ask_model":
            return ["model": fields["model"] ?? NSNull()]
        case "ask_changes_policy":
            let mode = riveras.extra["ask.changes_mode"] as? String ?? "confirm_all"
            return ["policy": ["mode": mode]]
        case "set_ask_changes_policy":
            let mode = fields["mode"] as? String ?? "confirm_all"
            riveras.extra["ask.changes_mode"] = mode
            return ["policy": ["mode": mode]]
        case "ask_confirm_proposal", "ask_dismiss_proposal", "ask_undo_proposal":
            let pid = fields["proposal"] as? String ?? "prop_1"
            let st: [String: Any] = command == "ask_confirm_proposal"
                ? ["state": "applied", "entry_id": "preview", "auto": false]
                : (command == "ask_undo_proposal" ? ["state": "undone"] : ["state": "dismissed"])
            return ["done": ["id": "preview-item", "entry": "preview", "repeated": false],
                    "undoes": "preview-undo", "proposal": ["id": pid, "domain": "list", "op": "add_items", "is_additive": true, "confirm_label": "Add item", "title": "Groceries", "details": [], "payload": [:], "status": st]]
        case "test_ask_model":
            return ["test": "preview"]
        case "test_ask_model_result":
            return ["state": "done", "seconds": 1.2]
        case "ask_chats":
            return ["chats": lines.isEmpty ? [] : [["id": chat, "title": lines.first?["text"] ?? "", "started_at": "2026-11-24T18:02:07.120Z", "last_at": "2026-11-24T18:02:07.120Z"]]]
        case "ask_chat":
            return ["lines": lines, "waiting": lines.last?["speaker"] as? String == "person", "working": false]
        case "ask_delete_chat":
            riveras.extra["ask.lines"] = [[String: Any]]()
            return ["deleted": chat]
        case "ask":
            let question = line("person", fields["question"] as? String ?? "")
            lines.append(question)
            riveras.extra["ask.lines"] = lines
            riveras.extra["ask.steps"] = 0
            return ["chat": chat, "turn": question["id"] ?? ""]
        case "ask_step", "ask_stop":
            guard fields["turn"] as? String == lines.last?["id"] as? String else {
                throw PreviewRefusal(code: "record_changed")
            }
            if command == "ask_stop" {
                let stopped = line("homefellow", "", ending: "stopped")
                lines.append(stopped)
                riveras.extra["ask.lines"] = lines
                return ["line": stopped]
            }
            let n = (riveras.extra["ask.steps"] as? Int ?? 0) + 1
            riveras.extra["ask.steps"] = n
            switch n {
            case 1...4: return ["state": "working", "looked_up": [page], "partial": ""]
            case 5...8: return ["state": "working", "looked_up": [page, todos], "partial": "October 3. The next grooming"]
            default:
                let done = line("homefellow", "October 3. The next grooming is the week of November 23, and booking it is due November 14.", looked: [page, todos], ending: "answered")
                lines.append(done)
                riveras.extra["ask.lines"] = lines
                return ["state": "done", "line": done]
            }
        default:
            return nil
        }
    }
}
