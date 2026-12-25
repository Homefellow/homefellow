import SwiftUI

// Inline Draft Action Cards for Ask V1 write proposals (ADR 008) on iPhone and iPad.
// Follows Homefellow's design system: quiet Palette.paper card with hairline border,
// one Sun primary confirm button, quiet hairline secondary Edit/Cancel/Undo controls.

struct AskProposalsStackView: View {
    let messageId: String
    let proposals: [AskProposal]
    let onConfirm: (String, AskCardEdit?) async -> Void
    let onConfirmAll: () async -> Void
    let onDismiss: (String) async -> Void
    let onUndo: (String) async -> Void

    @State private var busyAll = false

    private var pendingCount: Int {
        proposals.filter { $0.status.isPending }.count
    }

    var body: some View {
        if !proposals.isEmpty {
            VStack(alignment: .leading, spacing: Space.s) {
                if pendingCount >= 2 {
                    HStack {
                        Text("\(pendingCount) changes ready")
                            .hfText(.small)
                            .foregroundStyle(Palette.ink2)
                        Spacer()
                        SunBarButton(title: busyAll ? "Saving…" : "Confirm all") {
                            guard !busyAll else { return }
                            busyAll = true
                            Task {
                                await onConfirmAll()
                                busyAll = false
                            }
                        }
                        .disabled(busyAll)
                    }
                }
                ForEach(proposals) { proposal in
                    AskProposalCardView(
                        proposal: proposal,
                        onConfirm: { edited in await onConfirm(proposal.id, edited) },
                        onDismiss: { await onDismiss(proposal.id) },
                        onUndo: { await onUndo(proposal.id) }
                    )
                }
            }
            .padding(.top, Space.xxs)
        }
    }
}

struct AskProposalCardView: View {
    let proposal: AskProposal
    let onConfirm: (AskCardEdit?) async -> Void
    let onDismiss: () async -> Void
    let onUndo: () async -> Void

    @State private var busy = false
    @State private var editing = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(alignment: .firstTextBaseline, spacing: Space.xs) {
                Text(proposal.domain.label)
                    .hfText(.small)
                    .foregroundStyle(Palette.ink2)
                Spacer(minLength: 0)
                statusBadge
            }

            Text(proposal.title)
                .hfText(.item)
                .foregroundStyle(Palette.ink)
                .fixedSize(horizontal: false, vertical: true)

            if !proposal.details.isEmpty {
                VStack(alignment: .leading, spacing: Space.xxs) {
                    ForEach(Array(proposal.details.enumerated()), id: \.offset) { idx, row in
                        if idx > 0 { Hairline() }
                        HStack(alignment: .top, spacing: Space.s) {
                            Text(row.label)
                                .hfText(.small)
                                .foregroundStyle(Palette.ink2)
                                .frame(minWidth: 72, alignment: .leading)
                            Text(row.value)
                                .hfText(.small)
                                .foregroundStyle(Palette.ink)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
            }

            footer
        }
        .padding(Space.m)
        .background(Palette.paper, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(Palette.hairline, lineWidth: 1)
        )
        .sheet(isPresented: $editing) {
            if let draft = AskCardDraft(proposal) {
                AskProposalEditSheet(confirmLabel: proposal.confirmLabel, draft: draft) { edited in
                    editing = false
                    busy = true
                    Task {
                        await onConfirm(edited)
                        busy = false
                    }
                }
            }
        }
    }

    @ViewBuilder private var statusBadge: some View {
        switch proposal.status {
        case .pending:
            EmptyView()
        case .applied(_, let auto):
            Text(auto ? "Added" : "Saved")
                .hfText(.small)
                .foregroundStyle(Palette.ink)
                .padding(.horizontal, Space.xs)
                .padding(.vertical, 2)
                .background(SunUse.justAdded.colour, in: Capsule())
        case .dismissed:
            Text("Cancelled")
                .hfText(.small)
                .foregroundStyle(Palette.ink3)
        case .undone, .unavailable:
            Text(proposal.status == .undone ? "Undone" : "Unavailable")
                .hfText(.small)
                .foregroundStyle(Palette.ink3)
        }
    }

    @ViewBuilder private var footer: some View {
        switch proposal.status {
        case .pending:
            HStack(spacing: Space.s) {
                SunBarButton(title: busy ? "Saving…" : proposal.confirmLabel) {
                    guard !busy else { return }
                    busy = true
                    Task {
                        await onConfirm(nil)
                        busy = false
                    }
                }
                .disabled(busy)

                if AskCardDraft(proposal) != nil {
                    Button("Edit") { editing = true }
                        .buttonStyle(.bordered)
                        .disabled(busy)
                }

                Spacer(minLength: 0)

                Button("Cancel") {
                    guard !busy else { return }
                    busy = true
                    Task {
                        await onDismiss()
                        busy = false
                    }
                }
                .buttonStyle(.borderless)
                .disabled(busy)
            }
            .padding(.top, Space.xxs)

        case .applied(let entryId, let auto):
            HStack(spacing: Space.s) {
                Text(auto ? "Saved automatically" : "Saved to your home")
                    .hfText(.small)
                    .foregroundStyle(Palette.ink2)
                Spacer(minLength: 0)
                if !entryId.isEmpty {
                    Button(busy ? "Undoing…" : "Undo") {
                        guard !busy else { return }
                        busy = true
                        Task {
                            await onUndo()
                            busy = false
                        }
                    }
                    .buttonStyle(.bordered)
                    .disabled(busy)
                }
            }

        case .dismissed, .undone, .unavailable:
            EmptyView()
        }
    }
}
