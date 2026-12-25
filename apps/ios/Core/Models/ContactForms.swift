import Foundation

/// Flat V1 forms leave a blank filter out. A CSV mapping can explicitly
/// omit a column by encoding a null for that key.
private func given(_ value: String?) -> String? {
    let trimmed = value?.trimmingCharacters(in: .whitespacesAndNewlines)
    return trimmed?.isEmpty == false ? trimmed : nil
}

extension ContactsFilter: Encodable {
    private enum CodingKeys: CodingKey { case query, tag, year, missingAddressOnly, includeCardYear }

    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encodeIfPresent(given(query), forKey: .query)
        try fields.encodeIfPresent(given(tag), forKey: .tag)
        try fields.encodeIfPresent(given(year), forKey: .year)
        if missingAddressOnly { try fields.encode(true, forKey: .missingAddressOnly) }
        try fields.encodeIfPresent(given(includeCardYear), forKey: .includeCardYear)
    }
}

struct CardYearForm: Encodable, Sendable {
    let contact: RowID
    let year: String
    let change: CardYearChange

    private enum CodingKeys: CodingKey { case contact, year, include, sentOn, receivedOn }

    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(contact, forKey: .contact)
        try fields.encode(year, forKey: .year)
        try fields.encode(change.include, forKey: .include)
        try fields.encode(change.sentOn, forKey: .sentOn)
        try fields.encode(change.receivedOn, forKey: .receivedOn)
    }
}

extension CsvImport: Encodable {
    private enum CodingKeys: CodingKey { case csv, mapping, defaultTag, year, restoreRemoved, revision }

    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(csv, forKey: .csv)
        if !mapping.isEmpty { try fields.encode(mapping, forKey: .mapping) }
        try fields.encodeIfPresent(given(defaultTag), forKey: .defaultTag)
        try fields.encodeIfPresent(given(year), forKey: .year)
        if restoreRemoved { try fields.encode(true, forKey: .restoreRemoved) }
        try fields.encodeIfPresent(revision, forKey: .revision)
    }
}

extension CsvExport: Encodable {
    private enum CodingKeys: CodingKey { case format, tag, year, onlyComplete }

    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(format, forKey: .format)
        try fields.encodeIfPresent(given(tag), forKey: .tag)
        try fields.encodeIfPresent(given(year), forKey: .year)
        if onlyComplete { try fields.encode(true, forKey: .onlyComplete) }
    }
}
