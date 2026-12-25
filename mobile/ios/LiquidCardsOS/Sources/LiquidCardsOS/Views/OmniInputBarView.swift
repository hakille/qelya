import SwiftUI
import UIKit

/// Layer C — Bottom Thumb Zone Omni-Input Bar.
/// Three zero-friction consumer entry points:
/// 1. Silent French Telegraphic Text + Quick Suggestion Chips
/// 2. L'Œil Camera Vision (tap to open live viewfinder sheet, or hold to scan instantly)
/// 3. Direct Voice Mutation (press-and-hold live mutation on active card)
public struct OmniInputBarView: View {
    @Bindable var store: LiquidCoreStore
    @FocusState private var isTextFieldFocused: Bool

    private let quickSuggestions: [(label: String, query: String)] = [
        ("Météo Paris", "météo paris"),
        ("Prêt immo", "simulateur prêt"),
        ("Quiz Tokyo", "quiz tokyo"),
        ("Partager note", "partager addition 84€"),
        ("Vols Tokyo", "vols paris tokyo")
    ]

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    public var body: some View {
        VStack(spacing: 8) {
            // Contextual Quick Suggestions when typing
            if isTextFieldFocused && store.omniQueryText.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 7) {
                        ForEach(quickSuggestions, id: \.label) { item in
                            Button {
                                LiquidTokens.Haptics.light()
                                isTextFieldFocused = false
                                Task { await store.submitTelegraphicIntent(item.query) }
                            } label: {
                                Text(item.label)
                                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    .padding(.horizontal, 11)
                                    .padding(.vertical, 6)
                                    .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                                    .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, 16)
                }
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }

            // Active Multimodal Hold Status Pill
            if store.isVisionHolding || store.isVoiceHolding {
                HStack(spacing: 8) {
                    Circle()
                        .fill(
                            store.isVisionHolding
                                ? LiquidTokens.Colors.accentFinance
                                : LiquidTokens.Colors.accentAction
                        )
                        .frame(width: 8, height: 8)

                    Text(
                        store.isVisionHolding
                            ? "L'Œil actif — relâchez pour analyser l'étiquette"
                            : (store.ephemeralStack.isEmpty
                                ? "Dis Qelya… — relâchez pour ouvrir la carte"
                                : "Dis Qelya… — relâchez pour ajuster la carte")
                    )
                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)

                    Spacer()
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .liquidCardSurface(
                    cornerRadius: 14,
                    borderColor: store.isVisionHolding
                        ? LiquidTokens.Colors.accentFinance
                        : LiquidTokens.Colors.accentAction
                )
                .padding(.horizontal, 16)
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }

            // Primary Bottom Thumb Capsule
            HStack(spacing: 10) {
                // L'Œil Camera Vision Trigger (Tap for Viewfinder Sheet, Long-Press for Instant Scan)
                Button {
                    LiquidTokens.Haptics.light()
                    isTextFieldFocused = false
                    store.showVisionViewfinderSheet = true
                } label: {
                    Image(systemName: "viewfinder")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(
                            store.isVisionHolding
                                ? LiquidTokens.Colors.canvasBackground
                                : LiquidTokens.Colors.accentFinance
                        )
                        .frame(width: 42, height: 42)
                        .background(
                            Circle().fill(
                                store.isVisionHolding
                                    ? LiquidTokens.Colors.accentFinance
                                    : LiquidTokens.Colors.cardElevated
                            )
                        )
                        .overlay(
                            Circle().strokeBorder(
                                store.isVisionHolding
                                    ? LiquidTokens.Colors.accentFinance
                                    : LiquidTokens.Colors.cardBorder,
                                lineWidth: 1
                            )
                        )
                }
                .buttonStyle(.plain)
                .onLongPressGesture(minimumDuration: 0.45) {
                    withAnimation(LiquidTokens.Motion.microTap) {
                        store.isVisionHolding = false
                        store.activeInputMode = .telegraphicText
                    }
                    LiquidTokens.Haptics.rigid()
                    Task {
                        await store.triggerVisionCapture(
                            ocrHint: "Sony WH-1000XM5 • 349,00 € • Magasin"
                        )
                    }
                } onPressingChanged: { pressing in
                    if pressing {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.isVisionHolding = true
                            store.activeInputMode = .visionHold
                        }
                        LiquidTokens.Haptics.medium()
                    } else if store.isVisionHolding {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.isVisionHolding = false
                            store.activeInputMode = .telegraphicText
                        }
                    }
                }
                .accessibilityLabel("L'Œil. Touchez pour ouvrir le viseur ou maintenez pour scanner.")

                // Silent Telegraphic Text Field
                HStack(spacing: 6) {
                    TextField(
                        "",
                        text: $store.omniQueryText,
                        prompt: Text("Demandez à Qelya…")
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    )
                    .font(LiquidTokens.Typography.body)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .tint(LiquidTokens.Colors.accentAction)
                    .focused($isTextFieldFocused)
                    .submitLabel(.send)
                    .autocorrectionDisabled()
                    .onSubmit {
                        submitQuery()
                    }

                    if !store.omniQueryText.isEmpty {
                        Button {
                            submitQuery()
                        } label: {
                            Image(systemName: "arrow.up.circle.fill")
                                .font(.system(size: 22))
                                .foregroundStyle(LiquidTokens.Colors.accentAction)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 12)
                .frame(height: 42)
                .background(
                    Capsule().fill(LiquidTokens.Colors.cardElevated)
                )
                .overlay(
                    Capsule().strokeBorder(
                        isTextFieldFocused ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder,
                        lineWidth: 1
                    )
                )

                // Direct Voice Mutation Hold Trigger
                Image(systemName: "waveform")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(
                        store.isVoiceHolding
                            ? LiquidTokens.Colors.canvasBackground
                            : LiquidTokens.Colors.accentAction
                    )
                    .frame(width: 42, height: 42)
                    .background(
                        Circle().fill(
                            store.isVoiceHolding
                                ? LiquidTokens.Colors.accentAction
                                : LiquidTokens.Colors.cardElevated
                        )
                    )
                    .overlay(
                        Circle().strokeBorder(
                            store.isVoiceHolding
                                ? LiquidTokens.Colors.accentAction
                                : LiquidTokens.Colors.cardBorder,
                            lineWidth: 1
                        )
                    )
                    .gesture(
                        DragGesture(minimumDistance: 0)
                            .onChanged { _ in
                                if !store.isVoiceHolding {
                                    withAnimation(LiquidTokens.Motion.microTap) {
                                        store.isVoiceHolding = true
                                        store.activeInputMode = .voiceMutationHold
                                    }
                                    LiquidTokens.Haptics.medium()
                                }
                            }
                            .onEnded { _ in
                                if store.isVoiceHolding {
                                    withAnimation(LiquidTokens.Motion.microTap) {
                                        store.isVoiceHolding = false
                                        store.activeInputMode = .telegraphicText
                                    }
                                    LiquidTokens.Haptics.rigid()
                                    let transcript = store.ephemeralStack.isEmpty
                                        ? "déjeuner marais sous 16 euros"
                                        : "partager à parts égales"
                                    Task {
                                        await store.triggerVoiceMutation(transcript: transcript)
                                    }
                                }
                            }
                    )
                    .accessibilityLabel("Commande vocale. Maintenez appuyé pour parler.")
            }
            .padding(.horizontal, 12)
            .frame(height: LiquidTokens.Layout.omniBarHeight)
            .liquidCardSurface(cornerRadius: 30)
            .padding(.horizontal, 16)
        }
    }

    private func submitQuery() {
        let query = store.omniQueryText
        isTextFieldFocused = false
        Task {
            await store.submitTelegraphicIntent(query)
        }
    }
}
