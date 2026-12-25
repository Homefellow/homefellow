import Foundation
import Observation

struct VehicleMatch: Equatable, Sendable {
    let model: String
    let year: Int?
}

/// Both actions are explicit. A model list only needs the make, never a VIN.
protocol VehicleDirectory: Sendable {
    func model(_ vin: String) async throws -> VehicleMatch?
    func models(make: String) async throws -> [String]
}

struct NHTSA: VehicleDirectory {
    private struct Reply: Decodable {
        let results: [Row]
        enum CodingKeys: String, CodingKey { case results = "Results" }
    }

    private struct Row: Decodable {
        let model: String?
        let year: Int?
        let name: String?

        enum Keys: String, CodingKey { case model = "Model", year = "ModelYear", name = "Model_Name" }

        init(from decoder: Decoder) throws {
            let values = try? decoder.container(keyedBy: Keys.self)
            func text(_ key: Keys) -> String? {
                guard let value = try? values?.decode(String.self, forKey: key) else { return nil }
                let clean = value.trimmingCharacters(in: .whitespacesAndNewlines)
                return clean.isEmpty || clean.lowercased() == "not applicable" ? nil : clean
            }
            model = text(.model)
            year = text(.year).flatMap(Int.init)
            name = text(.name)
        }
    }

    static func match(in data: Data, thisYear: Int) throws -> VehicleMatch? {
        guard let first = try JSONDecoder().decode(Reply.self, from: data).results.first,
              let model = first.model else { return nil }
        let year = first.year.flatMap { (1980...thisYear + 1).contains($0) ? $0 : nil }
        return VehicleMatch(model: model, year: year)
    }

    static func names(in data: Data) throws -> [String] {
        let rows = try JSONDecoder().decode(Reply.self, from: data).results
        var seen = Set<String>()
        return rows.compactMap(\.name).filter { seen.insert($0.lowercased()).inserted }.sorted()
    }

    func model(_ vin: String) async throws -> VehicleMatch? {
        guard let number = VIN.normalized(vin), VIN.checks(number) else { return nil }
        let data = try await fetch("DecodeVinValues", number)
        return try Self.match(in: data, thisYear: Calendar.current.component(.year, from: .now))
    }

    func models(make: String) async throws -> [String] {
        let data = try await fetch("GetModelsForMake", make)
        return try Self.names(in: data)
    }

    static func url(_ operation: String, _ value: String) throws -> URL {
        let name = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name != ".", name != "..",
              let path = name.addingPercentEncoding(withAllowedCharacters: .alphanumerics),
              let url = URL(string: "https://vpic.nhtsa.dot.gov/api/vehicles/\(operation)/\(path)?format=json")
        else { throw URLError(.badURL) }
        return url
    }

    private func fetch(_ operation: String, _ value: String) async throws -> Data {
        let url = try Self.url(operation, value)
        let session = URLSession(configuration: .ephemeral)
        defer { session.invalidateAndCancel() }
        let request = URLRequest(url: url, timeoutInterval: 8)
        let (bytes, response) = try await session.bytes(for: request, delegate: NoRedirect())
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        var data = Data()
        for try await byte in bytes {
            guard data.count < 2 * 1024 * 1024 else { throw URLError(.dataLengthExceedsMaximum) }
            data.append(byte)
        }
        return data
    }

    /// Consent covers only the named directory.
    private final class NoRedirect: NSObject, URLSessionTaskDelegate {
        func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                        newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
            completionHandler(nil)
        }
    }
}

/// Shared by both model pickers. Dismissing the page or choosing a different answer retires the lookup.
@MainActor
@Observable
final class VehicleSearch {
    enum More: Equatable { case notAsked, asking, looking, found([String]), failed }

    var more: More = .notAsked
    private(set) var lookingUp = false
    private(set) var lookupFailed = false
    private var generation = 0
    private let directory: any VehicleDirectory

    init(directory: any VehicleDirectory = NHTSA()) { self.directory = directory }

    func reset() {
        generation += 1
        more = .notAsked
        lookingUp = false
        lookupFailed = false
    }

    func findModel(_ vin: String, draft: () -> AddDraft, apply: (AddDraft) -> Void) async {
        var answer = draft()
        let v = answer.vehicle
        guard !lookingUp, answer.current == .vehicleModel, !answer.typingName, v.fromVIN, v.vin == vin else { return }
        let request = generation
        lookingUp = true
        lookupFailed = false
        let match = try? await directory.model(vin)
        guard generation == request else { return }
        lookingUp = false
        guard !Task.isCancelled, draft() == answer else { return }
        guard let match else { lookupFailed = true; return }
        let listed = VehicleLists.bundled.model(v.kind, make: v.make, name: match.model)
        answer.vehicle.year = v.year ?? match.year
        answer.chooseModel(listed?.name ?? match.model, body: listed?.body)
        apply(answer)
    }

    func searchMore(draft: () -> AddDraft) async {
        let question = draft()
        guard more == .asking, question.current == .vehicleModel, !question.typingName,
              question.vehicle.kind == "car", let make = question.vehicle.make else { return }
        let request = generation
        more = .looking
        let names = try? await directory.models(make: make)
        guard generation == request else { return }
        guard !Task.isCancelled, draft() == question else { more = .notAsked; return }
        guard let names else { more = .failed; return }
        let have = Set(VehicleLists.bundled.models(question.vehicle.kind, make: make).map { $0.name.lowercased() })
        more = .found(names.filter { !have.contains($0.lowercased()) }.sorted())
    }
}
