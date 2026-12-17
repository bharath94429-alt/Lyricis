import Foundation

/// Clean-room MediaRemote client hosting `libneedle_mr_bridge.dylib` inside a single persistent
/// Apple-signed `/usr/bin/perl` helper (eliminates per-second process spawns & memory churn).
@MainActor
final class MediaRemoteService {
    static let shared = MediaRemoteService()

    private var timer: Timer?
    private var currentInterval: TimeInterval = 1.2
    private var isPolling = false
    private let worker = PersistentPerlWorker()

    private var bridgeDylibPath: String? {
        if let res = Bundle.main.path(forResource: "libneedle_mr_bridge", ofType: "dylib") {
            return res
        }
        let devPath = (Bundle.main.bundlePath as NSString)
            .deletingLastPathComponent + "/bridge/libneedle_mr_bridge.dylib"
        if FileManager.default.fileExists(atPath: devPath) {
            return devPath
        }
        return nil
    }

    func start() {
        stop()
        pollNow()
        rescheduleTimer(interval: 1.2)
    }

    func stop() {
        timer?.invalidate()
        timer = nil
        Task { await worker.shutdown() }
    }

    private func rescheduleTimer(interval: TimeInterval) {
        guard timer == nil || abs(currentInterval - interval) > 0.25 else { return }
        currentInterval = interval
        timer?.invalidate()
        timer = Timer.scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.pollNow()
            }
        }
    }

    func togglePlayPause() {
        runBridgeLine("CMD 2")
    }

    func nextTrack() {
        runBridgeLine("CMD 4")
    }

    func previousTrack() {
        runBridgeLine("CMD 5")
    }

    func seek(to seconds: Double) {
        let clamped = max(0.0, seconds)
        runBridgeLine(String(format: "SEEK %.3f", clamped))
    }

    private func runBridgeLine(_ cmdLine: String) {
        guard let dylib = bridgeDylibPath else { return }
        Task.detached(priority: .userInitiated) { [worker] in
            _ = await worker.send(line: cmdLine, dylib: dylib)
        }
        Task {
            try? await Task.sleep(nanoseconds: 160_000_000)
            pollNow()
        }
    }

    private func pollNow() {
        guard !isPolling else { return }
        isPolling = true
        let dylib = bridgeDylibPath
        Task.detached(priority: .utility) { [worker] in
            let jsonOut: String? = if let dylib {
                await worker.send(line: "POLL", dylib: dylib)
            } else {
                nil
            }
            await MainActor.run {
                self.isPolling = false
                if let jsonOut, let parsed = try? parseMediaremoteJson(jsonStr: jsonOut) {
                    NeedleAppState.shared.updateTrack(parsed)
                    self.rescheduleTimer(interval: parsed.isPlaying ? 1.15 : 2.35)
                } else {
                    if jsonOut != nil {
                        NeedleAppState.shared.updateTrack(nil)
                    }
                    self.rescheduleTimer(interval: 2.35)
                }
            }
        }
    }
}

private actor PersistentPerlWorker {
    private var proc: Process?
    private var stdinHandle: FileHandle?
    private var stdoutHandle: FileHandle?
    private var readBuffer = Data()

    func send(line: String, dylib: String) -> String? {
        ensureStarted(dylib: dylib)
        guard let stdinHandle, let stdoutHandle, let payload = (line + "\n").data(using: .utf8) else {
            return nil
        }
        do {
            try stdinHandle.write(contentsOf: payload)
        } catch {
            shutdown()
            return nil
        }

        // Read single newline-terminated JSON line
        while true {
            if let nl = readBuffer.firstIndex(of: 0x0A) {
                let lineData = readBuffer.subdata(in: 0..<nl)
                readBuffer.removeSubrange(0...nl)
                return String(data: lineData, encoding: .utf8)
            }
            let chunk = stdoutHandle.availableData
            if chunk.isEmpty {
                shutdown()
                return nil
            }
            readBuffer.append(chunk)
        }
    }

    func shutdown() {
        if let proc, proc.isRunning {
            proc.terminate()
        }
        try? stdinHandle?.close()
        try? stdoutHandle?.close()
        proc = nil
        stdinHandle = nil
        stdoutHandle = nil
        readBuffer.removeAll(keepingCapacity: false)
    }

    private func ensureStarted(dylib: String) {
        if let proc, proc.isRunning, stdinHandle != nil, stdoutHandle != nil {
            return
        }
        shutdown()

        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/perl")
        let script = """
        use DynaLoader;
        $| = 1;
        my $lib = DynaLoader::dl_load_file($ARGV[0]) or exit 1;
        my $sym = DynaLoader::dl_find_symbol($lib, "needle_mr_run_stdio_loop") or exit 1;
        DynaLoader::dl_install_xsub("main::mr_loop", $sym);
        mr_loop();
        """
        p.arguments = ["-e", script, dylib]
        let inPipe = Pipe()
        let outPipe = Pipe()
        p.standardInput = inPipe
        p.standardOutput = outPipe
        p.standardError = FileHandle.nullDevice
        do {
            try p.run()
            proc = p
            stdinHandle = inPipe.fileHandleForWriting
            stdoutHandle = outPipe.fileHandleForReading
        } catch {
            shutdown()
        }
    }
}
