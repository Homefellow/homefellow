import SwiftUI

// Inline Draft Action Cards for Ask V1 write proposals (ADR 008) on macOS.
// Uses MacPalette.panel + hairline border, .macPrimary sun confirm button, and .macPush secondary actions.

struct MacAskProposalsStackView: View {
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
            VStack(alignment: .leading, spacing: MacSpace.s) {
                if pendingCount >= 2 {
                    HStack {
                        Text("\(pendingCount) changes ready")
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                        Spacer()
                        Button(busyAll ? "Saving…" : "Confirm all") {
                            guard !busyAll else { return }
                            busyAll = true
                            Task {
                                await onConfirmAll()
                                busyAll = false
                            }
                        }
                        .buttonStyle(.macPrimary)
                        .disabled(busyAll)
                    }
                }
                ForEach(proposals) { proposal in
                    MacAskProposalCard(
                        proposal: proposal,
                        onConfirm: { edited in await onConfirm(proposal.id, edited) },
                        onDismiss: { await onDismiss(proposal.id) },
                        onUndo: { await onUndo(proposal.id) }
                    )
                }
            }
            .frame(maxWidth: 640, alignment: .leading)
            .padding(.top, 2)
        }
    }
}

struct MacAskProposalCard: View {
    let proposal: AskProposal
    let onConfirm: (AskCardEdit?) async -> Void
    let onDismiss: () async -> Void
    let onUndo: () async -> Void

    @State private var busy = false
    @State private var editing = false

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            HStack(alignment: .firstTextBaseline, spacing: MacSpace.xs) {
                Text(proposal.domain.label)
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
                Spacer(minLength: 0)
                statusBadge
            }

            Text(proposal.title)
                .macText(.item)
                .foregroundStyle(MacPalette.ink)
                .fixedSize(horizontal: false, vertical: true)

            if !proposal.details.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(Array(proposal.details.enumerated()), id: \.offset) { idx, row in
                        if idx > 0 { MacHairline() }
                        HStack(alignment: .top, spacing: MacSpace.s) {
                            Text(row.label)
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink2)
                                .frame(minWidth: 76, alignment: .leading)
                            Text(row.value)
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
            }

            footer
        }
        .padding(MacSpace.m)
        .background(MacPalette.panel, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(MacPalette.hairline, lineWidth: 1)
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
                .macText(.small)
                .foregroundStyle(MacPalette.fixedInk)
                .padding(.horizontal, 8)
                .padding(.vertical, 2)
                .background(MacPalette.sunPale, in: Capsule())
        case .dismissed:
            Text("Cancelled")
                .macText(.small)
                .foregroundStyle(MacPalette.ink3)
        case .undone, .unavailable:
            Text(proposal.status == .undone ? "Undone" : "Unavailable")
                .macText(.small)
                .foregroundStyle(MacPalette.ink3)
        }
    }

    @ViewBuilder private var footer: some View {
        switch proposal.status {
        case .pending:
            HStack(spacing: MacSpace.s) {
                Button(busy ? "Saving…" : proposal.confirmLabel) {
                    guard !busy else { return }
                    busy = true
                    Task {
                        await onConfirm(nil)
                        busy = false
                    }
                }
                .buttonStyle(.macPrimary)
                .disabled(busy)

                if AskCardDraft(proposal) != nil {
                    Button("Edit") { editing = true }
                        .buttonStyle(.macPush)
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
                .buttonStyle(.macLink)
                .disabled(busy)
            }
            .padding(.top, 2)

        case .applied(let entryId, let auto):
            HStack(spacing: MacSpace.s) {
                Text(auto ? "Saved automatically" : "Saved to your home")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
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
                    .buttonStyle(.macPush)
                    .disabled(busy)
                }
            }

        case .dismissed, .undone, .unavailable:
            EmptyView()
        }
    }
}
