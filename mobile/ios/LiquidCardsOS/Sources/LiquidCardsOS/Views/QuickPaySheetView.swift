import SwiftUI
import UIKit

// MARK: - Quick Pay & Receive Sheet (`Envoyer` / `Recevoir`)

public struct QuickPaySheetView: View {
    public enum Mode: String, CaseIterable, Identifiable {
        case send = "Envoyer"
        case receive = "Recevoir"
        public var id: String { rawValue }
    }

    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss

    @State private var mode: Mode = .send
    @State private var selectedContactId: String = "c_camille"
    @State private var amountDigits: String = "25"
    @State private var memo: String = ""
    @State private var receiveAmountMinor: Int64 = 2500
    @State private var copiedLink: Bool = false

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private var selectedContact: QuickPayContact {
        store.quickPayContacts.first(where: { $0.id == selectedContactId })
            ?? store.quickPayContacts.first
            ?? QuickPayContact(id: "c_camille", name: "Camille", initials: "CL", handle: "@camille.l", tone: .action)
    }

    private var parsedAmountMinor: Int64 {
        let normalized = amountDigits.replacingOccurrences(of: ",", with: ".")
        guard let value = Double(normalized), value > 0 else { return 0 }
        return Int64(round(value * 100))
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                ScrollView(.vertical, showsIndicators: false) {
                    VStack(spacing: 18) {
                        // Mode Segmented Pill
                        HStack(spacing: 6) {
                            ForEach(Mode.allCases) { item in
                                let active = mode == item
                                Button {
                                    LiquidTokens.Haptics.light()
                                    withAnimation(LiquidTokens.Motion.microTap) {
                                        mode = item
                                    }
                                } label: {
                                    Text(item.rawValue)
                                        .font(LiquidTokens.Typography.headline)
                                        .foregroundStyle(active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 10)
                                        .background(
                                            Capsule().fill(active ? LiquidTokens.Colors.accentFinance : Color.clear)
                                        )
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(4)
                        .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))

                        if mode == .send {
                            sendModeContent
                        } else {
                            receiveModeContent
                        }
                    }
                    .padding(20)
                }
            }
            .navigationTitle(mode == .send ? "Envoi instantané" : "Recevoir un paiement")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") {
                        dismiss()
                    }
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Send Tab (Contacts + Circular Numeric Keypad)

    @ViewBuilder
    private var sendModeContent: some View {
        VStack(spacing: 18) {
            // Favorite Contacts Strip
            VStack(alignment: .leading, spacing: 8) {
                Text("CONTACTS FAVORIS")
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)

                HStack(spacing: 12) {
                    ForEach(store.quickPayContacts) { contact in
                        let isSelected = contact.id == selectedContactId
                        Button {
                            LiquidTokens.Haptics.light()
                            withAnimation(LiquidTokens.Motion.microTap) {
                                selectedContactId = contact.id
                            }
                        } label: {
                            VStack(spacing: 6) {
                                ZStack {
                                    Circle()
                                        .fill(
                                            isSelected
                                                ? LiquidTokens.Colors.accent(for: contact.tone)
                                                : LiquidTokens.Colors.cardElevated
                                        )
                                        .frame(width: 52, height: 52)
                                    Text(contact.initials)
                                        .font(LiquidTokens.Typography.headline)
                                        .foregroundStyle(
                                            isSelected
                                                ? LiquidTokens.Colors.canvasBackground
                                                : LiquidTokens.Colors.textPrimary
                                        )
                                }
                                .overlay(
                                    Circle()
                                        .strokeBorder(
                                            isSelected ? LiquidTokens.Colors.textPrimary : LiquidTokens.Colors.cardBorder,
                                            lineWidth: isSelected ? 2 : 1
                                        )
                                )
                                Text(contact.name)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(isSelected ? LiquidTokens.Colors.textPrimary : LiquidTokens.Colors.textSecondary)
                            }
                            .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            // Hero Amount Display + Quick Presets
            VStack(spacing: 10) {
                Text(amountDigits.isEmpty ? "0 €" : "\(amountDigits) €")
                    .font(.system(size: 46, weight: .bold, design: .default).monospacedDigit())
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)

                HStack(spacing: 8) {
                    ForEach(["10", "20", "35", "50"], id: \.self) { preset in
                        Button {
                            LiquidTokens.Haptics.light()
                            amountDigits = preset
                        } label: {
                            Text("\(preset) €")
                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                                .foregroundStyle(amountDigits == preset ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 6)
                                .background(Capsule().fill(LiquidTokens.Colors.cardElevated))
                                .overlay(
                                    Capsule().strokeBorder(
                                        amountDigits == preset ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.cardBorder,
                                        lineWidth: 1
                                    )
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }

                TextField(
                    "",
                    text: $memo,
                    prompt: Text("Ajouter un mot (ex. Déjeuner Marais)…")
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                )
                .font(LiquidTokens.Typography.body)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
            }

            // Circular Numeric Keypad
            let rows: [[String]] = [
                ["1", "2", "3"],
                ["4", "5", "6"],
                ["7", "8", "9"],
                [",", "0", "⌫"]
            ]

            VStack(spacing: 12) {
                ForEach(rows, id: \.self) { row in
                    HStack(spacing: 18) {
                        ForEach(row, id: \.self) { key in
                            Button {
                                handleKeyTap(key)
                            } label: {
                                Group {
                                    if key == "⌫" {
                                        Image(systemName: "delete.left.fill")
                                            .font(.system(size: 18, weight: .semibold))
                                    } else {
                                        Text(key)
                                            .font(.system(size: 22, weight: .semibold).monospacedDigit())
                                    }
                                }
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .frame(width: 68, height: 68)
                                .background(Circle().fill(LiquidTokens.Colors.cardSurface))
                                .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }

            // Submit Button
            Button {
                guard parsedAmountMinor > 0 else { return }
                LiquidTokens.Haptics.medium()
                Task {
                    await store.initiateQuickPay(
                        recipientName: selectedContact.name,
                        amountMinor: parsedAmountMinor,
                        memo: memo
                    )
                    dismiss()
                }
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "paperplane.fill")
                    Text(
                        parsedAmountMinor > 0
                            ? "Envoyer \(LiquidCurrency.format(minor: parsedAmountMinor, currency: "EUR")) à \(selectedContact.name)"
                            : "Saisir un montant"
                    )
                }
                .font(LiquidTokens.Typography.headline)
                .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 15)
                .background(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .fill(parsedAmountMinor > 0 ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.cardBorder)
                )
            }
            .buttonStyle(.plain)
            .disabled(parsedAmountMinor <= 0)
        }
    }

    // MARK: - Receive Tab (QR Code + NFC Tap-to-Pay)

    @ViewBuilder
    private var receiveModeContent: some View {
        let payLink = "https://qelya.pay/u/alex?amount=\(receiveAmountMinor)"
        VStack(spacing: 18) {
            VStack(spacing: 14) {
                Text("SCANNER OU APPROCHER UN IPHONE")
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.accentAction)

                if let qr = LiquidQRCodeGenerator.generate(from: payLink) {
                    Image(uiImage: qr)
                        .interpolation(.none)
                        .resizable()
                        .scaledToFit()
                        .frame(width: 196, height: 196)
                        .padding(14)
                        .background(
                            RoundedRectangle(cornerRadius: 20, style: .continuous)
                                .fill(LiquidTokens.Colors.textPrimary)
                        )
                }

                VStack(spacing: 3) {
                    Text(store.userProfile.displayName)
                        .font(LiquidTokens.Typography.cardTitle)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    Text("Montant demandé : \(LiquidCurrency.format(minor: receiveAmountMinor, currency: "EUR"))")
                        .font(LiquidTokens.Typography.numericBody)
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                }

                HStack(spacing: 8) {
                    ForEach([Int64(1500), Int64(2500), Int64(5000)], id: \.self) { preset in
                        Button {
                            LiquidTokens.Haptics.light()
                            receiveAmountMinor = preset
                        } label: {
                            Text(LiquidCurrency.format(minor: preset, currency: "EUR"))
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(receiveAmountMinor == preset ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 6)
                                .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                                .overlay(
                                    Capsule().strokeBorder(
                                        receiveAmountMinor == preset ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.cardBorder,
                                        lineWidth: 1
                                    )
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding(20)
            .frame(maxWidth: .infinity)
            .liquidCardSurface(cornerRadius: 24)

            // NFC Tap-to-Pay Receive Pill
            HStack(spacing: 12) {
                ZStack {
                    Circle()
                        .fill(LiquidTokens.Colors.accentAction.opacity(0.18))
                        .frame(width: 44, height: 44)
                    Image(systemName: "wave.3.right.circle.fill")
                        .font(.system(size: 22))
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text("Réception sans contact NFC")
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    Text("Approchez une carte ou un téléphone pour encaisser instantanément.")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }
                Spacer()
            }
            .padding(14)
            .liquidCardSurface(cornerRadius: 18, borderColor: LiquidTokens.Colors.accentAction.opacity(0.45))

            Button {
                UIPasteboard.general.string = payLink
                LiquidTokens.Haptics.success()
                copiedLink = true
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: copiedLink ? "checkmark.circle.fill" : "link")
                    Text(copiedLink ? "Lien de paiement copié" : "Copier mon lien de paiement")
                }
                .font(LiquidTokens.Typography.headline)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 14)
                .liquidCardSurface(cornerRadius: 16, borderColor: LiquidTokens.Colors.accentAction.opacity(0.5))
            }
            .buttonStyle(.plain)
        }
    }

    private func handleKeyTap(_ key: String) {
        LiquidTokens.Haptics.light()
        if key == "⌫" {
            if !amountDigits.isEmpty {
                amountDigits.removeLast()
            }
            return
        }
        if key == "," {
            if !amountDigits.contains(",") {
                amountDigits = amountDigits.isEmpty ? "0," : amountDigits + ","
            }
            return
        }
        if let commaIdx = amountDigits.firstIndex(of: ",") {
            let decimals = amountDigits[amountDigits.index(after: commaIdx)...]
            if decimals.count >= 2 { return }
        }
        if amountDigits == "0" {
            amountDigits = key
        } else if amountDigits.count < 7 {
            amountDigits.append(key)
        }
    }
}

// MARK: - Digital Receipt Sheet (`Reçu numérique`)

public struct DigitalReceiptSheetView: View {
    public let transaction: RecentTransaction
    @Environment(\.dismiss) private var dismiss
    @State private var copiedReceipt: Bool = false

    public init(transaction: RecentTransaction) {
        self.transaction = transaction
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                VStack(spacing: 18) {
                    VStack(spacing: 12) {
                        ZStack {
                            Circle()
                                .fill(LiquidTokens.Colors.accentFinance.opacity(0.16))
                                .frame(width: 60, height: 60)
                            Image(systemName: "checkmark.seal.fill")
                                .font(.system(size: 28))
                                .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        }

                        Text(transaction.merchantName)
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)

                        Text("-\(LiquidCurrency.format(minor: transaction.amountMinor, currency: transaction.currency))")
                            .font(LiquidTokens.Typography.heroMetric)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)

                        Text("Paiement réglé • \(transaction.timestampLabel)")
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.accentFinance)
                    }
                    .padding(.top, 12)

                    VStack(spacing: 12) {
                        receiptRow(label: "Catégorie", value: transaction.category)
                        Divider().overlay(LiquidTokens.Colors.cardBorder)
                        receiptRow(label: "Lieu", value: transaction.location)
                        Divider().overlay(LiquidTokens.Colors.cardBorder)
                        receiptRow(label: "Moyen de paiement", value: transaction.paymentMethod)
                        Divider().overlay(LiquidTokens.Colors.cardBorder)
                        receiptRow(label: "Référence", value: transaction.id.uppercased())
                    }
                    .padding(16)
                    .liquidCardSurface(cornerRadius: 20)

                    Button {
                        let summary = "\(transaction.merchantName) — \(LiquidCurrency.format(minor: transaction.amountMinor, currency: transaction.currency)) (\(transaction.timestampLabel), \(transaction.category))"
                        UIPasteboard.general.string = summary
                        LiquidTokens.Haptics.success()
                        copiedReceipt = true
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: copiedReceipt ? "checkmark" : "square.and.arrow.up")
                            Text(copiedReceipt ? "Reçu copié" : "Copier le justificatif")
                        }
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 14)
                        .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(LiquidTokens.Colors.accentAction))
                    }
                    .buttonStyle(.plain)

                    Spacer()
                }
                .padding(20)
            }
            .navigationTitle("Reçu numérique")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") { dismiss() }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    @ViewBuilder
    private func receiptRow(label: String, value: String) -> some View {
        HStack {
            Text(label)
                .font(LiquidTokens.Typography.body)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)
            Spacer()
            Text(value)
                .font(LiquidTokens.Typography.body.weight(.semibold))
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                .multilineTextAlignment(.trailing)
        }
    }
}
