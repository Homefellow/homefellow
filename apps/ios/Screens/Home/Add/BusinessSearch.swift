import Contacts
import MapKit
import Observation

/// A business a search found.
struct FoundBusiness: Identifiable, Hashable, Sendable {
    let id: Int
    let name: String
    /// One line: "214 Alder Road, Millbrook".
    let address: String
    let phone: String
    let website: String
    let latitude: Double
    let longitude: Double

    var helper: FoundHelper { FoundHelper(name: name, phone: phone, address: address, website: website) }
}

/// Searching for a business by the words typed. The words go to whoever answers; nothing else about the home does.
protocol BusinessSearching: Sendable {
    func search(_ words: String) async throws -> [FoundBusiness]
}

/// Apple Maps' search (MapKit's MKLocalSearch): free, no key. The words typed go to Apple.
struct MapsBusinessSearch: BusinessSearching {
    func search(_ words: String) async throws -> [FoundBusiness] {
        let request = MKLocalSearch.Request()
        request.naturalLanguageQuery = words
        request.resultTypes = .pointOfInterest
        let response = try await MKLocalSearch(request: request).start()
        return response.mapItems.prefix(12).enumerated().compactMap { i, item in
            guard let name = item.name?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty else { return nil }
            let c: CLLocationCoordinate2D
            if #available(iOS 26, macOS 26, *) {
                c = item.location.coordinate
            } else {
                c = item.placemark.coordinate
            }
            return FoundBusiness(id: i, name: name, address: Self.oneLine(item), phone: item.phoneNumber ?? "",
                                 website: item.url?.absoluteString ?? "", latitude: c.latitude, longitude: c.longitude)
        }
    }

    /// The address on one line, as Maps gives it.
    private static func oneLine(_ item: MKMapItem) -> String {
        // Without the country: the family's own.
        let full: String
        if #available(iOS 26, macOS 26, *) {
            full = item.addressRepresentations?.fullAddress(includingRegion: false, singleLine: true) ?? item.address?.shortAddress ?? ""
        } else if let postal = item.placemark.postalAddress {
            full = CNPostalAddressFormatter.string(from: postal, style: .mailingAddress)
        } else {
            full = item.placemark.title ?? ""
        }
        return full.replacingOccurrences(of: "\n", with: ", ")
    }
}

/// What the sheet holds, apart from the screen: the words, and a search only when asked. Checked in
/// AddFlowTests.swift.
@MainActor
@Observable
final class BusinessSearchModel {
    enum Phase: Equatable { case idle, looking, done, failed }

    var query: String {
        didSet {
            if trimmed != oldValue.trimmingCharacters(in: .whitespacesAndNewlines) { reset() }
        }
    }
    private var request = 0
    private(set) var results: [FoundBusiness] = []
    private(set) var phase: Phase = .idle
    /// The words the results are for, so a result never stands for words since changed.
    private(set) var searched: String?
    let searching: any BusinessSearching

    init(words: String, searching: any BusinessSearching) {
        query = words
        self.searching = searching
    }

    var trimmed: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

    func reset() {
        request += 1
        phase = .idle
        results = []
        searched = nil
    }

    /// Searches for the words as they stand: only ever from Search.
    func search() async {
        let q = trimmed
        guard !q.isEmpty, phase != .looking else { return }
        reset()
        let started = request
        phase = .looking
        searched = q
        do {
            let found = try await searching.search(q)
            guard started == request else { return }
            guard !Task.isCancelled else { reset(); return }
            results = found
            phase = .done
        } catch {
            guard started == request else { return }
            guard !Task.isCancelled else { reset(); return }
            // MapKit says "nothing found" as an error; only a failure to reach Apple is said as one.
            if let e = error as? MKError, e.code == .placemarkNotFound {
                results = []
                phase = .done
            } else {
                phase = .failed
            }
        }
    }
}

/// Only read the fields the selected card actually supplies.
enum ContactReading {
    static func helper(_ c: CNContact) -> FoundHelper {
        let keys = CNContactFormatter.descriptorForRequiredKeys(for: .fullName)
        let person = c.areKeysAvailable([keys])
            ? CNContactFormatter.string(from: c, style: .fullName)?.trimmingCharacters(in: .whitespaces) ?? "" : ""
        let name = person.isEmpty && c.isKeyAvailable(CNContactOrganizationNameKey) ? c.organizationName : person
        let address = c.isKeyAvailable(CNContactPostalAddressesKey) ? c.postalAddresses.first.map {
            CNPostalAddressFormatter.string(from: $0.value, style: .mailingAddress).replacingOccurrences(of: "\n", with: ", ")
        } ?? "" : ""
        let phone = c.isKeyAvailable(CNContactPhoneNumbersKey) ? c.phoneNumbers.first?.value.stringValue ?? "" : ""
        let website = c.isKeyAvailable(CNContactUrlAddressesKey) ? c.urlAddresses.first.map { $0.value as String } ?? "" : ""
        let email = c.isKeyAvailable(CNContactEmailAddressesKey) ? c.emailAddresses.first.map { $0.value as String } ?? "" : ""
        return FoundHelper(name: name, phone: phone, address: address, website: website, email: email)
    }
}
