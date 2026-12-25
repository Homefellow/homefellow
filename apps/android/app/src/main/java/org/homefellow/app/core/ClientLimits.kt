// Generated from crates/core and crates/protocol by scripts/contracts/limits.py --write.
package org.homefellow.app.core

internal object ClientLimits {
    const val MAX_SAFE_INTEGER = 9_007_199_254_740_991L
    const val AUTOMATIC_BACKUP_HOURS = 20
    const val MAX_CSV_BYTES = 1_048_576
    const val MAX_PICKS_PER_COLLECTION = 60
    const val PHOTO_PICK_MAX_BYTES = 1_048_576
    const val MAX_QUESTION = 2_000
    const val MAX_HUB_ASK_HISTORY = 6
    const val MAX_HUB_ASK_TURN_CHARS = 2_000
    const val DEFAULT_HUB_PHOTO_SEARCH_LIMIT = 60
    const val MAX_HUB_PHOTO_SEARCH_LIMIT = 100
    const val MAX_HUB_PHOTO_SEARCH_PEOPLE = 10
    const val MAX_HUB_PHOTO_SEARCH_QUERY = 120
    const val MAX_HUB_PHOTO_SEARCH_PAGE = 100_000
}
