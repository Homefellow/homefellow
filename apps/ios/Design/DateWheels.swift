import SwiftUI

// Dates are picked, never typed (docs/app.md, "What a builder must not do"), on Home. A birthday uses the birthday
// wheels as Contacts asks one: month, day, and a year that can be "No year" (the top row). When something was born or installed may be just a year, or a month and year, so those wheels allow "No month" and
// "No day". At the largest text sizes the wheels become three menus, still picked.

/// The wheels (or, at the largest text sizes, three menus) for a DateDraft.
struct DateWheels: View {
    @Binding var draft: DateDraft
    let mode: DateDraft.Mode
    /// A birthday's year column is ordered for whom it's for: a child's, or (by default) a grown-up's.
    var child = false
    /// The years offered, latest first.
    var years: [Int] = DateWheels.pastYears()

    @Environment(\.dynamicTypeSize) private var typeSize

    static func pastYears(through last: Int = Calendar.current.component(.year, from: .now)) -> [Int] {
        Array(stride(from: last, through: 1900, by: -1))
    }

    var body: some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: Space.xs) {
                    monthPicker.pickerStyle(.menu)
                    dayPicker.pickerStyle(.menu)
                    yearPicker.pickerStyle(.menu)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                HStack(spacing: 0) {
                    // The month takes what the day and year leave, so "No month" and "September" are whole.
                    monthPicker.frame(maxWidth: .infinity)
                    // Wide enough for "No day" and "No year" whole.
                    dayPicker.frame(width: 96)
                    yearPicker.frame(width: 104)
                }
                .pickerStyle(.wheel)
            }
        }
        .tint(Palette.ink)
        .sensoryFeedback(.selection, trigger: draft)
    }

    private var monthPicker: some View {
        Picker("Month", selection: Binding(get: { draft.month }, set: { draft.month = $0; draft.fit() })) {
            if mode == .partial { Text("No month").minimumScaleFactor(0.7).tag(Int?.none) } else if draft.month == nil { Text("Month").tag(Int?.none) }
            ForEach(1...12, id: \.self) { m in Text(DateDraft.monthName(m)).tag(Int?.some(m)) }
        }
    }

    private var dayPicker: some View {
        Picker("Day", selection: Binding(get: { draft.day }, set: { draft.day = $0; draft.fit() })) {
            Text(mode == .partial ? "No day" : "Day").minimumScaleFactor(0.7).tag(Int?.none)
            ForEach(1...DateDraft.days(month: draft.month, year: draft.year), id: \.self) { d in Text("\(d)").tag(Int?.some(d)) }
        }
        .disabled(mode == .partial && draft.month == nil)
    }

    private var yearPicker: some View {
        Picker("Year", selection: Binding(get: { draft.year }, set: { draft.year = $0; draft.fit() })) {
            if mode == .birthday {
                ForEach(DateDraft.birthdayYears(today: Day.today(in: .current), child: child), id: \.self) { y in
                    Text(y.map(String.init) ?? "No year").minimumScaleFactor(0.7).tag(y)
                }
            } else {
                if draft.year == nil { Text("Year").tag(Int?.none) }
                ForEach(years, id: \.self) { y in Text(String(y)).tag(Int?.some(y)) }
            }
        }
    }
}

/// A year picked from a wheel (a car's year), or a menu at the largest text sizes.
struct YearWheel: View {
    @Binding var year: Int?
    var years: [Int] = DateWheels.pastYears(through: Calendar.current.component(.year, from: .now) + 1)
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let picker = Picker("Year", selection: $year) {
            if year == nil { Text("Year").tag(Int?.none) }
            ForEach(years, id: \.self) { y in Text(String(y)).tag(Int?.some(y)) }
        }
        .tint(Palette.ink)
        if typeSize.isAccessibilitySize {
            picker.pickerStyle(.menu)
        } else {
            picker.pickerStyle(.wheel)
        }
    }
}
