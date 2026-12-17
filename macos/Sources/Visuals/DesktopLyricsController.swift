import AppKit
import AVFoundation
import Combine
import SwiftUI

/// Full-Desktop Wallpaper Canvas Controller:
/// - Plays custom user Live Video Wallpaper via hardware VideoToolbox (`AVQueuePlayer` + `AVPlayerLooper`).
/// - Crossfades smoothly into Full-Desktop Kinetic Lyrics / Turntable / Sleeve / Aura / Live Scene when music plays,
///   automatically pausing the video decoder to minimize CPU/RAM!
@MainActor
final class DesktopLyricsController: NSObject {
    static let shared = DesktopLyricsController()

    private var panels: [CGDirectDisplayID: NSPanel] = [:]
    private var cancellables: Set<AnyCancellable> = []

    func setup() {
        let state = NeedleAppState.shared
        Publishers.CombineLatest3(state.$settings, state.$currentTrack, state.$crossfadePlan)
            .receive(on: RunLoop.main)
            .sink { [weak self] _, _, _ in
                self?.syncWithState()
            }
            .store(in: &cancellables)

        syncWithState()
    }

    func syncWithState() {
        let state = NeedleAppState.shared
        let settings = state.settings
        let plan = state.crossfadePlan
        let hasVideo = settings.liveWallpaperEnabled && !settings.liveWallpaperPath.isEmpty
        let isPlaying = state.currentTrack?.isPlaying == true

        let shouldShow = (hasVideo && plan.liveVideoAlpha > 0.004)
            || (settings.desktopLyricsEnabled && plan.desktopLyricsAlpha > 0.004)
            || (settings.desktopAlbumOnDesktop && isPlaying && settings.desktopStyle != .lyrics)

        guard shouldShow else {
            for panel in panels.values where panel.isVisible {
                panel.orderOut(nil)
            }
            return
        }

        let targetScreens: [NSScreen]
        if settings.glowAllDisplays {
            targetScreens = NSScreen.screens
        } else if let s = NotchPanelController.shared.targetScreen() ?? NSScreen.main {
            targetScreens = [s]
        } else {
            targetScreens = []
        }

        let levelRaw: Int
        switch settings.desktopLayerMode {
        case .belowDesktopIcons:
            levelRaw = Int(CGWindowLevelForKey(.desktopIconWindow)) - 1
        case .aboveDesktopIcons:
            levelRaw = Int(CGWindowLevelForKey(.desktopIconWindow)) + 1
        }
        let targetLevel = NSWindow.Level(rawValue: levelRaw)

        var activeIDs: Set<CGDirectDisplayID> = []
        for screen in targetScreens {
            guard let id = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? CGDirectDisplayID else { continue }
            activeIDs.insert(id)

            let panel: NSPanel
            if let existing = panels[id] {
                panel = existing
            } else {
                let p = NSPanel(
                    contentRect: screen.frame,
                    styleMask: [.borderless, .nonactivatingPanel],
                    backing: .buffered,
                    defer: false
                )
                p.backgroundColor = .clear
                p.isOpaque = false
                p.hasShadow = false
                p.ignoresMouseEvents = true
                p.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
                p.contentView = NSHostingView(
                    rootView: FullDesktopWallpaperView()
                        .environmentObject(NeedleAppState.shared)
                )
                panels[id] = p
                panel = p
            }

            if panel.level != targetLevel {
                panel.level = targetLevel
            }
            if panel.frame != screen.frame {
                panel.setFrame(screen.frame, display: true)
            }
            if !panel.isVisible {
                panel.orderFrontRegardless()
            }
        }

        for (id, panel) in panels where !activeIDs.contains(id) {
            panel.orderOut(nil)
            panels.removeValue(forKey: id)
        }
    }
}

private struct FullDesktopWallpaperView: View {
    @EnvironmentObject var appState: NeedleAppState

    var body: some View {
        let s = appState.settings
        let plan = appState.crossfadePlan
        let hasVideo = s.liveWallpaperEnabled && !s.liveWallpaperPath.isEmpty

        ZStack {
            // 1. Hardware-decoded Live Video Wallpaper (fades out & pauses automatically on playback)
            if hasVideo {
                LiveVideoWallpaperLayer(
                    videoPath: s.liveWallpaperPath,
                    isPaused: plan.shouldPauseVideoDecoder || plan.liveVideoAlpha <= 0.004,
                    loopSpeed: Float(s.liveWallpaperLoopSpeed)
                )
                .opacity(plan.liveVideoAlpha)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .ignoresSafeArea()
            }

            // 2. Music-Active Full-Desktop Canvas (`Lyrics`, `Turntable`, `Sleeve`, `Aura`, `Live`)
            if plan.desktopLyricsAlpha > 0.004 || (s.desktopAlbumOnDesktop && appState.currentTrack?.isPlaying == true && s.desktopStyle != .lyrics) {
                playbackCanvas(style: s.desktopStyle)
                    .opacity(max(plan.desktopLyricsAlpha, s.desktopAlbumOnDesktop && s.desktopStyle != .lyrics ? 1.0 : 0.0) * s.desktopOpacity)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .ignoresSafeArea()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .ignoresSafeArea()
    }

    @ViewBuilder
    private func playbackCanvas(style: DesktopStyle) -> some View {
        switch style {
        case .lyrics:
            KineticLyricsStageView(
                compactMode: false,
                isWallpaperMode: true,
                isLockMode: false,
                isPreviewBanner: false
            )

        case .turntable:
            ZStack {
                BackdropStageView(
                    backdrop: .aura,
                    liveScene: appState.settings.liveScene,
                    liveSpeed: appState.settings.liveSpeed,
                    liveReaction: appState.settings.liveReaction,
                    syncToMusic: appState.settings.glowSyncToMusic,
                    picturesEnabled: appState.settings.lyricsPictures,
                    floatingElements: appState.settings.lyricsFloatingElements,
                    scatter: appState.settings.lyricsScatter,
                    rushFactor: 0.0,
                    starStreaks: appState.settings.lyricsStarStreaks,
                    starFlowSpeed: appState.settings.lyricsStarFlowSpeed,
                    ecoFps: Int(appState.settings.ecoFps),
                    palette: appState.palette,
                    levels: appState.audioLevels,
                    artwork: appState.artworkImage,
                    progress: appState.lyricFrame.lineProgress
                )
                VStack(spacing: 28) {
                    Spacer()
                    SpinningVinylBadge(
                        image: appState.artworkImage,
                        isPlaying: appState.currentTrack?.isPlaying == true
                    )
                    .scaleEffect(3.1)
                    .frame(width: 240, height: 240)
                    .shadow(color: .black.opacity(0.5), radius: 34, y: 14)

                    if let track = appState.currentTrack {
                        VStack(spacing: 4) {
                            Text(track.title)
                                .font(.system(size: 26, weight: .bold, design: .rounded))
                                .foregroundStyle(.white)
                            Text(track.artist)
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(.white.opacity(0.72))
                        }
                    }
                    activeLyricSubtitle
                    Spacer()
                }
            }

        case .sleeve:
            ZStack {
                BackdropStageView(
                    backdrop: .aura,
                    liveScene: appState.settings.liveScene,
                    liveSpeed: appState.settings.liveSpeed,
                    liveReaction: appState.settings.liveReaction,
                    syncToMusic: appState.settings.glowSyncToMusic,
                    picturesEnabled: appState.settings.lyricsPictures,
                    floatingElements: appState.settings.lyricsFloatingElements,
                    scatter: appState.settings.lyricsScatter,
                    rushFactor: 0.0,
                    starStreaks: appState.settings.lyricsStarStreaks,
                    starFlowSpeed: appState.settings.lyricsStarFlowSpeed,
                    ecoFps: Int(appState.settings.ecoFps),
                    palette: appState.palette,
                    levels: appState.audioLevels,
                    artwork: appState.artworkImage,
                    progress: appState.lyricFrame.lineProgress
                )
                VStack(spacing: 24) {
                    Spacer()
                    ArtworkThumbnail(
                        image: appState.artworkImage,
                        size: 250,
                        cornerRadius: 24,
                        flipNonce: appState.islandState.coverFlipNonce
                    )
                    .shadow(color: .black.opacity(0.55), radius: 36, y: 16)
                    activeLyricSubtitle
                    Spacer()
                }
            }

        case .aura:
            BackdropStageView(
                backdrop: .aura,
                liveScene: appState.settings.liveScene,
                liveSpeed: appState.settings.liveSpeed,
                liveReaction: appState.settings.liveReaction,
                syncToMusic: appState.settings.glowSyncToMusic,
                picturesEnabled: appState.settings.lyricsPictures,
                floatingElements: appState.settings.lyricsFloatingElements,
                scatter: appState.settings.lyricsScatter,
                rushFactor: appState.currentTrack?.isPlaying == true ? 0.45 : 0.10,
                starStreaks: appState.settings.lyricsStarStreaks,
                ecoFps: Int(appState.settings.ecoFps),
                palette: appState.palette,
                levels: appState.audioLevels,
                artwork: appState.artworkImage,
                progress: appState.lyricFrame.lineProgress
            )

        case .live:
            LiveSceneMetalView(
                scene: appState.settings.liveScene,
                speed: appState.settings.liveSpeed,
                reaction: appState.settings.liveReaction,
                palette: appState.palette,
                levels: appState.audioLevels,
                ecoFps: Int(appState.settings.ecoFps),
                syncToMusic: appState.settings.glowSyncToMusic
            )
        }
    }

    @ViewBuilder
    private var activeLyricSubtitle: some View {
        if let doc = appState.lyricsDoc, doc.isSynced,
           let idx = appState.lyricFrame.activeLineIndex.map(Int.init),
           doc.lines.indices.contains(idx), !doc.lines[idx].text.isEmpty
        {
            let emoji = appState.settings.lyricsEmojiMix ? (appState.lineFxMap[idx]?.primaryEmoji ?? "") : ""
            Text("\(doc.lines[idx].text) \(emoji)")
                .font(.system(size: 22, weight: .bold, design: .rounded))
                .foregroundStyle(.white.opacity(0.92))
                .shadow(color: .black.opacity(0.4), radius: 10, y: 3)
                .padding(.top, 8)
        }
    }
}

/// Hardware-accelerated VideoToolbox looping video wallpaper (`AVQueuePlayer` + `AVPlayerLooper`).
/// Releases active CPU/GPU cycles immediately via `player.pause()` whenever faded out.
struct LiveVideoWallpaperLayer: NSViewRepresentable {
    let videoPath: String
    let isPaused: Bool
    let loopSpeed: Float

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> PlayerContainerNSView {
        let view = PlayerContainerNSView()
        context.coordinator.attach(to: view)
        context.coordinator.configure(path: videoPath, isPaused: isPaused, speed: loopSpeed)
        return view
    }

    func updateNSView(_ nsView: PlayerContainerNSView, context: Context) {
        context.coordinator.configure(path: videoPath, isPaused: isPaused, speed: loopSpeed)
    }

    final class PlayerContainerNSView: NSView {
        override init(frame frameRect: NSRect) {
            super.init(frame: frameRect)
            wantsLayer = true
            layer?.backgroundColor = NSColor.clear.cgColor
        }
        required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
    }

    @MainActor
    final class Coordinator {
        private var player: AVQueuePlayer?
        private var looper: AVPlayerLooper?
        private var playerLayer: AVPlayerLayer?
        private var currentPath: String = ""

        func attach(to view: NSView) {
            let pLayer = AVPlayerLayer()
            pLayer.videoGravity = .resizeAspectFill
            pLayer.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]
            pLayer.frame = view.bounds
            view.layer?.addSublayer(pLayer)
            playerLayer = pLayer
        }

        func configure(path: String, isPaused: Bool, speed: Float) {
            guard !path.isEmpty, FileManager.default.fileExists(atPath: path) else {
                player?.pause()
                playerLayer?.player = nil
                looper = nil
                player = nil
                currentPath = ""
                return
            }

            if path != currentPath {
                currentPath = path
                let url = URL(fileURLWithPath: path)
                let item = AVPlayerItem(url: url)
                item.preferredForwardBufferDuration = 1.0
                let q = AVQueuePlayer(playerItem: item)
                q.isMuted = true
                q.preventsDisplaySleepDuringVideoPlayback = false
                q.automaticallyWaitsToMinimizeStalling = false
                looper = AVPlayerLooper(player: q, templateItem: item)
                player = q
                playerLayer?.player = q
            }

            guard let player else { return }
            if isPaused {
                if player.rate != 0 {
                    player.pause()
                }
            } else {
                let targetRate = max(0.25, min(speed, 2.0))
                if abs(player.rate - targetRate) > 0.05 {
                    player.playImmediately(atRate: targetRate)
                }
            }
        }
    }
}

/// Low-CPU rotating vinyl disc view used in `DesktopStyle.turntable` and `LockScreen` vinyl mode.
struct SpinningVinylBadge: View {
    let image: NSImage?
    let isPlaying: Bool

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: !isPlaying)) { tl in
            let angle = isPlaying ? tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 9.0) * 40.0 : 0.0
            ZStack {
                Circle()
                    .fill(
                        RadialGradient(
                            colors: [Color(white: 0.14), Color(white: 0.04), Color(white: 0.11), Color(white: 0.03)],
                            center: .center,
                            startRadius: 12,
                            endRadius: 52
                        )
                    )
                    .frame(width: 96, height: 96)
                    .overlay(Circle().stroke(Color.white.opacity(0.18), lineWidth: 1))
                ArtworkThumbnail(image: image, size: 46, cornerRadius: 23, flipNonce: 0)
                Circle()
                    .fill(Color.black)
                    .frame(width: 9, height: 9)
                    .overlay(Circle().stroke(Color.white.opacity(0.45), lineWidth: 1))
            }
            .rotationEffect(.degrees(angle))
        }
    }
}
