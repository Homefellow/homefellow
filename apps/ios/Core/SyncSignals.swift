// Generated from Rust sync replies by scripts/contracts/clients.py --write.

enum SyncSignals {
    static let membership: Set<String> = ["joined", "removed", "this_device_removed", "recovery_changed"]
    static let unanswered: Set<String> = ["no_answer", "offline", "wait_until"]
    static let mayTransferFiles: Set<String> = ["gap", "more_to_do", "stale_requests", "waiting_for_copy"]
}
