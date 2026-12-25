import Testing
@testable import HouseholdValues

@Suite("Lists labels")
struct ListTermsTests {
    @Test func emptyOneAndMany() {
        #expect([0, 1, 2].map(ListTerms.listCount) == ["0 lists", "1 list", "2 lists"])
        #expect([0, 1, 12].map(ListTerms.toGet) == ["Nothing to get", "1 to get", "12 to get"])
        #expect(ListTerms.tickedOff(3) == "3 ticked off")
        #expect(ListTerms.itemsToGet(1) == "1 item to get")
        #expect(ListTerms.itemsToGet(11) == "11 items to get")
    }
}
