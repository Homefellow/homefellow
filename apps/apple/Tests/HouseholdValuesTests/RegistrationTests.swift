import Foundation
import Testing
@testable import HouseholdValues

@Suite("Registration choices")
struct RegistrationTests {
    @Test func anOlderSavedYearStaysVisibleButTheNextChoiceUsesTheOfferedYear() throws {
        let reply = Data(#"""
        {"due":"2021-03-17","years":[2021,2026,2027,2028,2029],
         "months":[{"month":3,"first_year":2027},{"month":11,"first_year":2026}]}
        """#.utf8)
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let plan = try decoder.decode(RegistrationPlan.self, from: reply)
        #expect(plan.years.first == 2021)
        #expect(plan.due == Day("2021-03-17"))
        #expect(plan.choice(3)?.selection(in: 2021) == PartialDate("2027-03"))
        #expect(plan.choice(11)?.selection(in: nil) == PartialDate("2026-11"))
        #expect(plan.choice(11)?.selection(in: 2028) == PartialDate("2028-11"))
        #expect(plan.choice(nil) == nil)
        #expect(plan.choice(13) == nil)
    }
}
