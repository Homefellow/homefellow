import SwiftUI

#if DEBUG
/// Home's screens for the walk-through (`-HFMacSnapshotExtras 1`): each kind of page, every step of adding, the
/// person and pet form, and a page's sheets, drawn from what the preview home holds.
@MainActor
enum MacHomeSnapshots {
    static func capture(store: HomeStore, router: MacRouter, snapshot: (String, AnyView) async -> Void) async {
        let l = store.lists
        // Each kind of page, as the right-hand pane draws it.
        let firsts = [l.people.first, l.people.first { $0.kind == "child" }, l.animals.first, l.vehicles.first, l.appliances.first, l.providers.first]
        var pages: [EntityPage] = []
        for summary in firsts.compactMap({ $0 }) {
            guard let page = try? await store.read({ try await $0.entityPage(summary.id, today: store.today) }) else { continue }
            if pages.contains(where: { $0.id == page.id }) { continue }
            pages.append(page)
            let kind = page.entityType == .person && summary.kind == "child" ? "child" : page.entityType.rawValue
            await snapshot("page-\(kind)", AnyView(
                MacEntityPage(page: page, store: store, router: router, reload: {}, add: { _ in })
                    .padding(MacSpace.l)
                    .frame(width: 820)
            ))
            await snapshot("sheet-edit-\(kind)", AnyView(MacEntityEditSheet(page: page, store: store, router: router) {}))
            await snapshot("sheet-picture-\(kind)", AnyView(
                MacPictureSheet(draft: PortraitDraft(page, access: store.accessGeneration, kind: HomeWords.text(page, HomeWords.kindColumn(page.entityType))),
                                store: store, router: router)))
            if page.entityType == .animal {
                await snapshot("sheet-who-looks-after", AnyView(MacLooksAfterSheet(page: page, store: store, router: router)))
                await snapshot("sheet-ask-about", AnyView(MacAskAboutSheet(entityName: HomeWords.inSentence(page), store: store, router: router)))
                await snapshot("sheet-note", AnyView(MacNoteSheet(entity: page.id, edit: MacNoteEdit(note: nil), store: store, router: router)))
                if let d = page.columns.first(where: { $0.id == "born" }) {
                    let e = HomeDetailEdit(target: .detail(d.id), label: HomeDetails.label(d.id, core: d.label), control: HomeDetailControl.of(d) ?? .partial,
                                           current: HomeDetails.current(d))
                    await snapshot("sheet-detail-born", AnyView(MacDetailSheet(edit: e, page: page, store: store, router: router)))
                }
            }
            if page.entityType == .provider {
                await snapshot("sheet-looks-after-from-helper", AnyView(MacLooksAfterSheet(page: page, store: store, router: router)))
            }
            if page.entityType == .vehicle {
                await snapshot("sheet-no-longer-here", AnyView(MacGoneSheet(page: page, store: store, router: router)))
            }
        }
        // The person and pet form.
        await snapshot("sheet-add-someone", AnyView(MacAddFormSheet(adding: .someone, store: store, router: router)))
        await snapshot("sheet-add-pet", AnyView(MacAddFormSheet(adding: .pet, kind: "dog", store: store, router: router)))
        // Every step of the adding sheet.
        let steps: [(String, AddStart, (MacAddModel) -> Void)] = [
            ("search", .search, { _ in }),
            ("helper-does", .helper, { _ in }),
            ("helper-who", .helper, { $0.draft.chooseDoes("vet") }),
            ("helper-for", .helper, { m in m.draft.chooseDoes("vet"); m.draft.typed("Paws & Claws") }),
            ("helper-review", .helper, { m in m.draft.chooseDoes("vet"); m.draft.typed("Paws & Claws"); m.draft.push(.helperReview) }),
            ("vehicle-kind", .vehicle, { _ in }),
            ("vehicle-make", .vehicle, { $0.draft.chooseKind("car") }),
            ("vehicle-model", .vehicle, { m in m.draft.chooseKind("car"); m.draft.chooseMake("Honda") }),
            ("vehicle-year", .vehicle, { m in m.draft.chooseKind("car"); m.draft.chooseMake("Honda"); m.draft.chooseModel("Pilot", body: .suv) }),
            ("vehicle-added", .vehicle, { m in m.draft.chooseKind("car"); m.draft.chooseMake("Honda"); m.draft.chooseModel("Pilot", body: .suv)
                m.draft.vehicle.year = 2019; m.addVehicle(); m.draft.registration(month: .init(month: 3, firstYear: 2027)) }),
            ("appliance-kind", .appliance, { _ in }),
            ("appliance-brand", .appliance, { $0.draft.chooseApplianceKind("furnace") }),
            ("appliance-age", .appliance, { m in m.draft.chooseApplianceKind("furnace"); m.draft.chooseBrand("Carrier") }),
            ("appliance-remind", .appliance, { m in m.draft.chooseApplianceKind("furnace"); m.draft.chooseBrand("Carrier"); m.draft.chooseAge(.fiveToTen)
                m.draft.appliance.filterLast = .oneToThree; m.draft.appliance.filterSize = "16 × 25 × 1" }),
            ("appliance-review", .appliance, { m in m.draft.chooseApplianceKind("smoke_alarm"); m.draft.chooseBrand(""); m.draft.chooseAge(.underFive)
                m.draft.appliance.count = 4; m.draft.appliance.batteriesLast = .lastYear; m.draft.appliance.batteryType = "9-volt"; m.draft.push(.applianceReview) }),
        ]
        // One id for every step (Paws & Claws' own), as one sheet keeps it from the first step to the page.
        let pawsAndClaws = l.providers.first?.id
        for (name, start, preset) in steps {
            let preset: (MacAddModel) -> Void = { m in
                if let id = pawsAndClaws { m.newID = id }
                preset(m)
            }
            await snapshot("sheet-add-\(name)", AnyView(MacAddStepsSheet(start: start, words: "", store: store, router: router, onAdded: nil, preset: preset) { _ in }))
        }
        await snapshot("sheet-add-vin", AnyView(MacVINSheet(thisYear: store.today.year) { _ in }))
        if let card = HomeQuestions.cards((try? await store.read { try await $0.guidedQuestions(limit: 20) }) ?? [], lists: l).first {
            await snapshot("home-question", AnyView(
                MacQuestionCard(card: card, store: store, router: router, answered: {}, skip: {}) { _ in }.padding(MacSpace.l).frame(width: 640)))
        }
    }
}
#endif
