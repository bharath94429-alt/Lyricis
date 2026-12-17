import AppKit
import Combine
import SwiftUI

/// Manages Lock Screen full-screen Kinetic Lyrics + Liquid Glass Card + Ambient Glow
/// (via dynamic `SkyLight` lock space + live interactive Settings Preview window).
@MainActor
final class LockScreenController {
    static let shared = LockScreenController()

    private var lockWindow: NSWindow?
    private var previewWindow: NSWindow?
    private var skyLightSpaceID: UInt64 = 0

    private lazy var skyLight: SkyLightBridge? = SkyLightBridge()

    func start() {
        let dnc = DistributedNotificationCenter.default()
        dnc.addObserver(forName: Notification.Name("com.apple.screenIsLocked"), object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.onScreenLocked()
            }
        }
        dnc.addObserver(forName: Notification.Name("com.apple.screenIsUnlocked"), object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.onScreenUnlocked()
            }
        }
    }

    func showPreview() {
        NeedleAppState.shared.previewingLockScreen = true
        if previewWindow == nil {
            let screen = NotchPanelController.shared.targetScreen() ?? NSScreen.main
            let rect = screen?.frame ?? NSRect(x: 0, y: 0, width: 1200, height: 800)
            let w = NSWindow(
                contentRect: NSRect(x: rect.midX - 520, y: rect.midY - 340, width: 1040, height: 680),
                styleMask: [.titled, .closable, .resizable],
                backing: .buffered,
                defer: false
            )
            w.title = "Lock Screen Preview · Music Lyrics"
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: LockScreenCardSceneView(isPreview: true) {
                w.close()
                NeedleAppState.shared.previewingLockScreen = false
            }.environmentObject(NeedleAppState.shared))
            previewWindow = w
        }
        NSApp.activate(ignoringOtherApps: true)
        previewWindow?.makeKeyAndOrderFront(nil)
    }

    private func onScreenLocked() {
        let state = NeedleAppState.shared
        state.isScreenLocked = true
        if state.settings.lockSounds {
            NSSound(named: "Tink")?.play()
        }
        guard state.settings.lockScreen else { return }

        if lockWindow == nil {
            let screen = NotchPanelController.shared.targetScreen() ?? NSScreen.main
            let frame = screen?.frame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
            let w = NSWindow(
                contentRect: frame,
                styleMask: [.borderless],
                backing: .buffered,
                defer: false
            )
            w.backgroundColor = .clear
            w.isOpaque = false
            w.hasShadow = false
            w.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.screenSaverWindow)) + 1)
            w.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
            w.contentView = NSHostingView(rootView: LockScreenCardSceneView(isPreview: false, onClosePreview: nil)
                .environmentObject(NeedleAppState.shared))
            lockWindow = w
        }

        if let lockWindow {
            if let screen = NotchPanelController.shared.targetScreen() ?? NSScreen.main {
                lockWindow.setFrame(screen.frame, display: true)
            }
            attachWindowToLockSpace(lockWindow)
            lockWindow.orderFrontRegardless()
        }
        BeatGlowWindowController.shared.relayout()
    }

    private func onScreenUnlocked() {
        let state = NeedleAppState.shared
        state.isScreenLocked = false
        if state.settings.unlockSound {
            NSSound(named: "Glass")?.play()
        }
        lockWindow?.orderOut(nil)
        BeatGlowWindowController.shared.relayout()
    }

    private func attachWindowToLockSpace(_ window: NSWindow) {
        guard let skyLight else { return }
        if skyLightSpaceID == 0 {
            skyLightSpaceID = skyLight.createLockSpace(level: 400)
        }
        if skyLightSpaceID != 0 {
            skyLight.moveWindow(windowNumber: window.windowNumber, toSpace: skyLightSpaceID)
        }
    }
}

private final class SkyLightBridge {
    private typealias MainConnFn = @convention(c) () -> Int32
    private typealias SpaceCreateFn = @convention(c) (Int32, Int32, CFDictionary?) -> UInt64
    private typealias SpaceSetLevelFn = @convention(c) (Int32, UInt64, Int32) -> Int32
    private typealias SpaceAddWinFn = @convention(c) (Int32, UInt64, CFArray, Int32) -> Int32
    private typealias ShowSpacesFn = @convention(c) (Int32, CFArray) -> Int32

    private let mainConn: MainConnFn
    private let spaceCreate: SpaceCreateFn
    private let spaceSetLevel: SpaceSetLevelFn
    private let spaceAddWin: SpaceAddWinFn
    private let showSpaces: ShowSpacesFn

    init?() {
        guard let h = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW),
              let s1 = dlsym(h, "SLSMainConnectionID"),
              let s2 = dlsym(h, "SLSSpaceCreate"),
              let s3 = dlsym(h, "SLSSpaceSetAbsoluteLevel"),
              let s4 = dlsym(h, "SLSSpaceAddWindowsAndRemoveFromSpaces"),
              let s5 = dlsym(h, "SLSShowSpaces")
        else { return nil }
        mainConn = unsafeBitCast(s1, to: MainConnFn.self)
        spaceCreate = unsafeBitCast(s2, to: SpaceCreateFn.self)
        spaceSetLevel = unsafeBitCast(s3, to: SpaceSetLevelFn.self)
        spaceAddWin = unsafeBitCast(s4, to: SpaceAddWinFn.self)
        showSpaces = unsafeBitCast(s5, to: ShowSpacesFn.self)
    }

    func createLockSpace(level: Int32) -> UInt64 {
        let cid = mainConn()
        let sid = spaceCreate(cid, 1, nil)
        guard sid != 0 else { return 0 }
        _ = spaceSetLevel(cid, sid, level)
        _ = showSpaces(cid, [NSNumber(value: sid)] as CFArray)
        return sid
    }

    func moveWindow(windowNumber: Int, toSpace sid: UInt64) {
        let cid = mainConn()
        _ = spaceAddWin(cid, sid, [NSNumber(value: windowNumber)] as CFArray, 7)
    }
}

enum LockStageMode: String, CaseIterable {
    case compactPill
    case squareCover
    case fullscreenLyrics
}

struct LockScreenCardSceneView: View {
    @EnvironmentObject var appState: NeedleAppState
    let isPreview: Bool
    let onClosePreview: (() -> Void)?
    @State private var now = Date()
    @State private var stageMode: LockStageMode = .fullscreenLyrics
    private let clockTick = Timer.publish(every: 1.0, on: .main, in: .common).autoconnect()

    var body: some View {
        let s = appState.settings
        let isPlaying = appState.currentTrack?.isPlaying == true || isPreview
        let showFullLyrics = (stageMode == .fullscreenLyrics) && s.lyricsOpenWhenLocked && isPlaying

        ZStack {
            // Optional Live Video Wallpaper when paused or waiting on Lock Screen
            if s.liveWallpaperOnLock && s.liveWallpaperEnabled && !s.liveWallpaperPath.isEmpty {
                LiveVideoWallpaperLayer(
                    videoPath: s.liveWallpaperPath,
                    isPaused: showFullLyrics && s.liveWallpaperPauseOnMusic,
                    loopSpeed: Float(s.liveWallpaperLoopSpeed)
                )
                .opacity(showFullLyrics ? 0.0 : 1.0)
                .ignoresSafeArea()
            }

            if showFullLyrics {
                KineticLyricsStageView(
                    compactMode: false,
                    isWallpaperMode: false,
                    isLockMode: true,
                    isPreviewBanner: isPreview && appState.currentTrack == nil
                )
                .ignoresSafeArea()
                .transition(.opacity.animation(.easeInOut(duration: 0.35)))
            } else if s.lockMotionCovers {
                LiveSceneMetalView(
                    scene: s.liveScene,
                    speed: s.liveSpeed,
                    reaction: s.liveReaction,
                    palette: appState.palette,
                    levels: appState.audioLevels,
                    ecoFps: Int(s.ecoFps),
                    syncToMusic: s.glowSyncToMusic
                )
                .opacity(stageMode == .squareCover ? 0.92 : 0.85)
                .ignoresSafeArea()
            } else {
                Color.black.opacity(0.76).ignoresSafeArea()
            }

            // Playback-Only Neon Ring Glow directly on Lock Screen / Preview
            let previewAlpha = isPreview ? (s.beatGlow ? 1.0 : 0.0) : appState.crossfadePlan.ambientGlowAlpha
            if s.beatGlow && s.glowOnLock && previewAlpha > 0.01 {
                BeatGlowMetalView(
                    settings: s,
                    palette: appState.palette,
                    levels: appState.audioLevels,
                    masterAlpha: previewAlpha
                )
                .ignoresSafeArea()
                .allowsHitTesting(false)
            }

            VStack(spacing: 18) {
                if isPreview {
                    HStack(spacing: 8) {
                        Text("Lock Screen Preview · 3-State Cover Flow")
                            .font(.caption.bold())
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(Capsule().fill(.ultraThinMaterial))
                        Spacer()
                        Button("Compact Pill") { setStage(.compactPill) }
                            .buttonStyle(.bordered)
                            .tint(stageMode == .compactPill ? .pink : .secondary)
                        Button("Square Cover") { setStage(.squareCover) }
                            .buttonStyle(.bordered)
                            .tint(stageMode == .squareCover ? .pink : .secondary)
                        Button("Full Lyrics") { setStage(.fullscreenLyrics) }
                            .buttonStyle(.bordered)
                            .tint(stageMode == .fullscreenLyrics ? .pink : .secondary)
                        Button("Close") { onClosePreview?() }
                            .buttonStyle(.borderedProminent)
                    }
                    .padding(.horizontal, 24)
                    .padding(.top, 16)
                }

                VStack(spacing: 2) {
                    Text(now.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated)))
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(.white.opacity(showFullLyrics ? 0.72 : 0.86))
                    Text(now.formatted(.dateTime.hour().minute()))
                        .font(clockFont(for: s.lockClockFont))
                        .foregroundStyle(.white.opacity(showFullLyrics ? 0.82 : 0.95))
                        .shadow(color: .black.opacity(0.35), radius: 14, y: 6)
                }
                .padding(.top, isPreview ? 4 : 42)

                if showFullLyrics {
                    Spacer()
                } else if stageMode == .squareCover {
                    Spacer()
                    LargeSquareCoverBadge(
                        image: appState.artworkImage,
                        isPlaying: isPlaying,
                        recordDisc: s.lockRecordDisc,
                        flipNonce: appState.islandState.coverFlipNonce,
                        onSingleTap: { setStage(.compactPill) },
                        onDoubleTap: { setStage(.fullscreenLyrics) }
                    )
                    Spacer()
                    if let track = appState.currentTrack {
                        LockMediaCard(
                            track: track,
                            onSingleTapCover: { setStage(.compactPill) },
                            onDoubleTapCover: { setStage(.fullscreenLyrics) },
                            onToggleLyrics: { setStage(.fullscreenLyrics) }
                        )
                        .scaleEffect(s.lockPlayerSize)
                        .offset(y: -CGFloat(s.lockPlayerLift * 45.0))
                    }
                } else {
                    Spacer()
                    if let track = appState.currentTrack {
                        LockMediaCard(
                            track: track,
                            onSingleTapCover: { setStage(.squareCover) },
                            onDoubleTapCover: { setStage(.fullscreenLyrics) },
                            onToggleLyrics: { setStage(.fullscreenLyrics) }
                        )
                        .scaleEffect(s.lockPlayerSize)
                        .offset(y: -CGFloat(s.lockPlayerLift * 60.0))
                    } else if isPreview {
                        Button("Play music or click Full Lyrics to expand") {
                            setStage(.squareCover)
                        }
                        .buttonStyle(.bordered)
                        .tint(.white.opacity(0.85))
                    }
                }
            }
            .padding(28)

            // Bottom-right corner tiny square cover badge during Full-Screen Lyrics
            if showFullLyrics {
                VStack {
                    Spacer()
                    HStack {
                        Spacer()
                        Button {
                            setStage(.squareCover)
                        } label: {
                            ArtworkThumbnail(
                                image: appState.artworkImage,
                                size: 42,
                                cornerRadius: 10,
                                flipNonce: appState.islandState.coverFlipNonce
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .stroke(Color.white.opacity(0.28), lineWidth: 1)
                            )
                            .shadow(color: .black.opacity(0.45), radius: 10, y: 4)
                        }
                        .buttonStyle(.plain)
                        .onTapGesture(count: 2) { setStage(.compactPill) }
                        .help("Single-click for Square Cover · Double-click for Compact Player")
                        .padding(.trailing, 24)
                        .padding(.bottom, 22)
                    }
                }
                .transition(.opacity.combined(with: .scale(scale: 0.85)))
            }
        }
        .onAppear {
            stageMode = (s.lockLyricsOpen && s.lyricsOpenWhenLocked) ? .fullscreenLyrics : .compactPill
        }
        .onReceive(clockTick) { now = $0 }
    }

    private func setStage(_ next: LockStageMode) {
        withAnimation(.spring(response: 0.38, dampingFraction: 0.84)) {
            stageMode = next
        }
    }

    private func clockFont(for preset: LockClockFont) -> Font {
        switch preset {
        case .breeze: return .system(size: 82, weight: .semibold, design: .rounded)
        case .crown: return .system(size: 82, weight: .bold, design: .serif)
        case .fall: return .system(size: 82, weight: .thin, design: .default)
        case .flow: return .system(size: 82, weight: .medium, design: .rounded)
        case .fog: return .system(size: 82, weight: .light, design: .default)
        case .gust: return .system(size: 82, weight: .heavy, design: .default)
        case .petal: return .system(size: 82, weight: .regular, design: .serif)
        }
    }
}

private struct LargeSquareCoverBadge: View {
    let image: NSImage?
    let isPlaying: Bool
    let recordDisc: Bool
    let flipNonce: UInt64
    let onSingleTap: () -> Void
    let onDoubleTap: () -> Void

    var body: some View {
        ZStack {
            if recordDisc {
                SpinningVinylBadge(image: image, isPlaying: isPlaying)
                    .scaleEffect(2.45)
                    .frame(width: 248, height: 248)
            } else {
                ArtworkThumbnail(
                    image: image,
                    size: 248,
                    cornerRadius: 28,
                    flipNonce: flipNonce
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 28, style: .continuous)
                        .stroke(Color.white.opacity(0.24), lineWidth: 1.2)
                )
            }
        }
        .shadow(color: .black.opacity(0.55), radius: 36, y: 16)
        .contentShape(Rectangle())
        .onTapGesture(count: 2, perform: onDoubleTap)
        .onTapGesture(count: 1, perform: onSingleTap)
        .help("Single-click for Compact · Double-click for Full-Screen Lyrics")
    }
}

private struct LockMediaCard: View {
    @EnvironmentObject var appState: NeedleAppState
    @ObservedObject private var progressStore = PlaybackProgressStore.shared
    let track: TrackSnapshot
    let onSingleTapCover: () -> Void
    let onDoubleTapCover: () -> Void
    let onToggleLyrics: () -> Void

    var body: some View {
        HStack(spacing: 16) {
            ZStack {
                if appState.settings.lockRecordDisc {
                    SpinningVinylBadge(image: appState.artworkImage, isPlaying: track.isPlaying)
                        .scaleEffect(0.72)
                        .frame(width: 78, height: 78)
                } else {
                    ArtworkThumbnail(
                        image: appState.artworkImage,
                        size: 72,
                        cornerRadius: 14,
                        flipNonce: appState.islandState.coverFlipNonce
                    )
                }
            }
            .contentShape(Rectangle())
            .onTapGesture(count: 2, perform: onDoubleTapCover)
            .onTapGesture(count: 1, perform: onSingleTapCover)
            .help("Single-click to expand Cover · Double-click for Full-Screen Lyrics")

            VStack(alignment: .leading, spacing: 6) {
                Text(track.title)
                    .font(.system(size: 16, weight: .bold))
                    .foregroundStyle(.white)
                    .lineLimit(1)
                Text(track.artist.isEmpty ? track.sourceName : "\(track.artist) · \(track.sourceName)")
                    .font(.system(size: 12))
                    .foregroundStyle(.white.opacity(0.75))
                    .lineLimit(1)

                ProgressView(value: min(progressStore.elapsedSecs, max(track.durationSecs, 1)), total: max(track.durationSecs, 1))
                    .tint(.white)

                HStack(spacing: 22) {
                    Button { MediaRemoteService.shared.previousTrack() } label: { Image(systemName: "backward.fill") }
                    Button { MediaRemoteService.shared.togglePlayPause() } label: {
                        Image(systemName: track.isPlaying ? "pause.fill" : "play.fill").font(.title3)
                    }
                    Button { MediaRemoteService.shared.nextTrack() } label: { Image(systemName: "forward.fill") }
                    Spacer()
                    Button(action: onToggleLyrics) {
                        Image(systemName: "quote.bubble.fill").font(.subheadline)
                    }
                }
                .buttonStyle(.plain)
                .foregroundStyle(.white)
            }
        }
        .padding(16)
        .frame(width: 420)
        .background(cardMaterial)
        .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 24, style: .continuous)
                .stroke(Color.white.opacity(0.24), lineWidth: 1)
        )
        .shadow(color: .black.opacity(0.42), radius: 24, y: 12)
    }

    @ViewBuilder
    private var cardMaterial: some View {
        switch appState.settings.lockGlass {
        case .liquid:
            VisualEffectBackdrop(material: .hudWindow, blendingMode: .withinWindow)
                .overlay(Color.white.opacity(0.08))
        case .frosted:
            VisualEffectBackdrop(material: .popover, blendingMode: .withinWindow)
                .overlay(Color.white.opacity(0.04))
        case .dark:
            VisualEffectBackdrop(material: .hudWindow, blendingMode: .withinWindow)
                .overlay(Color.black.opacity(0.55))
        }
    }
}
