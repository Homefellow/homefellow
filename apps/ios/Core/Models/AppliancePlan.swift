/// The appliance editor supplies answers, then presents these dates as returned.
enum CareHistory: String, Codable, Sendable {
    case thisMonth = "this_month", oneToThree = "one_to_three", threeToSix = "three_to_six"
    case thisYear = "this_year", lastYear = "last_year", longer, never, dontKnow = "unknown"
}

struct ApplianceChoices: Codable, Equatable, Sendable {
    var today: Day
    var last: CareHistory?
    var filterMonths: Int?
    var monthlyTests = false
}

struct ApplianceReview: Encodable, Equatable, Sendable {
    let choices: ApplianceChoices
    let revision: String
}

struct AppliancePlan: Decodable, Equatable, Sendable {
    enum State: String, Decodable, Sendable {
        case planned, off, unanswered, noFilter = "no_filter", sealed, noTank = "no_tank", unsupported
    }

    struct Step: Decodable, Equatable, Sendable {
        enum Job: String, Decodable, Sendable {
            case airFilter = "air_filter", waterFilter = "water_filter", batteries, alarmTest = "alarm_test", flush
        }
        enum Reason: String, Decodable, Sendable {
            case estimate, unknown, dueSoon = "due_soon", monthlyTest = "monthly_test"
        }

        let task: Job
        let firstDue: Day
        let every: Length
        let reason: Reason
    }

    let revision: String
    let state: State
    let tasks: [Step]
}
