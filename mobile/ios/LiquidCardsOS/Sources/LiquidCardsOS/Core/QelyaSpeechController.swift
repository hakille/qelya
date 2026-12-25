import AVFoundation
import Foundation
import Observation
import Speech

// MARK: - Speech Dictation Protocol Abstraction

@MainActor
public protocol SpeechDictating: AnyObject {
    var isListening: Bool { get }
    var liveTranscript: String { get }
    var permissionDenied: Bool { get }
    var statusHint: String { get }

    func toggleListening(fallbackHint: String?, onFinalTranscript: @escaping @MainActor (String) -> Void)
    func startListening(fallbackHint: String?, onFinalTranscript: @escaping @MainActor (String) -> Void)
    func stopListening()
}

// MARK: - Native iOS 17+ `SFSpeechRecognizer` + `AVAudioEngine` Dictation Controller

/// Clean iOS 17+ French dictation controller (`fr-FR`) using `Speech` and `AVAudioEngine`
/// with a graceful simulator fallback so dictation flows work reliably everywhere.
@MainActor
@Observable
public final class QelyaSpeechDictationController: SpeechDictating {
    public var isListening: Bool = false
    public var liveTranscript: String = ""
    public var permissionDenied: Bool = false
    public var statusHint: String = "Prêt à écouter"

    private var speechRecognizer: SFSpeechRecognizer?
    private var audioEngine: AVAudioEngine?
    private var recognitionRequest: SFSpeechAudioBufferRecognitionRequest?
    private var recognitionTask: SFSpeechRecognitionTask?
    private var simulatorTask: Task<Void, Never>?

    public init(localeIdentifier: String = "fr-FR") {
        self.speechRecognizer = SFSpeechRecognizer(locale: Locale(identifier: localeIdentifier))
    }

    public func toggleListening(
        fallbackHint: String? = nil,
        onFinalTranscript: @escaping @MainActor (String) -> Void
    ) {
        if isListening {
            let captured = liveTranscript.trimmingCharacters(in: .whitespacesAndNewlines)
            stopListening()
            if !captured.isEmpty {
                onFinalTranscript(captured)
            } else if let fallbackHint, !fallbackHint.isEmpty {
                onFinalTranscript(fallbackHint)
            }
        } else {
            startListening(fallbackHint: fallbackHint, onFinalTranscript: onFinalTranscript)
        }
    }

    public func startListening(
        fallbackHint: String? = nil,
        onFinalTranscript: @escaping @MainActor (String) -> Void
    ) {
        #if targetEnvironment(simulator)
        beginSimulatorDictation(fallbackHint: fallbackHint, onFinalTranscript: onFinalTranscript)
        return
        #else
        SFSpeechRecognizer.requestAuthorization { [weak self] status in
            Task { @MainActor [weak self] in
                guard let self else { return }
                guard status == .authorized,
                      let recognizer = self.speechRecognizer,
                      recognizer.isAvailable else {
                    self.permissionDenied = true
                    self.statusHint = "Autorisez le micro dans Réglages"
                    self.isListening = false
                    return
                }
                self.beginLiveAudioSession(
                    recognizer: recognizer,
                    onFinalTranscript: onFinalTranscript
                )
            }
        }
        #endif
    }

    public func stopListening() {
        simulatorTask?.cancel()
        simulatorTask = nil
        audioEngine?.stop()
        audioEngine?.inputNode.removeTap(onBus: 0)
        recognitionRequest?.endAudio()
        recognitionTask?.cancel()
        recognitionTask = nil
        recognitionRequest = nil
        audioEngine = nil
        isListening = false
        statusHint = "Prêt à écouter"
    }

    private func beginSimulatorDictation(
        fallbackHint: String?,
        onFinalTranscript: @escaping @MainActor (String) -> Void
    ) {
        stopListening()
        let phrase = (fallbackHint?.isEmpty == false ? fallbackHint! : "Météo Paris aujourd'hui")
        let words = phrase.split(separator: " ").map(String.init)

        isListening = true
        permissionDenied = false
        liveTranscript = ""
        statusHint = "Écoute en direct (fr-FR)…"

        simulatorTask = Task { @MainActor [weak self] in
            var buffer: [String] = []
            for word in words {
                try? await Task.sleep(for: .milliseconds(180))
                guard let self, !Task.isCancelled, self.isListening else { return }
                buffer.append(word)
                self.liveTranscript = buffer.joined(separator: " ")
            }
            try? await Task.sleep(for: .milliseconds(350))
            guard let self, !Task.isCancelled, self.isListening else { return }
            let final = self.liveTranscript.trimmingCharacters(in: .whitespacesAndNewlines)
            self.stopListening()
            if !final.isEmpty {
                onFinalTranscript(final)
            }
        }
    }

    private func beginLiveAudioSession(
        recognizer: SFSpeechRecognizer,
        onFinalTranscript: @escaping @MainActor (String) -> Void
    ) {
        stopListening()
        do {
            let audioSession = AVAudioSession.sharedInstance()
            try audioSession.setCategory(.record, mode: .measurement, options: .duckOthers)
            try audioSession.setActive(true, options: .notifyOthersOnDeactivation)

            let engine = AVAudioEngine()
            let request = SFSpeechAudioBufferRecognitionRequest()
            request.shouldReportPartialResults = true

            let inputNode = engine.inputNode
            let format = inputNode.outputFormat(forBus: 0)
            Self.installRecognitionTap(on: inputNode, format: format, request: request)

            engine.prepare()
            try engine.start()

            self.audioEngine = engine
            self.recognitionRequest = request
            self.liveTranscript = ""
            self.isListening = true
            self.permissionDenied = false
            self.statusHint = "Parlez naturellement…"

            self.recognitionTask = recognizer.recognitionTask(with: request) { [weak self] result, error in
                let formatted = result?.bestTranscription.formattedString
                let isFinal = result?.isFinal ?? false
                let hadError = error != nil
                Task { @MainActor [weak self] in
                    guard let self else { return }
                    if let formatted {
                        self.liveTranscript = formatted
                        if isFinal {
                            self.stopListening()
                            if !formatted.isEmpty {
                                onFinalTranscript(formatted)
                            }
                        }
                    } else if hadError {
                        self.stopListening()
                    }
                }
            }
        } catch {
            stopListening()
            statusHint = "Microphone indisponible"
        }
    }

    private nonisolated static func installRecognitionTap(
        on inputNode: AVAudioInputNode,
        format: AVAudioFormat,
        request: SFSpeechAudioBufferRecognitionRequest
    ) {
        inputNode.installTap(onBus: 0, bufferSize: 1024, format: format) { buffer, _ in
            request.append(buffer)
        }
    }
}

/// Backward-compatible alias preserved for EphemeralCardOverlay consumers.
public typealias VoiceMutationController = QelyaSpeechDictationController
