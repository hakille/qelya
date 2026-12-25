import SwiftUI
import UIKit

/// Zero-Chrome Floating Bottom Input Dock (Qelya v0.7.0).
/// Strictly minimal — ZERO suggestion chips above the bar:
/// `[L'Œil]` · `"Dis Qelya…"` · `[Mic / ↑]`
public struct OmniInputBarView: View {
    @Bindable var store: LiquidCoreStore
    @Bindable var speechController: QelyaSpeechDictationController
    @FocusState private var isTextFieldFocused: Bool

    public init(
        store: LiquidCoreStore,
        speechController: QelyaSpeechDictationController = QelyaSpeechDictationController()
    ) {
        self.store = store
        self.speechController = speechController
    }

    private var hasDraftText: Bool {
        !store.omniQueryText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    public var body: some View {
        VStack(spacing: 10) {
            // Whisper-quiet active multimodal status pill ONLY during active Vision hold or live Speech capture
            if store.isVisionHolding || speechController.isListening {
                HStack(spacing: 8) {
                    Circle()
                        .fill(
                            store.isVisionHolding
                                ? LiquidTokens.Colors.accentFinance
                                : LiquidTokens.Colors.accentAction
                        )
                        .frame(width: 7, height: 7)

                    Text(activeStatusText)
                        .font(LiquidTokens.Typography.caption.weight(.medium))
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .lineLimit(1)

                    Spacer(minLength: 8)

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
                        .accessibilityLabel("Arrêter l'écoute")
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .liquidCardSurface(
                    cornerRadius: 16,
                    borderColor: store.isVisionHolding
                        ? LiquidTokens.Colors.accentFinance.opacity(0.6)
                        : LiquidTokens.Colors.accentAction.opacity(0.6)
                )
                .padding(.horizontal, 20)
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }

            // Floating Dock Capsule: [L'Œil] · "Dis Qelya…" · [Mic / ↑]
            HStack(spacing: 10) {
                // Left: L'Œil Camera Vision Trigger (Tap for Viewfinder, Long-Press for Instant Scan)
                Button {
                    LiquidTokens.Haptics.light()
                    isTextFieldFocused = false
                    store.showVisionViewfinderSheet = true
                } label: {
                    Image(systemName: "viewfinder")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(
                            store.isVisionHolding
                                ? LiquidTokens.Colors.canvasBackground
                                : LiquidTokens.Colors.accentFinance
                        )
                        .frame(width: 40, height: 40)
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

                // Center: Pure Intent Text Field ("Dis Qelya…")
                TextField(
                    "",
                    text: $store.omniQueryText,
                    prompt: Text("Dis Qelya…")
                        .font(.system(size: 15, weight: .regular))
                        .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.85))
                )
                .font(.system(size: 15, weight: .regular))
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                .tint(LiquidTokens.Colors.accentAction)
                .focused($isTextFieldFocused)
                .submitLabel(.send)
                .autocorrectionDisabled()
                .onSubmit {
                    submitQuery()
                }
                .padding(.horizontal, 4)

                // Right: Morphing [↑] Send or [Mic] Voice Trigger
                if hasDraftText {
                    Button {
                        submitQuery()
                    } label: {
                        Image(systemName: "arrow.up")
                            .font(.system(size: 16, weight: .bold))
                            .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                            .frame(width: 40, height: 40)
                            .background(Circle().fill(LiquidTokens.Colors.accentAction))
                    }
                    .buttonStyle(.plain)
                    .transition(.scale(scale: 0.85).combined(with: .opacity))
                    .accessibilityLabel("Envoyer votre demande à Qelya")
                } else {
                    Button {
                        toggleVoiceInput()
                    } label: {
                        Image(systemName: speechController.isListening ? "waveform" : "mic.fill")
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(
                                speechController.isListening
                                    ? LiquidTokens.Colors.canvasBackground
                                    : LiquidTokens.Colors.accentAction
                            )
                            .frame(width: 40, height: 40)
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
                    .transition(.scale(scale: 0.85).combined(with: .opacity))
                    .accessibilityLabel("Dictée vocale française. Touchez pour parler à Qelya.")
                }
            }
            .padding(.horizontal, 10)
            .frame(height: LiquidTokens.Layout.omniBarHeight)
            .background(
                Capsule().fill(LiquidTokens.Colors.cardSurface.opacity(0.94))
            )
            .overlay(
                Capsule().strokeBorder(
                    isTextFieldFocused || speechController.isListening
                        ? LiquidTokens.Colors.accentAction.opacity(0.65)
                        : LiquidTokens.Colors.cardBorder,
                    lineWidth: LiquidTokens.Layout.borderWidth
                )
            )
            .shadow(color: Color.black.opacity(0.45), radius: 20, x: 0, y: 10)
            .padding(.horizontal, 20)
            .animation(LiquidTokens.Motion.microTap, value: hasDraftText)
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

    private func toggleVoiceInput() {
        LiquidTokens.Haptics.medium()
        isTextFieldFocused = false
        let fallback: String
        if case .generated = store.activeSurface {
            fallback = "Partager à parts égales"
        } else {
            fallback = "Météo Paris aujourd'hui"
        }
        speechController.toggleListening(fallbackHint: fallback) { transcript in
            store.isVoiceHolding = false
            store.activeInputMode = .telegraphicText
            Task {
                if case .generated = store.activeSurface {
                    await store.triggerVoiceMutation(transcript: transcript)
                } else {
                    await store.submitIntent(transcript)
                }
            }
        }
        withAnimation(LiquidTokens.Motion.microTap) {
            store.isVoiceHolding = speechController.isListening
            store.activeInputMode = speechController.isListening ? .voiceMutationHold : .telegraphicText
        }
    }

    private func submitQuery() {
        let query = store.omniQueryText
        isTextFieldFocused = false
        Task {
            await store.submitIntent(query)
        }
    }
}
