package org.homefellow.app.notify

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.withTimeoutOrNull
import org.homefellow.app.core.Core
import org.homefellow.app.core.Household

/**
 * A reminder catches up with the household just before it rings, so it doesn't ring for a to-do someone else has
 * already done or moved (docs/sync.md, "Waking the other devices"). The iPhone can't do this: iOS shows a planned
 * notification without asking the app first.
 *
 * The reminder waits at most [BUDGET_MS] for a round that started after this request. After
 * that, the reminder checks the to-do against whatever the phone holds, caught up or not. With no signal, it rings
 * from what the phone already had, as before.
 */
object RingCatchUp {
    /** Well inside the time Android gives a receiver. On a working connection a round takes well under a second. */
    const val BUDGET_MS = 4_000L

    /** Runs apart from the receiver, so a round still going when the budget runs out finishes in the background. */
    private val detached = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** Keeps in step and waits at most [BUDGET_MS]. Returns true when the round finished in time. */
    suspend fun run(core: Core): Boolean = waitAtMost(BUDGET_MS, detached) {
        Household.sync(core)
    }

    /**
     * Starts [work] in [scope] and waits for it at most [budgetMs]. Returns true when it finished (or failed) in
     * time. A blocking call into the core can't be cut short, so the work is never cancelled, only no longer
     * waited for.
     */
    suspend fun waitAtMost(budgetMs: Long, scope: CoroutineScope, work: suspend () -> Unit): Boolean {
        val running = scope.async { runCatching { work() } }
        return withTimeoutOrNull(budgetMs) { running.await(); true } ?: false
    }
}
