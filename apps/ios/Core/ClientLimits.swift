// Generated from crates/core and crates/protocol by scripts/contracts/limits.py --write.

enum ClientLimits {
    static let maxSafeInteger = 9_007_199_254_740_991
    static let automaticBackupHours = 20
    static let maxCsvBytes = 1_048_576
    static let maxPicksPerCollection = 60
    static let photoPickMaxBytes = 1_048_576
    static let maxQuestion = 2_000
    static let maxHubAskHistory = 6
    static let maxHubAskTurnChars = 2_000
    static let defaultHubPhotoSearchLimit = 60
    static let maxHubPhotoSearchLimit = 100
    static let maxHubPhotoSearchPeople = 10
    static let maxHubPhotoSearchQuery = 120
    static let maxHubPhotoSearchPage = 100_000
}
