import AudioToolbox
import CoreAudio
import Foundation

/// Captures system audio via macOS 14.2+ CoreAudio Process Tap and feeds samples to Rust `BeatAnalyzer`.
@MainActor
final class BeatAudioTapService {
    static let shared = BeatAudioTapService()

    private var tapID: AudioObjectID = kAudioObjectUnknown
    private var aggregateDeviceID: AudioObjectID = kAudioObjectUnknown
    private var ioProcID: AudioDeviceIOProcID?
    private var isRunning = false

    func startIfEnabled() {
        let s = NeedleAppState.shared.settings
        // Zero audio-tap CPU or microphone permission when beat sync is disabled
        let shouldRun = s.beatGlow && s.glowSyncToMusic
        if shouldRun && !isRunning {
            start()
        } else if !shouldRun && isRunning {
            stop()
        }
    }

    func start() {
        guard !isRunning else { return }
        if #available(macOS 14.2, *) {
            startCoreAudioTap()
        }
    }

    func stop() {
        isRunning = false
        if let ioProcID, aggregateDeviceID != kAudioObjectUnknown {
            AudioDeviceStop(aggregateDeviceID, ioProcID)
            AudioDeviceDestroyIOProcID(aggregateDeviceID, ioProcID)
        }
        ioProcID = nil
        if aggregateDeviceID != kAudioObjectUnknown {
            AudioHardwareDestroyAggregateDevice(aggregateDeviceID)
            aggregateDeviceID = kAudioObjectUnknown
        }
        if tapID != kAudioObjectUnknown {
            if #available(macOS 14.2, *) {
                AudioHardwareDestroyProcessTap(tapID)
            }
            tapID = kAudioObjectUnknown
        }
    }

    @available(macOS 14.2, *)
    private func startCoreAudioTap() {
        let tapDesc = CATapDescription(stereoGlobalTapButExcludeProcesses: [])
        tapDesc.name = "NeedleBeatTap"
        tapDesc.isPrivate = true
        tapDesc.muteBehavior = .unmuted

        var newTapID: AudioObjectID = kAudioObjectUnknown
        let tapStatus = AudioHardwareCreateProcessTap(tapDesc, &newTapID)
        guard tapStatus == noErr, newTapID != kAudioObjectUnknown else {
            return
        }
        tapID = newTapID

        var tapUIDString: CFString = "" as CFString
        var propSize = UInt32(MemoryLayout<CFString>.size)
        var uidAddr = AudioObjectPropertyAddress(
            mSelector: kAudioTapPropertyUID,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        let uidStatus = withUnsafeMutablePointer(to: &tapUIDString) { ptr in
            AudioObjectGetPropertyData(newTapID, &uidAddr, 0, nil, &propSize, ptr)
        }
        guard uidStatus == noErr else {
            stop()
            return
        }

        let aggDesc: [String: Any] = [
            kAudioAggregateDeviceNameKey: "NeedleBeatAggregate",
            kAudioAggregateDeviceUIDKey: "app.needle.rust.tap.\(UUID().uuidString)",
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceTapListKey: [
                [
                    kAudioSubTapUIDKey: tapUIDString as String,
                    kAudioSubTapDriftCompensationKey: true,
                ]
            ],
        ]

        var newAggID: AudioObjectID = kAudioObjectUnknown
        let aggStatus = AudioHardwareCreateAggregateDevice(aggDesc as CFDictionary, &newAggID)
        guard aggStatus == noErr, newAggID != kAudioObjectUnknown else {
            stop()
            return
        }
        aggregateDeviceID = newAggID

        var procID: AudioDeviceIOProcID?
        let status = AudioDeviceCreateIOProcIDWithBlock(&procID, newAggID, DispatchQueue.global(qos: .userInteractive)) {
            _, inInputData, _, _, _ in
            let bufList = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: inInputData))
            guard let first = bufList.first, let rawData = first.mData, first.mDataByteSize > 0 else { return }
            let count = Int(first.mDataByteSize) / MemoryLayout<Float>.size
            let channels = max(Int(first.mNumberChannels), 1)
            let floatPtr = rawData.bindMemory(to: Float.self, capacity: count)
            var mono = [Float]()
            mono.reserveCapacity(count / channels)
            for idx in stride(from: 0, to: count, by: channels) {
                mono.append(floatPtr[idx])
            }
            Task { @MainActor in
                NeedleAppState.shared.audioLevels = NeedleAppState.shared.engine.pushAudioSamples(
                    monoSamples: mono,
                    sampleRate: 48_000
                )
                BeatGlowWindowController.shared.relayout()
            }
        }
        guard status == noErr, let procID else {
            stop()
            return
        }
        ioProcID = procID
        AudioDeviceStart(newAggID, procID)
        isRunning = true
    }
}
