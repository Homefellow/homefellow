// Generated from Rust sync replies by scripts/contracts/clients.py --write.
package org.homefellow.app.core

internal object SyncSignals {
    val membership = setOf("joined", "removed", "this_device_removed", "recovery_changed")
    val unanswered = setOf("no_answer", "offline", "wait_until")
    val mayTransferFiles = setOf("gap", "more_to_do", "stale_requests", "waiting_for_copy")
}
