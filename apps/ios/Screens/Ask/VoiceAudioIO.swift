import AVFoundation
import Foundation

// Full-duplex native audio driver for Ask Voice Mode on iOS, iPadOS, and macOS:
// - Captures 16 kHz mono Float32 PCM in 512-sample (32 ms) frames (matching Silero VAD v5)
//   with hardware Acoustic Echo Cancellation (`voiceChat` mode on iOS, voice processing on macOS).
// - Streams 24 kHz mono Float32 PCM TTS buffers through `AVAudioPlayerNode` with atomic
//   generation-based instant flush for zero-latency barge-in.

/// Platform-agnostic full-duplex audio interface (mocked cleanly in `VoiceSessionControllerTests`).
protocol VoiceAudioIO: AnyObject, Sendable {
    func requestMicrophoneAccess() async -> Bool
    var lastStartError: String? { get }
    func startCapture(onFrame: @escaping @Sendable ([Float], Float) -> Void) -> Bool
    func stopCapture()
    func enqueuePlayback(samples: [Float], sampleRateHz: UInt32, generation: UInt64)
    func flushPlayback()
    func currentGeneration() -> UInt64
    @discardableResult func advanceGeneration() -> UInt64
    func release()
}

extension VoiceAudioIO {
    func requestMicrophoneAccess() async -> Bool { true }
    var lastStartError: String? { nil }
}

/// Fallback system speech synthesizer used only when Pocket TTS isn't downloaded yet.
protocol VoiceSystemTts: AnyObject, Sendable {
    func speak(_ text: String, speechRate: Float)
    func stop()
}

/// Apple `AVSpeechSynthesizer` local fallback (lazy so opening Ask never blocks the main thread loading voices).
final class AppleSystemTts: VoiceSystemTts, @unchecked Sendable {
    private let lock = NSLock()
    private var synth: AVSpeechSynthesizer?

    func speak(_ text: String, speechRate: Float) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let utterance = AVSpeechUtterance(string: trimmed)
        let base = AVSpeechUtteranceDefaultSpeechRate
        utterance.rate = min(max(base * speechRate, AVSpeechUtteranceMinimumSpeechRate), AVSpeechUtteranceMaximumSpeechRate)
        lock.lock()
        let instance = synth ?? {
            let s = AVSpeechSynthesizer()
            synth = s
            return s
        }()
        lock.unlock()
        instance.speak(utterance)
    }

    func stop() {
        lock.lock()
        let instance = synth
        lock.unlock()
        if let instance, instance.isSpeaking {
            instance.stopSpeaking(at: .immediate)
        }
    }
}

/// Live `AVAudioEngine` full-duplex capture & streaming playback driver with hardware AEC.
/// Audio objects are created lazily on first capture or playback so opening Ask incurs zero CoreAudio init cost.
final class AVVoiceAudioIO: VoiceAudioIO, @unchecked Sendable {
    static let captureSampleRate: Double = 16_000
    static let frameSamples: Int = 512

    private let lock = NSLock()
    private var _engine: AVAudioEngine?
    private var _playerNode: AVAudioPlayerNode?
    private var playerAttached = false
    private var playbackFormat: AVAudioFormat?
    private var capturing = false
    private var activeGeneration: UInt64 = 1
    private var pendingSamples: [Float] = []
    private var frameHandler: (@Sendable ([Float], Float) -> Void)?
    private var _lastStartError: String?

    var lastStartError: String? {
        lock.lock()
        defer { lock.unlock() }
        return _lastStartError
    }

    /// Recheck on return from Settings without displaying an access prompt.
    static var microphoneDenied: Bool {
        #if os(macOS)
        let status = AVCaptureDevice.authorizationStatus(for: .audio)
        return status == .denied || status == .restricted
        #elseif os(iOS)
        return AVAudioApplication.shared.recordPermission == .denied
        #else
        return true
        #endif
    }

    func requestMicrophoneAccess() async -> Bool {
        #if os(macOS)
        switch AVCaptureDevice.authorizationStatus(for: .audio) {
        case .authorized:
            return true
        case .notDetermined:
            return await AVCaptureDevice.requestAccess(for: .audio)
        case .denied, .restricted:
            return false
        @unknown default:
            return false
        }
        #elseif os(iOS)
        switch AVAudioApplication.shared.recordPermission {
        case .granted: return true
        case .denied: return false
        case .undetermined: return await AVAudioApplication.requestRecordPermission()
        @unknown default: return false
        }
        #else
        return false
        #endif
    }

    private func ensureEngineLocked() -> AVAudioEngine {
        if let existing = _engine { return existing }
        let created = AVAudioEngine()
        _engine = created
        return created
    }

    private func ensurePlayerObjectLocked() -> AVAudioPlayerNode {
        if let existing = _playerNode { return existing }
        let created = AVAudioPlayerNode()
        _playerNode = created
        return created
    }

    func currentGeneration() -> UInt64 {
        lock.lock()
        defer { lock.unlock() }
        return activeGeneration
    }

    @discardableResult
    func advanceGeneration() -> UInt64 {
        lock.lock()
        defer { lock.unlock() }
        activeGeneration &+= 1
        return activeGeneration
    }

    func startCapture(onFrame: @escaping @Sendable ([Float], Float) -> Void) -> Bool {
        lock.lock()
        frameHandler = onFrame
        if capturing, _engine?.isRunning == true {
            _lastStartError = nil
            lock.unlock()
            return true
        }
        lock.unlock()

        #if os(iOS)
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(
                .playAndRecord,
                mode: .voiceChat,
                options: [.defaultToSpeaker, .allowBluetoothHFP, .allowBluetoothA2DP]
            )
            try session.setPreferredSampleRate(Self.captureSampleRate)
            try session.setPreferredIOBufferDuration(0.02)
            try session.setActive(true)
        } catch {
            lock.lock()
            _lastStartError = error.localizedDescription
            lock.unlock()
            return false
        }
        #endif

        lock.lock()
        defer { lock.unlock() }

        #if os(macOS)
        // Prefer hardware Voice Processing AEC when the active mic supports it cleanly;
        // if the aggregate VoiceProcessingIO unit rejects the device/format (common with
        // Bluetooth headsets, multi-channel USB interfaces, or Studio Display mics), fall
        // back immediately to standard AVAudioEngine capture so listening always works.
        if startCaptureLocked(enableVoiceProcessing: true) {
            return true
        }
        resetEngineLocked()
        return startCaptureLocked(enableVoiceProcessing: false)
        #else
        return startCaptureLocked(enableVoiceProcessing: false)
        #endif
    }

    private func resetEngineLocked() {
        if let engine = _engine {
            engine.inputNode.removeTap(onBus: 0)
            if playerAttached {
                _playerNode?.stop()
            }
            if engine.isRunning {
                engine.stop()
            }
            engine.reset()
        }
        _engine = nil
        _playerNode = nil
        playerAttached = false
        playbackFormat = nil
        capturing = false
        pendingSamples.removeAll(keepingCapacity: false)
    }

    private func startCaptureLocked(enableVoiceProcessing: Bool) -> Bool {
        let engine = ensureEngineLocked()
        let input = engine.inputNode
        #if os(macOS)
        if enableVoiceProcessing {
            do {
                try input.setVoiceProcessingEnabled(true)
            } catch {
                _lastStartError = error.localizedDescription
                return false
            }
        }
        #endif

        ensurePlayerNodeLocked(sampleRateHz: 24_000)

        let hwFormat = input.outputFormat(forBus: 0)
        guard hwFormat.sampleRate > 0, hwFormat.channelCount > 0 else {
            _lastStartError = "No active microphone input format"
            return false
        }

        let hwRate = hwFormat.sampleRate
        pendingSamples.removeAll(keepingCapacity: true)
        input.removeTap(onBus: 0)
        // Passing `format: nil` asks AVAudioEngine to deliver buffers in the node's own live format,
        // avoiding format-mismatch crashes when macOS switches mic devices or enables VoiceProcessingIO.
        input.installTap(onBus: 0, bufferSize: 1024, format: nil) { [weak self] buffer, _ in
            guard let self else { return }
            let mono16k = Self.extractMono16k(from: buffer, fallbackSampleRate: hwRate)
            guard !mono16k.isEmpty else { return }

            var framesToEmit: [[Float]] = []
            var handler: (@Sendable ([Float], Float) -> Void)?
            self.lock.lock()
            handler = self.frameHandler
            self.pendingSamples.append(contentsOf: mono16k)
            while self.pendingSamples.count >= Self.frameSamples {
                let slice = Array(self.pendingSamples.prefix(Self.frameSamples))
                self.pendingSamples.removeFirst(Self.frameSamples)
                framesToEmit.append(slice)
            }
            self.lock.unlock()

            if let handler {
                for frame in framesToEmit {
                    handler(frame, Self.computeNormalizedRms(frame))
                }
            }
        }

        do {
            if !engine.isRunning {
                engine.prepare()
                try engine.start()
            }
            capturing = true
            _lastStartError = nil
            return true
        } catch {
            input.removeTap(onBus: 0)
            _lastStartError = error.localizedDescription
            return false
        }
    }

    /// Extracts mono Float32 samples from any channel layout (1..N channels, interleaved or planar,
    /// Float32 or Int16) and resamples cleanly to 16 kHz without fragile multi-channel AVAudioConverter layouts.
    static func extractMono16k(from buffer: AVAudioPCMBuffer, fallbackSampleRate: Double) -> [Float] {
        let frameCount = Int(buffer.frameLength)
        guard frameCount > 0 else { return [] }
        let srcRate = buffer.format.sampleRate > 0 ? buffer.format.sampleRate : fallbackSampleRate
        guard srcRate > 0 else { return [] }

        let chCount = max(1, Int(buffer.format.channelCount))
        var mono = [Float](repeating: 0, count: frameCount)
        if let floatData = buffer.floatChannelData {
            if buffer.format.isInterleaved && chCount > 1 {
                let ptr = floatData[0]
                for i in 0..<frameCount {
                    mono[i] = ptr[i * chCount]
                }
            } else {
                let ptr = floatData[0]
                for i in 0..<frameCount {
                    mono[i] = ptr[i]
                }
            }
        } else if let int16Data = buffer.int16ChannelData {
            let scale: Float = 1.0 / 32768.0
            let ptr = int16Data[0]
            if buffer.format.isInterleaved && chCount > 1 {
                for i in 0..<frameCount {
                    mono[i] = Float(ptr[i * chCount]) * scale
                }
            } else {
                for i in 0..<frameCount {
                    mono[i] = Float(ptr[i]) * scale
                }
            }
        } else {
            return []
        }

        if abs(srcRate - captureSampleRate) < 1.0 {
            return mono
        }

        let ratio = srcRate / captureSampleRate
        let outCount = max(1, Int(Double(frameCount) / ratio))
        var out = [Float](repeating: 0, count: outCount)
        let lastIdx = frameCount - 1
        for i in 0..<outCount {
            let srcPos = Double(i) * ratio
            let idx = Int(srcPos)
            if idx >= lastIdx {
                out[i] = mono[lastIdx]
            } else {
                let frac = Float(srcPos - Double(idx))
                out[i] = mono[idx] * (1.0 - frac) + mono[idx + 1] * frac
            }
        }
        return out
    }

    func stopCapture() {
        lock.lock()
        defer { lock.unlock() }
        guard capturing else { return }
        _engine?.inputNode.removeTap(onBus: 0)
        pendingSamples.removeAll(keepingCapacity: false)
        capturing = false
        if _playerNode?.isPlaying != true {
            _engine?.stop()
        }
    }

    func enqueuePlayback(samples: [Float], sampleRateHz: UInt32, generation: UInt64) {
        guard !samples.isEmpty else { return }
        lock.lock()
        guard generation == activeGeneration else {
            lock.unlock()
            return
        }
        let engine = ensureEngineLocked()
        let playerNode = ensurePlayerObjectLocked()
        ensurePlayerNodeLocked(sampleRateHz: sampleRateHz)
        guard let fmt = playbackFormat,
              let buf = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: AVAudioFrameCount(samples.count)),
              let dst = buf.floatChannelData?[0] else {
            lock.unlock()
            return
        }
        buf.frameLength = AVAudioFrameCount(samples.count)
        samples.withUnsafeBufferPointer { src in
            if let base = src.baseAddress {
                dst.update(from: base, count: samples.count)
            }
        }

        if !engine.isRunning {
            engine.prepare()
            try? engine.start()
        }
        if !playerNode.isPlaying {
            playerNode.play()
        }
        playerNode.scheduleBuffer(buf, completionHandler: nil)
        lock.unlock()
    }

    func flushPlayback() {
        lock.lock()
        activeGeneration &+= 1
        if playerAttached {
            _playerNode?.stop()
        }
        lock.unlock()
    }

    func release() {
        lock.lock()
        activeGeneration &+= 1
        if capturing {
            _engine?.inputNode.removeTap(onBus: 0)
            capturing = false
        }
        pendingSamples.removeAll(keepingCapacity: false)
        if playerAttached {
            _playerNode?.stop()
        }
        if let engine = _engine, engine.isRunning {
            engine.stop()
        }
        lock.unlock()
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
    }

    private func ensurePlayerNodeLocked(sampleRateHz: UInt32) {
        let rate = Double(sampleRateHz)
        if playerAttached, let fmt = playbackFormat, fmt.sampleRate == rate {
            return
        }
        guard let fmt = AVAudioFormat(
            commonFormat: .pcmFormatFloat32,
            sampleRate: rate,
            channels: 1,
            interleaved: false
        ) else { return }

        let engine = ensureEngineLocked()
        let playerNode = ensurePlayerObjectLocked()
        let wasRunning = engine.isRunning
        if wasRunning { engine.pause() }
        if !playerAttached {
            engine.attach(playerNode)
            playerAttached = true
        }
        engine.disconnectNodeOutput(playerNode)
        engine.connect(playerNode, to: engine.mainMixerNode, format: fmt)
        playbackFormat = fmt
        if wasRunning {
            try? engine.start()
        }
    }

    static func computeNormalizedRms(_ samples: [Float]) -> Float {
        guard !samples.isEmpty else { return 0 }
        var sumSq: Double = 0
        for s in samples {
            sumSq += Double(s) * Double(s)
        }
        let rms = Float(sqrt(sumSq / Double(samples.count)))
        return min(max(rms * 5.0, 0.0), 1.0)
    }
}
