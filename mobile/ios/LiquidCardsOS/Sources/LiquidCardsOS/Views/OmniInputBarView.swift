import SwiftUI
import UIKit

/// Layer C — Bottom Thumb Zone Omni-Input Bar (Qelya v0.5.0).
/// Three zero-friction consumer entry points + 1-tap quick-intent chips:
/// 1. 1-Tap Quick-Intent Chips (`Météo`, `Calcul`, `Savoir`, `Quiz`, `Routines`, `Historique`)
/// 2. Silent French Telegraphic Text (`"Dis Qelya… météo, calcul, savoir"`)
/// 3. L'Œil Camera Vision (tap to open live viewfinder sheet, or hold to scan instantly)
/// 4. Native French Speech Dictation (`QelyaSpeechDictationController` with simulator fallback)
public struct OmniInputBarView: View {
    private struct QuickChipSpec: Identifiable {
        let id: String
        let label: String
        let icon: String
        let accent: Color
        let badgeCount: Int
        let action: () -> Void
    }

    @Bindable var store: LiquidCoreStore
    @FocusState private var isTextFieldFocused: Bool
    @State private var speechController = QelyaSpeechDictationController()

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private var quickChips: [QuickChipSpec] {
        [
            QuickChipSpec(
                id: "meteo",
                label: "Météo",
                icon: "cloud.sun.fill",
                accent: LiquidTokens.Colors.accentCyan,
                badgeCount: 0
            ) {
                isTextFieldFocused = false
                Task { await store.submitTelegraphicIntent("météo paris") }
            },
            QuickChipSpec(
                id: "calcul",
                label: "Calcul",
                icon: "function",
                accent: LiquidTokens.Colors.accentFinance,
                badgeCount: 0
            ) {
                isTextFieldFocused = false
                Task { await store.submitTelegraphicIntent("250 EUR en USD") }
            },
            QuickChipSpec(
                id: "savoir",
                label: "Savoir",
                icon: "book.closed.fill",
                accent: LiquidTokens.Colors.accentAction,
                badgeCount: 0
            ) {
                isTextFieldFocused = false
                Task { await store.submitTelegraphicIntent("savoir Tokyo") }
            },
            QuickChipSpec(
                id: "quiz",
                label: "Quiz",
                icon: "sparkles",
                accent: LiquidTokens.Colors.accentAlert,
                badgeCount: store.quizStreak
            ) {
                isTextFieldFocused = false
                Task { await store.submitTelegraphicIntent("quiz tokyo") }
            },
            QuickChipSpec(
                id: "routines",
                label: "Routines",
                icon: "repeat",
                accent: LiquidTokens.Colors.accentFinance,
                badgeCount: 0
            ) {
                isTextFieldFocused = false
                store.openRoutinesCenter()
            },
            QuickChipSpec(
                id: "historique",
                label: "Historique",
                icon: "clock.arrow.circlepath",
                accent: LiquidTokens.Colors.accentAction,
                badgeCount: store.pinnedCardsCount
            ) {
                isTextFieldFocused = false
                store.showCardHistorySheet = true
            }
        ]
    }

    public var body: some View {
        VStack(spacing: 8) {
            // Active Multimodal Status Pill (Vision Hold or Live Speech Dictation)
            if store.isVisionHolding || speechController.isListening {
                HStack(spacing: 8) {
                    Circle()
                        .fill(
                            store.isVisionHolding
                                ? LiquidTokens.Colors.accentFinance
                                : LiquidTokens.Colors.accentAction
                        )
                        .frame(width: 8, height: 8)

                    Text(activeStatusText)
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .lineLimit(1)

                    Spacer()

                    if speechController.isListening {
                        Button {
                            LiquidTokens.Haptics.light()
                            speechController.stopListening()
                            store.isVoiceHolding = false
                            store.activeInputMode = .telegraphicText
                        } label: {
                            Image(systemName: "xmark.circle.fill")
                                .font(.system(size: 16))
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }
                        .buttonStyle(.plain)
                    }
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

            // 1-Tap Quick-Intent Chips (`Météo`, `Calcul`, `Savoir`, `Quiz`, `Routines`, `Historique`)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 7) {
                    ForEach(quickChips) { chip in
                        Button {
                            LiquidTokens.Haptics.light()
                            chip.action()
                        } label: {
                            HStack(spacing: 5) {
                                Image(systemName: chip.icon)
                                    .font(.system(size: 11, weight: .semibold))
                                    .foregroundStyle(chip.accent)
                                Text(chip.label)
                                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                if chip.badgeCount > 0 {
                                    Text("\(chip.badgeCount)")
                                        .font(.system(size: 9, weight: .bold).monospacedDigit())
                                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 1)
                                        .background(Capsule().fill(chip.accent))
                                }
                            }
                            .padding(.horizontal, 11)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(LiquidTokens.Colors.cardSurface.opacity(0.94)))
                            .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 16)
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

                // Silent Telegraphic Text Field with Concise Non-Truncating Placeholder
                HStack(spacing: 6) {
                    TextField(
                        "",
                        text: $store.omniQueryText,
                        prompt: Text("Dis Qelya… météo, calcul, savoir")
                            .font(.system(size: 13.5, weight: .regular))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    )
                    .font(.system(size: 13.5, weight: .regular))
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

                // French Speech Dictation Trigger (`SFSpeechRecognizer` + `AVAudioEngine`)
                Button {
                    LiquidTokens.Haptics.medium()
                    isTextFieldFocused = false
                    let fallback = store.ephemeralStack.isEmpty
                        ? "Météo Paris aujourd'hui"
                        : "Partager à parts égales"
                    speechController.toggleListening(fallbackHint: fallback) { transcript in
                        store.isVoiceHolding = false
                        store.activeInputMode = .telegraphicText
                        Task {
                            if store.ephemeralStack.isEmpty {
                                await store.submitTelegraphicIntent(transcript)
                            } else {
                                await store.triggerVoiceMutation(transcript: transcript)
                            }
                        }
                    }
                    withAnimation(LiquidTokens.Motion.microTap) {
                        store.isVoiceHolding = speechController.isListening
                        store.activeInputMode = speechController.isListening ? .voiceMutationHold : .telegraphicText
                    }
                } label: {
                    Image(systemName: speechController.isListening ? "waveform.circle.fill" : "mic.fill")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(
                            speechController.isListening
                                ? LiquidTokens.Colors.canvasBackground
                                : LiquidTokens.Colors.accentAction
                        )
                        .frame(width: 42, height: 42)
                        .background(
                            Circle().fill(
                                speechController.isListening
                                    ? LiquidTokens.Colors.accentAction
                                    : LiquidTokens.Colors.cardElevated
                            )
                        )
                        .overlay(
                            Circle().strokeBorder(
                                speechController.isListening
                                    ? LiquidTokens.Colors.accentAction
                                    : LiquidTokens.Colors.cardBorder,
                                lineWidth: 1
                            )
                        )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Dictée vocale française. Touchez pour parler à Qelya.")
            }
            .padding(.horizontal, 12)
            .frame(height: LiquidTokens.Layout.omniBarHeight)
            .liquidCardSurface(cornerRadius: 30)
            .padding(.horizontal, 16)
        }
        .onDisappear {
            speechController.stopListening()
        }
    }

    private var activeStatusText: String {
        if store.isVisionHolding {
            return "L'Œil actif — relâchez pour analyser"
        }
        if !speechController.liveTranscript.isEmpty {
            return "« \(speechController.liveTranscript) »"
        }
        return speechController.statusHint
    }

    private func submitQuery() {
        let query = store.omniQueryText
        isTextFieldFocused = false
        Task {
            await store.submitTelegraphicIntent(query)
        }
    }
}
