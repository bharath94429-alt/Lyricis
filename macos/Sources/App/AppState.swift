import AppKit
import Combine
import Foundation
import IOKit.pwr_mgt
import ServiceManagement
import SwiftUI
import UniformTypeIdentifiers

/// Isolated elapsed-seconds publisher used ONLY by open scrub sliders to avoid rebuilding fullscreen views on every tick.
@MainActor
final class PlaybackProgressStore: ObservableObject {
    static let shared = PlaybackProgressStore()
    @Published var elapsedSecs: Double = 0
}

/// Central ObservableObject bridging `NeedleEngine` (Rust) with Music Lyrics macOS UI & services.
@MainActor
final class NeedleAppState: ObservableObject {
    static let shared = NeedleAppState()

    @Published var settings: NeedleSettings
    @Published var islandState: IslandStateSnapshot
    @Published var currentTrack: TrackSnapshot?
    var liveElapsedSecs: Double = 0
    @Published var artworkImage: NSImage?
    @Published var palette: ColorPalette
    @Published var likedTracks: Set<String> = []

    // Lyrics & Contextual Emoji/FX state
    @Published var lyricsDoc: LyricsDocument?
    @Published var lineFxMap: [Int: LyricLineFx] = [:]
    @Published var flyChunks: [FlyWordChunk] = []
    @Published var lyricFrame: LyricPlaybackFrame = LyricPlaybackFrame(
        activeLineIndex: nil,
        lineProgress: 0,
        activeWords: [],
        isInstrumentalBreak: false
    )
    @Published var lyricsLoading: Bool = false

    // Crossfade & Low-CPU Idle Transition State (computed in Rust)
    @Published var crossfadePlan: WallpaperCrossfadePlan

    // Optional Beat-Sync Audio Levels & Lock Screen State
    @Published var audioLevels: AudioLevels = AudioLevels(
        bass: 0,
        mid: 0,
        treble: 0,
        overall: 0,
        beatStrength: 0,
        beatCount: 0,
        isSilent: true
    )
    @Published var isScreenLocked: Bool = false
    @Published var previewingLockScreen: Bool = false
    @Published var launchAtLoginStatusText: String = "Off"

    let engine: NeedleEngine
    private let settingsURL: URL
    private let likesURL: URL
    private var tickTimer: Timer?
    private var currentTickInterval: TimeInterval = 0.25
    private var lastTrackKey: String = ""
    private var lastTickDate = Date()
    private var transitionDate = Date().addingTimeInterval(-10)
    private var wasPlaying = false
    private var trackArtworkImage: NSImage?
    private var customCoverImage: NSImage?
    @Published var applicationsInstallStatus: String = ""
    private var keepAwakeAssertion: IOPMAssertionID = 0
    private var hasKeepAwakeAssertion = false

    private init() {
        let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        let dir = appSupport.appendingPathComponent("MusicLyricsRust", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        settingsURL = dir.appendingPathComponent("settings.json")
        likesURL = dir.appendingPathComponent("liked_tracks.json")

        let loadedSettings: NeedleSettings
        if let raw = try? String(contentsOf: settingsURL, encoding: .utf8),
           let parsed = try? parseSettingsJson(jsonStr: raw)
        {
            loadedSettings = parsed
        } else {
            loadedSettings = defaultSettings()
        }
        self.settings = loadedSettings
        self.engine = NeedleEngine(initialSettings: loadedSettings)
        self.islandState = engine.islandSnapshot()
        self.palette = extractPaletteFromRgb(rgbSamples: [])
        self.crossfadePlan = computeWallpaperCrossfade(
            settings: loadedSettings,
            isPlaying: false,
            hasLyrics: false,
            secondsSinceTransition: 10.0
        )

        if let rawLikes = try? Data(contentsOf: likesURL),
           let decoded = try? JSONDecoder().decode([String].self, from: rawLikes)
        {
            self.likedTracks = Set(decoded)
        }

        updateKeepAwake()
        reloadCustomCoverFromDisk()
        syncLaunchAtLoginFromSystem()
        adjustTickInterval(0.25)
        LyricsFontLibrary.shared.registerBundledFonts()
    }

    func syncLaunchAtLoginFromSystem() {
        let status = SMAppService.mainApp.status
        switch status {
        case .enabled:
            settings.launchAtLogin = true
            launchAtLoginStatusText = "Enabled at Login"
        case .requiresApproval:
            settings.launchAtLogin = true
            launchAtLoginStatusText = "Needs Approval in System Settings -> Login Items"
        case .notRegistered:
            settings.launchAtLogin = false
            launchAtLoginStatusText = "Off"
        case .notFound:
            settings.launchAtLogin = false
            launchAtLoginStatusText = "Move Music Lyrics to Applications to enable"
        @unknown default:
            launchAtLoginStatusText = "Unknown"
        }
    }

    func setLaunchAtLogin(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
        } catch {
            // macOS may require user approval in System Settings -> Login Items
        }
        syncLaunchAtLoginFromSystem()
        saveSettings()
        if enabled && SMAppService.mainApp.status == .requiresApproval {
            SMAppService.openSystemSettingsLoginItems()
        }
    }

    func promptLaunchAtLoginIfNeeded() {
        guard !settings.askedLaunchAtLogin else { return }
        guard ProcessInfo.processInfo.environment["MUSIC_LYRICS_NO_PROMPTS"] != "1" else { return }

        settings.askedLaunchAtLogin = true
        saveSettings()

        DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { [weak self] in
            guard let self else { return }
            NSApp.activate(ignoringOtherApps: true)
            let alert = NSAlert()
            alert.messageText = "Start Music Lyrics at Login?"
            alert.informativeText = "Allow Music Lyrics to launch automatically when you log in so Desktop Wallpaper Lyrics, Ambient Light, ytm-rs sync, and Lock Screen visuals are ready immediately."
            alert.alertStyle = .informational
            alert.addButton(withTitle: "Allow Start at Login")
            alert.addButton(withTitle: "Not Now")
            if alert.runModal() == .alertFirstButtonReturn {
                self.setLaunchAtLogin(true)
            }
        }
    }

    func applyDockVisibility() {
        let desired: NSApplication.ActivationPolicy = settings.showInDock ? .regular : .accessory
        if NSApp.activationPolicy() != desired {
            NSApp.setActivationPolicy(desired)
        }
        if settings.showInDock {
            NSApp.applicationIconImage = NSImage(named: "Needle") ?? NSApp.applicationIconImage
        }
        StatusBarController.shared.setVisible(settings.showMenuBarIcon)
    }

    func saveSettings() {
        islandState = engine.updateSettings(settings: settings)
        if let encoded = try? serializeSettingsJson(settings: settings) {
            try? encoded.write(to: settingsURL, atomically: true, encoding: .utf8)
        }
        applyDockVisibility()
        refreshEffectiveArtwork()
        rebuildLineFxCache()
        recomputeCrossfade(resetTransitionIfChanged: false)
        updateKeepAwake()
        DesktopLyricsController.shared.syncWithState()
        BeatAudioTapService.shared.startIfEnabled()
        BeatGlowWindowController.shared.relayout()
        NotchPanelController.shared.relayout()
    }

    func reloadCustomCoverFromDisk() {
        let path = settings.customCoverPath.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !path.isEmpty, FileManager.default.fileExists(atPath: path),
              let raw = NSImage(contentsOfFile: path)
        else {
            customCoverImage = nil
            refreshEffectiveArtwork()
            return
        }
        customCoverImage = Self.downsampleArtwork(raw, maxDim: 1024)
        refreshEffectiveArtwork()
    }

    func refreshEffectiveArtwork() {
        let wantsCustom = settings.customCoverEnabled && customCoverImage != nil
        let useCustom = wantsCustom && (!settings.customCoverOnlyWhenMissing || trackArtworkImage == nil)
        let resolved = useCustom ? customCoverImage : trackArtworkImage
        if artworkImage !== resolved {
            artworkImage = resolved
            if let resolved {
                updatePalette(from: resolved)
            } else {
                palette = extractPaletteFromRgb(rgbSamples: [])
            }
        }
    }

    func chooseCustomCoverImage() {
        let panel = NSOpenPanel()
        panel.title = "Choose Picture Instead of Album Cover"
        panel.message = "Select any image (PNG, JPG, HEIC, WebP) to replace album artwork across Cover BG, Lock Screen, Island, and Desktop."
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.allowedContentTypes = [.image, .png, .jpeg, .heic, .tiff]
        NSApp.activate(ignoringOtherApps: true)
        if panel.runModal() == .OK, let url = panel.url {
            settings.customCoverPath = url.path
            settings.customCoverEnabled = true
            reloadCustomCoverFromDisk()
            saveSettings()
        }
    }

    func clearCustomCoverImage() {
        settings.customCoverEnabled = false
        settings.customCoverPath = ""
        customCoverImage = nil
        refreshEffectiveArtwork()
        saveSettings()
    }

    func installToApplicationsFolder() {
        let src = Bundle.main.bundleURL
        let dst = URL(fileURLWithPath: "/Applications/Music Lyrics.app", isDirectory: true)
        let fm = FileManager.default
        if src.standardizedFileURL == dst.standardizedFileURL {
            applicationsInstallStatus = "Already running from /Applications — right-click Dock icon -> Options -> Keep in Dock."
            return
        }
        do {
            if fm.fileExists(atPath: dst.path) {
                try fm.removeItem(at: dst)
            }
            try fm.copyItem(at: src, to: dst)
            applicationsInstallStatus = "Installed to /Applications/Music Lyrics.app! Right-click its Dock icon -> Options -> Keep in Dock."
        } catch {
            applicationsInstallStatus = "Could not copy automatically (\(error.localizedDescription)). Drag from MusicLyrics-Rust.dmg to /Applications."
        }
    }

    func resetAllSettingsToDefaults() {
        let keepPath = settings.liveWallpaperPath
        settings = defaultSettings()
        settings.liveWallpaperPath = keepPath
        customCoverImage = nil
        refreshEffectiveArtwork()
        saveSettings()
    }

    func chooseLiveWallpaperVideo() {
        let panel = NSOpenPanel()
        panel.title = "Choose Live Wallpaper Video"
        panel.message = "Select an MP4, MOV, or M4V video for hardware-accelerated desktop wallpaper."
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.allowedContentTypes = [
            .mpeg4Movie,
            .quickTimeMovie,
            .movie,
        ]
        NSApp.activate(ignoringOtherApps: true)
        if panel.runModal() == .OK, let url = panel.url {
            settings.liveWallpaperPath = url.path
            settings.liveWallpaperEnabled = true
            transitionDate = Date().addingTimeInterval(-10)
            saveSettings()
        }
    }

    func clearLiveWallpaperVideo() {
        settings.liveWallpaperPath = ""
        transitionDate = Date().addingTimeInterval(-10)
        saveSettings()
    }

    func toggleLikeCurrentTrack() {
        guard let key = currentTrack?.trackKey, !key.isEmpty else { return }
        if likedTracks.contains(key) {
            likedTracks.remove(key)
        } else {
            likedTracks.insert(key)
        }
        if let data = try? JSONEncoder().encode(Array(likedTracks).sorted()) {
            try? data.write(to: likesURL, options: .atomic)
        }
    }

    func sendIslandEvent(_ event: IslandEvent) {
        islandState = engine.applyIslandEvent(event: event)
    }

    func updateTrack(_ track: TrackSnapshot?) {
        let oldKey = lastTrackKey
        var cleanTrack = track
        let b64Art = cleanTrack?.artworkBase64
        // Release raw Base64 payload from kept TrackSnapshot immediately to save RAM
        cleanTrack?.artworkBase64 = nil
        currentTrack = cleanTrack
        let isPlaying = cleanTrack?.isPlaying ?? false
        sendIslandEvent(.playbackStateChanged(isPlaying: isPlaying))

        if isPlaying != wasPlaying {
            wasPlaying = isPlaying
            transitionDate = Date()
        }

        guard let track = cleanTrack else {
            lastTrackKey = ""
            liveElapsedSecs = 0
            PlaybackProgressStore.shared.elapsedSecs = 0
            trackArtworkImage = nil
            refreshEffectiveArtwork()
            lyricsDoc = nil
            lineFxMap = [:]
            flyChunks = []
            FlyGlyphAtlas.shared.trimForTrackChange()
            lyricFrame = LyricPlaybackFrame(activeLineIndex: nil, lineProgress: 0, activeWords: [], isInstrumentalBreak: false)
            recomputeCrossfade(resetTransitionIfChanged: false)
            DesktopLyricsController.shared.syncWithState()
            BeatGlowWindowController.shared.relayout()
            return
        }

        let now = Date().timeIntervalSince1970
        liveElapsedSecs = extrapolateElapsed(
            elapsedSecs: track.elapsedSecs,
            playbackRate: track.playbackRate,
            anchorUnixSecs: track.timestampUnixSecs,
            nowUnixSecs: now,
            durationSecs: track.durationSecs
        )
        PlaybackProgressStore.shared.elapsedSecs = liveElapsedSecs

        if let b64 = b64Art, let data = Data(base64Encoded: b64), let rawImg = NSImage(data: data) {
            let scaled = Self.downsampleArtwork(rawImg, maxDim: 1024)
            trackArtworkImage = scaled
            refreshEffectiveArtwork()
        } else if track.trackKey != oldKey {
            trackArtworkImage = nil
            refreshEffectiveArtwork()
            Task { await fetchFallbackArtwork(for: track) }
        }

        if track.trackKey != oldKey {
            lastTrackKey = track.trackKey
            FlyGlyphAtlas.shared.trimForTrackChange()
            FlyMotionTelemetry.shared.rushFactor = 0.0
            sendIslandEvent(.trackChanged)
            Task { await LyricsService.shared.loadLyrics(for: track, appState: self) }
        } else if let doc = lyricsDoc, doc.isSynced {
            let nextFrame = computeLyricFrame(doc: doc, positionSecs: liveElapsedSecs + settings.lyricsOffsetSecs)
            if nextFrame != lyricFrame {
                lyricFrame = nextFrame
            }
        }

        recomputeCrossfade(resetTransitionIfChanged: false)
        DesktopLyricsController.shared.syncWithState()
        BeatGlowWindowController.shared.relayout()
        refreshTickRate()
    }

    func rebuildLineFxCache() {
        guard let doc = lyricsDoc, !doc.lines.isEmpty else {
            lineFxMap = [:]
            flyChunks = []
            return
        }
        let intensity: EmojiIntensity = settings.lyricsEmojiMix ? settings.lyricsEmojiIntensity : .off
        var map: [Int: LyricLineFx] = [:]
        map.reserveCapacity(doc.lines.count)
        for (idx, line) in doc.lines.enumerated() where !line.isInstrumental && !line.text.isEmpty {
            map[idx] = analyzeLyricLineFx(text: line.text, intensity: intensity)
        }
        lineFxMap = map
        flyChunks = buildFlyChunks(doc: doc, emojiMix: settings.lyricsEmojiMix, intensity: settings.lyricsEmojiIntensity)
    }

    /// Lock-free continuous playback cursor for buttery 60/120fps Fly-Through frames without `@Published` churn.
    func continuousPositionSecs(at date: Date) -> Double {
        guard let track = currentTrack else { return 0 }
        let base: Double
        if track.isPlaying {
            base = extrapolateElapsed(
                elapsedSecs: track.elapsedSecs,
                playbackRate: track.playbackRate,
                anchorUnixSecs: track.timestampUnixSecs,
                nowUnixSecs: date.timeIntervalSince1970,
                durationSecs: track.durationSecs
            )
        } else {
            base = liveElapsedSecs
        }
        return base + settings.lyricsOffsetSecs
    }

    func recomputeCrossfade(resetTransitionIfChanged: Bool) {
        if resetTransitionIfChanged {
            transitionDate = Date()
        }
        let isPlaying = currentTrack?.isPlaying ?? false
        let hasLyrics = !(lyricsDoc?.lines.isEmpty ?? true)
        let elapsed = max(0, Date().timeIntervalSince(transitionDate))
        let nextPlan = computeWallpaperCrossfade(
            settings: settings,
            isPlaying: isPlaying,
            hasLyrics: hasLyrics,
            secondsSinceTransition: elapsed
        )
        if nextPlan != crossfadePlan {
            crossfadePlan = nextPlan
            DesktopLyricsController.shared.syncWithState()
            BeatGlowWindowController.shared.relayout()
        }
    }

    private func adjustTickInterval(_ interval: TimeInterval) {
        guard tickTimer == nil || abs(currentTickInterval - interval) > 0.02 else { return }
        currentTickInterval = interval
        tickTimer?.invalidate()
        lastTickDate = Date()
        tickTimer = Timer.scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.onTick()
            }
        }
    }

    private func refreshTickRate() {
        let nowDate = Date()
        let isFading = nowDate.timeIntervalSince(transitionDate) <= settings.liveWallpaperFadeSecs + 0.15
        let isHovering = islandState.isHovering
        let isPlaying = currentTrack?.isPlaying == true
        let desired: TimeInterval
        if isFading || isHovering {
            desired = 0.033
        } else if isPlaying {
            desired = (lyricsDoc?.isWordSynced == true) ? 0.08 : 0.16
        } else {
            desired = 0.50
        }
        adjustTickInterval(desired)
    }

    private func onTick() {
        let nowDate = Date()
        let dt = min(max(nowDate.timeIntervalSince(lastTickDate), 0.01), 0.5)
        lastTickDate = nowDate

        let prevMode = islandState.mode
        let nextIsland = engine.applyIslandEvent(event: .tick(dtSecs: dt))
        if nextIsland != islandState {
            islandState = nextIsland
        }
        if prevMode != nextIsland.mode {
            NotchPanelController.shared.relayout()
        }

        // Advance crossfade envelope only while a playback transition is actively fading
        if nowDate.timeIntervalSince(transitionDate) <= settings.liveWallpaperFadeSecs + 0.15 {
            recomputeCrossfade(resetTransitionIfChanged: false)
        }

        if let track = currentTrack, track.isPlaying {
            let nowUnix = nowDate.timeIntervalSince1970
            let nextElapsed = extrapolateElapsed(
                elapsedSecs: track.elapsedSecs,
                playbackRate: track.playbackRate,
                anchorUnixSecs: track.timestampUnixSecs,
                nowUnixSecs: nowUnix,
                durationSecs: track.durationSecs
            )
            liveElapsedSecs = nextElapsed
            if islandState.mode == .expanded || isScreenLocked || previewingLockScreen {
                PlaybackProgressStore.shared.elapsedSecs = nextElapsed
            }
            if let doc = lyricsDoc, doc.isSynced {
                let nextFrame = computeLyricFrame(
                    doc: doc,
                    positionSecs: nextElapsed + settings.lyricsOffsetSecs
                )
                if nextFrame != lyricFrame {
                    lyricFrame = nextFrame
                }
            }
        }

        if !audioLevels.isSilent {
            audioLevels = engine.decayAudio(dtSecs: dt * 0.35)
        }
        refreshTickRate()
    }

    private func updateKeepAwake() {
        let shouldKeep = settings.lyricsKeepScreenOn && (settings.desktopLyricsEnabled || islandState.activePage == .lyrics)
        if shouldKeep && !hasKeepAwakeAssertion {
            let reason = "Music Lyrics displaying synced lyrics" as CFString
            let status = IOPMAssertionCreateWithName(
                kIOPMAssertionTypeNoDisplaySleep as CFString,
                IOPMAssertionLevel(kIOPMAssertionLevelOn),
                reason,
                &keepAwakeAssertion
            )
            hasKeepAwakeAssertion = (status == kIOReturnSuccess)
        } else if !shouldKeep && hasKeepAwakeAssertion {
            IOPMAssertionRelease(keepAwakeAssertion)
            hasKeepAwakeAssertion = false
            keepAwakeAssertion = 0
        }
    }

    private func updatePalette(from image: NSImage) {
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return }
        let w = 16
        let h = 16
        var raw = [UInt8](repeating: 0, count: w * h * 4)
        let cs = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: &raw,
            width: w,
            height: h,
            bitsPerComponent: 8,
            bytesPerRow: w * 4,
            space: cs,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return }
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
        var samples: [UInt32] = []
        samples.reserveCapacity(w * h)
        for i in stride(from: 0, to: raw.count, by: 4) {
            let r = UInt32(raw[i])
            let g = UInt32(raw[i + 1])
            let b = UInt32(raw[i + 2])
            samples.append((r << 16) | (g << 8) | b)
        }
        palette = extractPaletteFromRgb(rgbSamples: samples)
    }

    private func fetchFallbackArtwork(for track: TrackSnapshot) async {
        let urlString = buildArtworkSearchUrl(title: track.title, artist: track.artist)
        guard let url = URL(string: urlString) else { return }
        do {
            let (data, _) = try await URLSession.shared.data(from: url)
            struct SearchRes: Decodable {
                struct Item: Decodable { let artworkUrl100: String? }
                let results: [Item]
            }
            let decoded = try JSONDecoder().decode(SearchRes.self, from: data)
            guard let artStr = decoded.results.first?.artworkUrl100?
                .replacingOccurrences(of: "100x100bb", with: "1000x1000bb"),
                let artURL = URL(string: artStr)
            else { return }
            let (imgData, _) = try await URLSession.shared.data(from: artURL)
            if let rawImg = NSImage(data: imgData), currentTrack?.trackKey == track.trackKey {
                let scaled = Self.downsampleArtwork(rawImg, maxDim: 1024)
                trackArtworkImage = scaled
                refreshEffectiveArtwork()
            }
        } catch {
            // Optional artwork fallback
        }
    }

    private static func downsampleArtwork(_ image: NSImage, maxDim: CGFloat) -> NSImage {
        let sz = image.size
        guard sz.width > maxDim || sz.height > maxDim else { return image }
        let ratio = min(maxDim / max(sz.width, 1), maxDim / max(sz.height, 1))
        let dst = NSSize(width: (sz.width * ratio).rounded(), height: (sz.height * ratio).rounded())
        let out = NSImage(size: dst)
        out.lockFocus()
        image.draw(in: NSRect(origin: .zero, size: dst), from: .zero, operation: .copy, fraction: 1.0)
        out.unlockFocus()
        return out
    }
}
