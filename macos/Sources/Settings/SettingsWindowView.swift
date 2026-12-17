import AppKit
import ServiceManagement
import SwiftUI

@MainActor
final class SettingsWindowController: NSObject, NSWindowDelegate {
    static let shared = SettingsWindowController()
    private var window: NSWindow?

    func show() {
        if window == nil {
            let view = SettingsWindowView()
                .environmentObject(NeedleAppState.shared)
            let w = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: 940, height: 690),
                styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                backing: .buffered,
                defer: false
            )
            w.title = "Music Lyrics"
            w.titleVisibility = .hidden
            w.titlebarAppearsTransparent = true
            w.isMovableByWindowBackground = true
            w.center()
            w.isReleasedWhenClosed = true
            w.delegate = self
            w.backgroundColor = .clear
            w.contentView = NSHostingView(rootView: view)
            window = w
        }
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }

    nonisolated func windowWillClose(_ notification: Notification) {
        Task { @MainActor [weak self] in
            self?.window?.contentView = nil
            self?.window = nil
        }
    }
}

private enum SettingsSection: String, CaseIterable, Identifiable {
    case nowPlaying = "Now Playing"
    case lockScreen = "Lock Screen"
    case liveWallpaper = "Live Wallpaper"
    case desktop = "Desktop"
    case lyrics = "Lyrics"
    case ambientGlow = "Ambient Light"
    case island = "Island"
    case ytmRs = "ytm-rs & Engine"

    var id: String { rawValue }

    var symbol: String {
        switch self {
        case .nowPlaying: return "waveform"
        case .lockScreen: return "lock.display"
        case .liveWallpaper: return "play.rectangle.on.rectangle.fill"
        case .desktop: return "macwindow.on.rectangle"
        case .lyrics: return "quote.bubble.fill"
        case .ambientGlow: return "sparkles"
        case .island: return "capsule.tophalf.filled"
        case .ytmRs: return "cpu"
        }
    }
}

struct SettingsWindowView: View {
    @EnvironmentObject var appState: NeedleAppState
    @State private var selectedSection: SettingsSection = .lyrics
    @State private var searchQuery: String = ""

    private var filteredSections: [SettingsSection] {
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return SettingsSection.allCases }
        return SettingsSection.allCases.filter { $0.rawValue.lowercased().contains(q) }
    }

    var body: some View {
        let accentGlow = lyricsAccentColor(palette: appState.palette)
        ZStack {
            VisualEffectBackdrop(material: .hudWindow, blendingMode: .behindWindow)
                .overlay(
                    ZStack {
                        LinearGradient(
                            colors: [
                                Color(red: 0.14, green: 0.10, blue: 0.16).opacity(0.66),
                                Color(red: 0.08, green: 0.07, blue: 0.10).opacity(0.78),
                            ],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                        RadialGradient(
                            colors: [accentGlow.opacity(0.20), .clear],
                            center: .topTrailing,
                            startRadius: 20,
                            endRadius: 520
                        )
                    }
                )
                .ignoresSafeArea()

            HStack(spacing: 0) {
                sidebar
                    .frame(width: 228)

                Divider().overlay(Color.white.opacity(0.08))

                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        sectionHeader
                        sectionContent
                    }
                    .padding(26)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .onChange(of: appState.settings) { _, _ in
                    appState.saveSettings()
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 10) {
            Spacer().frame(height: 22)

            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.white.opacity(0.55))
                    .font(.system(size: 12))
                TextField("Search", text: $searchQuery)
                    .textFieldStyle(.plain)
                    .font(.system(size: 13))
                    .foregroundStyle(.white)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 7)
            .background(RoundedRectangle(cornerRadius: 10).fill(.white.opacity(0.09)))
            .padding(.horizontal, 12)

            ScrollView {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(filteredSections) { section in
                        Button {
                            selectedSection = section
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: section.symbol)
                                    .font(.system(size: 13, weight: .medium))
                                    .frame(width: 18)
                                Text(section.rawValue)
                                    .font(.system(size: 13, weight: selectedSection == section ? .semibold : .regular))
                                Spacer()
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 8)
                            .background(
                                RoundedRectangle(cornerRadius: 9, style: .continuous)
                                    .fill(selectedSection == section ? Color.white.opacity(0.16) : Color.clear)
                            )
                            .foregroundStyle(.white.opacity(selectedSection == section ? 1.0 : 0.78))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 10)
                .padding(.top, 4)
            }

            Spacer(minLength: 4)

            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 6) {
                    Circle()
                        .fill(appState.settings.launchAtLogin ? Color.green : Color.white.opacity(0.35))
                        .frame(width: 7, height: 7)
                    Text(appState.settings.launchAtLogin ? "Start at Login: On" : "Start at Login: Off")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(.white.opacity(0.74))
                }
                HStack(spacing: 6) {
                    Button {
                        LockScreenController.shared.showPreview()
                    } label: {
                        Label("Lock Preview", systemImage: "lock.display")
                            .font(.caption2.weight(.semibold))
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
            }
            .padding(12)
        }
        .background(Color.black.opacity(0.22))
    }

    private var sectionHeader: some View {
        HStack(spacing: 10) {
            Image(systemName: selectedSection.symbol)
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(.pink)
            Text(selectedSection.rawValue)
                .font(.system(size: 20, weight: .bold, design: .rounded))
                .foregroundStyle(.white)
            Spacer()
        }
    }

    @ViewBuilder
    private var sectionContent: some View {
        switch selectedSection {
        case .nowPlaying:
            nowPlayingSection
        case .lockScreen:
            lockScreenSection
        case .liveWallpaper:
            liveWallpaperSection
        case .desktop:
            desktopSection
        case .lyrics:
            lyricsSection
        case .ambientGlow:
            ambientGlowSection
        case .island:
            islandSection
        case .ytmRs:
            ytmRsPerfSection
        }
    }

    // MARK: - Now Playing

    @ViewBuilder
    private var nowPlayingSection: some View {
        GlassCard {
            if let track = appState.currentTrack {
                HStack(spacing: 14) {
                    ArtworkThumbnail(image: appState.artworkImage, size: 64, cornerRadius: 12, flipNonce: appState.islandState.coverFlipNonce)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(track.title).font(.headline).foregroundStyle(.white)
                        Text(track.artist.isEmpty ? track.sourceName : "\(track.artist) · \(track.sourceName)")
                            .font(.subheadline).foregroundStyle(.white.opacity(0.72))
                        Text("Lyrics source: \(appState.lyricsDoc?.sourceLabel ?? "Checking")")
                            .font(.caption).foregroundStyle(.pink)
                    }
                    Spacer()
                }
            } else {
                Text("Play any song in ytm-rs, YouTube, Spotify, or Apple Music to preview live metadata.")
                    .foregroundStyle(.white.opacity(0.75))
            }
        }

        GlassCard {
            Toggle("Full-Desktop Wallpaper Lyrics when Music Plays", isOn: $appState.settings.lyricsOnDesktop)
            Toggle("Ambient Neon Ring Only While Music Plays", isOn: $appState.settings.glowOnlyWhenPlaying)
            Toggle("Auto-Pause Live Video Wallpaper During Playback", isOn: $appState.settings.liveWallpaperPauseOnMusic)
            Toggle("Show Music Lyrics on Lock Screen", isOn: $appState.settings.lockScreen)
        }

        GlassCard {
            Text("Mac Dock, Menu Bar & Startup").font(.subheadline.bold()).foregroundStyle(.white)

            Toggle("Keep Music Lyrics in macOS Dock", isOn: $appState.settings.showInDock)
            Toggle("Show Menu Bar Status Icon", isOn: $appState.settings.showMenuBarIcon)
            Toggle("Open Control Panel When Launching App", isOn: $appState.settings.openSettingsOnLaunch)

            Divider().overlay(.white.opacity(0.08))

            HStack {
                VStack(alignment: .leading, spacing: 3) {
                    Text("Applications Folder & Login Items").font(.caption.bold()).foregroundStyle(.white.opacity(0.88))
                    Text("Login status: \(appState.launchAtLoginStatusText)")
                        .font(.caption)
                        .foregroundStyle(.white.opacity(0.68))
                    if !appState.applicationsInstallStatus.isEmpty {
                        Text(appState.applicationsInstallStatus)
                            .font(.caption2)
                            .foregroundStyle(.pink)
                    }
                }
                Spacer()
                Button("Install to /Applications") {
                    appState.installToApplicationsFolder()
                }
                .buttonStyle(.borderedProminent)
                .tint(.pink)
                .controlSize(.small)

                Button("Open Login Items...") {
                    SMAppService.openSystemSettingsLoginItems()
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            Toggle(
                "Start Music Lyrics Automatically at Login",
                isOn: Binding(
                    get: { appState.settings.launchAtLogin },
                    set: { appState.setLaunchAtLogin($0) }
                )
            )
        }
    }

    // MARK: - Live Wallpaper

    @ViewBuilder
    private var liveWallpaperSection: some View {
        GlassCard {
            ZStack {
                if !appState.settings.liveWallpaperPath.isEmpty {
                    LiveVideoWallpaperLayer(
                        videoPath: appState.settings.liveWallpaperPath,
                        isPaused: false,
                        loopSpeed: Float(appState.settings.liveWallpaperLoopSpeed)
                    )
                    .frame(height: 165)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .overlay(alignment: .bottomLeading) {
                        let fileName = (appState.settings.liveWallpaperPath as NSString).lastPathComponent
                        Label("\(fileName) · Hardware VideoToolbox", systemImage: "film.fill")
                            .font(.caption.bold())
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(Capsule().fill(.black.opacity(0.65)))
                            .foregroundStyle(.white)
                            .padding(10)
                    }
                } else {
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .fill(.white.opacity(0.06))
                        .frame(height: 150)
                        .overlay {
                            VStack(spacing: 8) {
                                Image(systemName: "video.badge.plus").font(.system(size: 28)).foregroundStyle(.white.opacity(0.65))
                                Text("Choose your MP4 / MOV / M4V video to run as Live Wallpaper")
                                    .font(.callout).foregroundStyle(.white.opacity(0.72))
                            }
                        }
                }
            }

            HStack(spacing: 12) {
                Button("Choose Video...") {
                    appState.chooseLiveWallpaperVideo()
                }
                .buttonStyle(.borderedProminent)
                .tint(.pink)

                if !appState.settings.liveWallpaperPath.isEmpty {
                    Button("Clear Video") {
                        appState.clearLiveWallpaperVideo()
                    }
                    .buttonStyle(.bordered)
                }
            }
        }

        GlassCard {
            Toggle("Run Custom Video on Desktop Wallpaper", isOn: $appState.settings.liveWallpaperEnabled)
            Toggle("Fade Out & Auto-Pause Video When Music Plays (Saves RAM/CPU)", isOn: $appState.settings.liveWallpaperPauseOnMusic)
            Toggle("Fade Video Only If Synced/Plain Lyrics Exist", isOn: $appState.settings.liveWallpaperOnlyFadeWithLyrics)
            Toggle("Also Show Live Video on Lock Screen When Paused", isOn: $appState.settings.liveWallpaperOnLock)
            GlassSliderRow(title: "Crossfade Duration", value: $appState.settings.liveWallpaperFadeSecs, range: 0.2...2.5, format: "%.1fs")
            GlassSliderRow(title: "Video Loop Speed", value: $appState.settings.liveWallpaperLoopSpeed, range: 0.25...2.0, format: "%.2fx")
        }
    }

    // MARK: - Desktop (5 Styles + Wallpaper Layering)

    @ViewBuilder
    private var desktopSection: some View {
        GlassCard {
            Toggle("Enable Full-Desktop Canvas", isOn: $appState.settings.desktopLyricsEnabled)
            Toggle("Album on the Desktop (Drag cover out of open Island)", isOn: $appState.settings.desktopAlbumOnDesktop)

            Text("Style").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.85))
            HStack(spacing: 10) {
                desktopStyleTile(.turntable, title: "Turntable", symbol: "record.circle.fill")
                desktopStyleTile(.sleeve, title: "Sleeve", symbol: "square.stack.fill")
                desktopStyleTile(.aura, title: "Aura", symbol: "sparkles")
                desktopStyleTile(.lyrics, title: "Lyrics", symbol: "textformat")
                desktopStyleTile(.live, title: "Live", symbol: "photo.tv")
            }

            Picker("Wallpaper Layer", selection: $appState.settings.desktopLayerMode) {
                Text("Below Desktop Icons").tag(DesktopLayerMode.belowDesktopIcons)
                Text("Cover Desktop Icons").tag(DesktopLayerMode.aboveDesktopIcons)
            }
            .pickerStyle(.segmented)

            GlassSliderRow(title: "Canvas Opacity", value: $appState.settings.desktopOpacity, range: 0.35...1.0, format: "%.0f%%", multiplier: 100)
        }
    }

    private func desktopStyleTile(_ style: DesktopStyle, title: String, symbol: String) -> some View {
        let selected = appState.settings.desktopStyle == style
        return Button {
            appState.settings.desktopStyle = style
        } label: {
            VStack(spacing: 6) {
                Image(systemName: symbol).font(.system(size: 18))
                Text(title).font(.system(size: 11, weight: .semibold))
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(selected ? Color.pink : Color.white.opacity(0.08))
            )
            .foregroundStyle(.white)
        }
        .buttonStyle(.plain)
    }

    // MARK: - Lyrics (18 Styles + Backgrounds + Colors + Emoji Mix)

    private static let allLyricsStyles: [(LyricsStyle, String, String)] = [
        (.lines, "Lines", "text.alignleft"),
        (.bigWords, "Big Words", "textformat.size.larger"),
        (.lens, "Lens", "camera.metering.center.weighted"),
        (.stars, "Stars", "sparkles"),
        (.terminal, "Terminal", "apple.terminal"),
        (.chrome, "Chrome", "drop.fill"),
        (.flyThrough, "Fly-Through", "airplane"),
        (.flyCamera, "Fly Camera", "video.fill"),
        (.tunnel, "Tunnel", "circle.dotted"),
        (.spiral, "Spiral", "hurricane"),
        (.globe, "Globe", "globe"),
        (.zoom, "Zoom", "plus.magnifyingglass"),
        (.waveform, "Waveform", "waveform"),
        (.collage, "Collage", "photo.on.rectangle.angled"),
        (.emojiPop, "Emoji Pop", "face.smiling.inverse"),
        (.neonPulse, "Neon Pulse", "bolt.heart.fill"),
        (.stageSpotlight, "Spotlight", "flashlight.on.fill"),
        (.vinylPoetry, "Vinyl Poetry", "opticaldisc.fill"),
        (.prismFloat, "Prism Float", "triangle.fill"),
    ]

    private static let colorSwatches: [(LyricsTextColorMode, Color)] = [
        (.white, .white),
        (.black, .black),
        (.sand, Color(red: 0.96, green: 0.89, blue: 0.75)),
        (.amber, Color(red: 1.0, green: 0.74, blue: 0.25)),
        (.coral, Color(red: 1.0, green: 0.46, blue: 0.40)),
        (.pink, Color(red: 1.0, green: 0.32, blue: 0.64)),
        (.lavender, Color(red: 0.78, green: 0.62, blue: 1.0)),
        (.sky, Color(red: 0.40, green: 0.78, blue: 1.0)),
        (.teal, Color(red: 0.24, green: 0.86, blue: 0.78)),
        (.mint, Color(red: 0.56, green: 0.95, blue: 0.68)),
    ]

    @ViewBuilder
    private var lyricsSection: some View {
        // Live kinetic preview banner ("the morning until")
        KineticLyricsStageView(compactMode: true, isWallpaperMode: false, isLockMode: false, isPreviewBanner: true)
            .frame(height: 124)
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(.white.opacity(0.12), lineWidth: 1))

        GlassCard {
            Text("Style (18 Smooth Presets)").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 5), spacing: 8) {
                ForEach(Self.allLyricsStyles, id: \.0) { style, label, icon in
                    let active = appState.settings.lyricsStyle == style
                    Button {
                        appState.settings.lyricsStyle = style
                    } label: {
                        VStack(spacing: 5) {
                            Image(systemName: icon).font(.system(size: 14, weight: .semibold))
                            Text(label).font(.system(size: 10, weight: .semibold)).lineLimit(1)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(RoundedRectangle(cornerRadius: 10).fill(active ? Color.pink : Color.white.opacity(0.08)))
                        .foregroundStyle(.white)
                    }
                    .buttonStyle(.plain)
                }
            }
        }

        GlassCard {
            Text("Background").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            Picker("Background", selection: $appState.settings.lyricsBackdrop) {
                Text("Black").tag(LyricsBackdropMode.black)
                Text("White").tag(LyricsBackdropMode.white)
                Text("Cover").tag(LyricsBackdropMode.cover)
                Text("Aura").tag(LyricsBackdropMode.aura)
                Text("Live").tag(LyricsBackdropMode.live)
            }
            .pickerStyle(.segmented)
            Text("Only its colours, as a soft moving light").font(.caption).foregroundStyle(.white.opacity(0.6))

            if appState.settings.lyricsBackdrop == .cover {
                Divider().overlay(.white.opacity(0.08))
                Text("Cover Background Shader Tuning").font(.caption.bold()).foregroundStyle(.pink)
                GlassSliderRow(title: "Cover Soft Blur", value: $appState.settings.coverBgBlur, range: 0.0...1.0, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Cover Brightness", value: $appState.settings.coverBgBrightness, range: 0.25...1.20, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Edge Vignette", value: $appState.settings.coverBgVignette, range: 0.0...0.85, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Glass Refraction Ripple", value: $appState.settings.coverBgRefraction, range: 0.0...1.0, format: "%.0f%%", multiplier: 100)
            } else if appState.settings.lyricsBackdrop == .live {
                Divider().overlay(.white.opacity(0.08))
                Text("Live Shader Backdrop Tuning").font(.caption.bold()).foregroundStyle(.pink)
                Picker("Live Scene", selection: $appState.settings.liveScene) {
                    Text("Aurora").tag(LiveSceneKind.aurora)
                    Text("Silk").tag(LiveSceneKind.silk)
                    Text("Tide").tag(LiveSceneKind.tide)
                    Text("Ink Bloom").tag(LiveSceneKind.inkBloom)
                    Text("Kaleidoscope").tag(LiveSceneKind.kaleidoscope)
                    Text("Marble").tag(LiveSceneKind.marble)
                    Text("Meadow").tag(LiveSceneKind.meadow)
                    Text("Moon Sea").tag(LiveSceneKind.moonSea)
                    Text("Rain").tag(LiveSceneKind.rain)
                    Text("Snow").tag(LiveSceneKind.snow)
                }
                GlassSliderRow(title: "Live Scene Speed", value: $appState.settings.liveSpeed, range: 0.2...2.5, format: "%.2fx")
                GlassSliderRow(title: "Audio Reaction Strength", value: $appState.settings.liveReaction, range: 0.0...2.0, format: "%.0f%%", multiplier: 100)
            }

            Divider().overlay(.white.opacity(0.08))

            Text("Custom Picture Instead of Album Cover").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            HStack(spacing: 12) {
                ArtworkThumbnail(image: appState.artworkImage, size: 52, cornerRadius: 10, flipNonce: 0)
                VStack(alignment: .leading, spacing: 3) {
                    let picName = appState.settings.customCoverPath.isEmpty
                        ? "Using Track Album Artwork"
                        : (appState.settings.customCoverPath as NSString).lastPathComponent
                    Text(appState.settings.customCoverEnabled ? picName : "Song artwork active (or choose any pic)")
                        .font(.callout.weight(.medium))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    Text("Replaces artwork across Cover BG, Aura, Lock Screen, Island, and Palette colors.")
                        .font(.caption2)
                        .foregroundStyle(.white.opacity(0.62))
                }
                Spacer()
                Button("Choose Pic...") {
                    appState.chooseCustomCoverImage()
                }
                .buttonStyle(.borderedProminent)
                .tint(.pink)
                .controlSize(.small)

                if !appState.settings.customCoverPath.isEmpty || appState.settings.customCoverEnabled {
                    Button("Clear") {
                        appState.clearCustomCoverImage()
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
            }
            Toggle("Use Custom Picture Instead of Album Cover", isOn: $appState.settings.customCoverEnabled)
            if appState.settings.customCoverEnabled {
                Toggle("Use Custom Picture Only When Song Has No Cover", isOn: $appState.settings.customCoverOnlyWhenMissing)
            }

            Divider().overlay(.white.opacity(0.08))

            Text("Text Color").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            HStack(spacing: 9) {
                Button {
                    appState.settings.lyricsTextColor = .fromAlbum
                } label: {
                    HStack(spacing: 6) {
                        Circle()
                            .fill(AngularGradient(colors: [.red, .orange, .yellow, .green, .cyan, .blue, .purple, .red], center: .center))
                            .frame(width: 18, height: 18)
                        Text("From the album").font(.caption.bold())
                    }
                    .padding(.horizontal, 8).padding(.vertical, 4)
                    .background(Capsule().fill(appState.settings.lyricsTextColor == .fromAlbum ? Color.white.opacity(0.22) : Color.clear))
                }
                .buttonStyle(.plain)

                ForEach(Self.colorSwatches, id: \.0) { mode, color in
                    let active = appState.settings.lyricsTextColor == mode
                    Button {
                        appState.settings.lyricsTextColor = mode
                    } label: {
                        Circle()
                            .fill(color)
                            .frame(width: 18, height: 18)
                            .overlay(Circle().stroke(active ? Color.pink : Color.white.opacity(0.28), lineWidth: active ? 2.5 : 1))
                    }
                    .buttonStyle(.plain)
                }
            }
        }

        GlassCard {
            Text("Expressive Font").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            Picker("Lyrics Font", selection: $appState.settings.lyricsFont) {
                Text("Random Expressive Mix").tag(LyricsFontPreset.randomMix)
                Divider()
                Text("Amsterdam (Calligraphy)").tag(LyricsFontPreset.amsterdam)
                Text("Beautiful People (Swash)").tag(LyricsFontPreset.beautifulPeople)
                Text("Beauty Mountains (Brush)").tag(LyricsFontPreset.beautyMountains)
                Text("Bite Chocolate (Script)").tag(LyricsFontPreset.biteChocolate)
                Text("Blackberry Jam (Brush)").tag(LyricsFontPreset.blackberryJam)
                Text("Border Wall (Street Display)").tag(LyricsFontPreset.borderWall)
                Text("Don't Click Me (Marker)").tag(LyricsFontPreset.dontClickMe)
                Divider()
                Text("SignPainter").tag(LyricsFontPreset.signPainter)
                Text("Snell Roundhand").tag(LyricsFontPreset.snellRoundhand)
                Text("Zapfino").tag(LyricsFontPreset.zapfino)
                Text("Didot Bold").tag(LyricsFontPreset.didotBold)
                Text("Marker Felt").tag(LyricsFontPreset.markerFelt)
                Text("Phosphate").tag(LyricsFontPreset.phosphate)
                Text("SF Rounded (Clean)").tag(LyricsFontPreset.systemRounded)
            }
            Text("Random Mix gives each word its own handcrafted script/display face (with clean Tamil fallback).").font(.caption).foregroundStyle(.white.opacity(0.60))

            Divider().overlay(.white.opacity(0.08))

            Text("Mood, Emojis & Interlude").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            Picker("No-Lyrics / Break Visual", selection: $appState.settings.lyricsInterludeVisual) {
                Text("Cherry Blossom (🌸)").tag(InterludeVisualMode.cherryBlossom)
                Text("Butterfly & Flower").tag(InterludeVisualMode.butterflyFlower)
                Text("Butterfly").tag(InterludeVisualMode.butterfly)
                Text("Blooming Flower").tag(InterludeVisualMode.bloomingFlower)
                Text("Music Notes").tag(InterludeVisualMode.classicNotes)
            }
            Toggle("Mix Contextual Emojis in Lyrics", isOn: $appState.settings.lyricsEmojiMix)
            if appState.settings.lyricsEmojiMix {
                Picker("Emoji Intensity", selection: $appState.settings.lyricsEmojiIntensity) {
                    Text("Subtle").tag(EmojiIntensity.subtle)
                    Text("Balanced").tag(EmojiIntensity.balanced)
                    Text("Lively").tag(EmojiIntensity.lively)
                }
                .pickerStyle(.segmented)
            }
            Toggle("Floating Ambient Sparkles & Mood Elements", isOn: $appState.settings.lyricsFloatingElements)

            Divider().overlay(.white.opacity(0.08))

            if appState.settings.lyricsStyle == .flyCamera {
                Text("Fly Camera Controls").font(.subheadline.bold()).foregroundStyle(.pink)
                Picker("Arrival Direction", selection: $appState.settings.flyCameraArrival) {
                    Text("Random Sides → Center").tag(FlyCameraArrivalMode.randomSidesToCenter)
                    Text("Z-Depth Tunnel").tag(FlyCameraArrivalMode.zDepthTunnel)
                    Text("Wide Random Wings").tag(FlyCameraArrivalMode.wideRandomWings)
                }
                GlassSliderRow(title: "Behind-Word Spacing", value: $appState.settings.flyCameraBehindLift, range: 0.0...0.60, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Behind-Word Opacity", value: $appState.settings.flyCameraBehindOpacity, range: 0.15...0.85, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Behind-Word Blur", value: $appState.settings.flyCameraBehindBlur, range: 0.0...1.50, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Through-Lens Pass Zoom", value: $appState.settings.flyCameraPassZoom, range: 0.40...1.80, format: "%.0f%%", multiplier: 100)
                Divider().overlay(.white.opacity(0.08))
            }

            Text(appState.settings.lyricsStyle == .flyCamera ? "Motion, Glow, Bounce & Stars" : "Fly-Through Depth & Motion").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            Toggle("Bouncy Landing Pop", isOn: $appState.settings.lyricsBounceEnabled)
            if appState.settings.lyricsBounceEnabled {
                GlassSliderRow(title: "Bounce Amount", value: $appState.settings.lyricsBounceAmount, range: 0.0...1.5, format: "%.0f%%", multiplier: 100)
            }
            GlassSliderRow(title: "Text Size", value: $appState.settings.lyricsFontSize, range: 24...72, format: "%.0fpt")
            GlassSliderRow(title: "Bloom / Glow Halo", value: $appState.settings.lyricsGlowHalo, range: 0...1.5, format: "%.0f%%", multiplier: 100)
            Toggle("Sweeplight Glow Wipe on Active Word", isOn: $appState.settings.lyricsSweepEnabled)
            if appState.settings.lyricsSweepEnabled {
                GlassSliderRow(title: "Sweeplight Intensity", value: $appState.settings.lyricsSweepIntensity, range: 0.0...1.50, format: "%.0f%%", multiplier: 100)
            }
            GlassSliderRow(title: "Motion Blur Strength", value: $appState.settings.lyricsMotionBlur, range: 0...2.0, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Shutter Exposure Trail", value: $appState.settings.lyricsShutterAngle, range: 0.15...1.50, format: "%.2fx")
            GlassSliderRow(title: "Star Flow Speed", value: $appState.settings.lyricsStarFlowSpeed, range: 0.0...3.0, format: "%.2fx")
            GlassSliderRow(title: "Star Particle Density", value: $appState.settings.lyricsStarDensity, range: 0.0...1.50, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(
                title: "Floating Bokeh Orbs",
                value: Binding(
                    get: { Double(appState.settings.lyricsBokehCount) },
                    set: { appState.settings.lyricsBokehCount = UInt32($0.rounded().clamped(to: 0...24)) }
                ),
                range: 0...24,
                format: "%.0f"
            )
            GlassSliderRow(
                title: "3rd Depth Word Chance",
                value: Binding(
                    get: { Double(appState.settings.lyricsThirdWordChance) },
                    set: { appState.settings.lyricsThirdWordChance = UInt32($0.rounded().clamped(to: 0...100)) }
                ),
                range: 0...100,
                format: "%.0f%%"
            )

            if appState.settings.lyricsStyle == .flyCamera || appState.settings.lyricsStyle == .flyThrough {
                Divider().overlay(Color.white.opacity(0.08))
                Text("Word Placement (X / Y Axis)")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(.white.opacity(0.88))
                GlassSliderRow(title: "Center Position X", value: $appState.settings.lyricsPosX, range: -0.40...0.40, format: "%+.0f%%", multiplier: 100)
                GlassSliderRow(title: "Center Position Y", value: $appState.settings.lyricsPosY, range: -0.40...0.40, format: "%+.0f%%", multiplier: 100)
                GlassSliderRow(title: "X-Axis Word Spread", value: $appState.settings.lyricsSpreadX, range: 0.0...1.50, format: "%.0f%%", multiplier: 100)
                GlassSliderRow(title: "Y-Axis Word Spread", value: $appState.settings.lyricsSpreadY, range: 0.0...1.50, format: "%.0f%%", multiplier: 100)
            }
            GlassSliderRow(title: "Star Warp Trails (On Move)", value: $appState.settings.lyricsStarStreaks, range: 0...1.5, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Scatter", value: $appState.settings.lyricsScatter, range: 0...1, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Tilt", value: $appState.settings.lyricsTilt, range: 0...1, format: "%.0f%%", multiplier: 100)
            HStack {
                Button("Reset Motion & Glow") {
                    appState.settings.lyricsFontSize = 42.0
                    appState.settings.lyricsGlowHalo = 0.85
                    appState.settings.lyricsSweepEnabled = true
                    appState.settings.lyricsSweepIntensity = 0.95
                    appState.settings.lyricsMotionBlur = 1.05
                    appState.settings.lyricsShutterAngle = 0.72
                    appState.settings.lyricsStarStreaks = 0.78
                    appState.settings.lyricsStarFlowSpeed = 1.0
                    appState.settings.lyricsStarDensity = 0.72
                    appState.settings.lyricsBokehCount = 8
                    appState.settings.lyricsThirdWordChance = 40
                    appState.settings.lyricsTranslationSize = 1.0
                    appState.settings.lyricsScatter = 0.58
                    appState.settings.lyricsTilt = 0.40
                    appState.settings.lyricsBounceEnabled = true
                    appState.settings.lyricsBounceAmount = 0.65
                    appState.settings.flyCameraArrival = .randomSidesToCenter
                    appState.settings.flyCameraBehindLift = 0.24
                    appState.settings.flyCameraBehindOpacity = 0.50
                    appState.settings.flyCameraBehindBlur = 0.75
                    appState.settings.lyricsPosX = 0.0
                    appState.settings.lyricsPosY = 0.0
                    appState.settings.lyricsSpreadX = 0.72
                    appState.settings.lyricsSpreadY = 0.62
                    appState.settings.flyCameraPassZoom = 1.25
                    appState.settings.coverBgBlur = 0.32
                    appState.settings.coverBgBrightness = 0.84
                    appState.settings.coverBgVignette = 0.30
                    appState.settings.coverBgRefraction = 0.35
                }
                .buttonStyle(.bordered)
                Spacer()
            }
            Toggle("Pictures (Soft Album Photo Layer)", isOn: $appState.settings.lyricsPictures)
            Toggle("Center Lyrics Alignment", isOn: $appState.settings.lyricsCentered)
            Toggle("Blur Inactive / Unsung Lines", isOn: $appState.settings.lyricsBlurUnsung)
            Toggle("Word-by-Word Rising Animation", isOn: $appState.settings.lyricsWordRise)
            Toggle("Show Translations (from ytm-rs)", isOn: $appState.settings.lyricsShowTranslations)
            Toggle("Show Romanization (from ytm-rs)", isOn: $appState.settings.lyricsShowRomanization)
            if appState.settings.lyricsShowTranslations || appState.settings.lyricsShowRomanization {
                GlassSliderRow(title: "Translation / Roman Text Size", value: $appState.settings.lyricsTranslationSize, range: 0.65...1.60, format: "%.0f%%", multiplier: 100)
            }
            GlassSliderRow(title: "Timing Offset", value: $appState.settings.lyricsOffsetSecs, range: -5...5, format: "%+.2fs")

            Divider().overlay(.white.opacity(0.08))

            Text("Where").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            Toggle("Open When Locked", isOn: $appState.settings.lyricsOpenWhenLocked)
            Toggle("On the Desktop (Full Wallpaper)", isOn: $appState.settings.lyricsOnDesktop)
        }
    }

    // MARK: - Ambient Light (Multi-Color 4-Stop Playback-Only Neon Ring)

    private struct NeonPalettePreset: Identifiable {
        let name: String
        let c1: UInt32
        let c2: UInt32
        let c3: UInt32
        let c4: UInt32
        var id: String { name }
    }

    private static let neonPresets: [NeonPalettePreset] = [
        NeonPalettePreset(name: "Aurora", c1: 0x00F5D4, c2: 0x00BBF9, c3: 0x9B5DE5, c4: 0xF15BB5),
        NeonPalettePreset(name: "Cyber Prism", c1: 0xFF2A85, c2: 0xFFB703, c3: 0x00E5FF, c4: 0x7209B7),
        NeonPalettePreset(name: "Sunset Ember", c1: 0xFF4D4D, c2: 0xFF9E00, c3: 0xFFD166, c4: 0xF72585),
        NeonPalettePreset(name: "Ultraviolet", c1: 0xB5179E, c2: 0x7209B7, c3: 0x4361EE, c4: 0x4CC9F0),
        NeonPalettePreset(name: "Biolume", c1: 0x06D6A0, c2: 0x118AB2, c3: 0x3A86FF, c4: 0x72EFDD),
        NeonPalettePreset(name: "Rose Gold", c1: 0xFF758F, c2: 0xFFB3C1, c3: 0xFFD166, c4: 0xC77DFF),
        NeonPalettePreset(name: "Candy Pop", c1: 0xFF5D8F, c2: 0xFFACC5, c3: 0x70D6FF, c4: 0xA0E8AF),
        NeonPalettePreset(name: "Fire & Ice", c1: 0xFF3366, c2: 0xFF9900, c3: 0x00D4FF, c4: 0x5E60CE),
    ]

    @ViewBuilder
    private var ambientGlowSection: some View {
        // Live mini MacBook notch bezel preview
        ZStack {
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(Color.black.opacity(0.90))
            BeatGlowMetalView(
                settings: appState.settings,
                palette: appState.palette,
                levels: appState.audioLevels,
                masterAlpha: appState.settings.beatGlow ? 1.0 : 0.15,
                notchWidthPx: 140,
                notchHeightPx: 26,
                backingScale: 1.0
            )
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            Text(appState.settings.beatGlow ? (appState.settings.glowOnlyWhenPlaying ? "Ambient Ring · ON while music plays" : "Ambient Ring Active") : "Ambient Ring OFF")
                .font(.caption.bold())
                .foregroundStyle(.white.opacity(0.75))
        }
        .frame(height: 124)

        GlassCard {
            Toggle("Enable Screen-Edge Ambient Light (Neon Ring)", isOn: $appState.settings.beatGlow)
            Toggle("Turn On ONLY While Music Plays", isOn: $appState.settings.glowOnlyWhenPlaying)
            Toggle("Sync to Music Beat (Requires Audio Capture)", isOn: $appState.settings.glowSyncToMusic)

            Picker("Glow Style", selection: $appState.settings.beatGlowStyle) {
                Text("Neon Ring").tag(BeatGlowStyle.neonRing)
                Text("Soft Rim").tag(BeatGlowStyle.softRim)
                Text("Edge Aura").tag(BeatGlowStyle.edgeAura)
                Text("Pulse Bars").tag(BeatGlowStyle.pulseBars)
                Text("Corner Bloom").tag(BeatGlowStyle.cornerBloom)
                Text("Prism Rim").tag(BeatGlowStyle.prismRim)
                Text("Calm Ambient").tag(BeatGlowStyle.calmAmbient)
            }

            Picker("Smooth Motion", selection: $appState.settings.glowMotion) {
                Text("Calm Flow (Recommended)").tag(GlowMotion.calmFlow)
                Text("Steady").tag(GlowMotion.steady)
                Text("Orbit").tag(GlowMotion.orbit)
                Text("Wave").tag(GlowMotion.wave)
                Text("Breathe").tag(GlowMotion.breathe)
                Text("Heartbeat").tag(GlowMotion.heartbeat)
                Text("Reactive (Audio)").tag(GlowMotion.reactive)
            }
        }

        GlassCard {
            Text("Colors & Multi-Color Perimeter").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.90))
            Toggle("4-Color Spectrum Gradient (vs 2-Tone)", isOn: $appState.settings.glowMultiColor)

            Picker("Color Source", selection: $appState.settings.glowOwnColors) {
                Text("From Album (4 Vibrant Tones)").tag(false)
                Text("Custom Multi-Color Palette").tag(true)
            }
            .pickerStyle(.segmented)

            if !appState.settings.glowOwnColors {
                HStack(spacing: 10) {
                    Text("Live Album Spectrum:")
                        .font(.caption)
                        .foregroundStyle(.white.opacity(0.7))
                    albumSwatchCircle(appState.palette.primary)
                    albumSwatchCircle(appState.palette.secondary)
                    albumSwatchCircle(appState.palette.accent)
                    if appState.settings.glowMultiColor {
                        albumSwatchCircle(appState.palette.quaternary)
                    }
                    Spacer()
                }
                .padding(.top, 2)
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 112), spacing: 8)], spacing: 8) {
                    ColorPicker("Color 1", selection: hexColorBinding(get: { appState.settings.glowFirstRgb }, set: { appState.settings.glowFirstRgb = $0 }))
                    ColorPicker("Color 2", selection: hexColorBinding(get: { appState.settings.glowSecondRgb }, set: { appState.settings.glowSecondRgb = $0 }))
                    if appState.settings.glowMultiColor {
                        ColorPicker("Color 3", selection: hexColorBinding(get: { appState.settings.glowThirdRgb }, set: { appState.settings.glowThirdRgb = $0 }))
                        ColorPicker("Color 4", selection: hexColorBinding(get: { appState.settings.glowFourthRgb }, set: { appState.settings.glowFourthRgb = $0 }))
                    }
                }
            }

            Divider().overlay(.white.opacity(0.08))

            Text("4-Color Neon Presets").font(.caption.bold()).foregroundStyle(.white.opacity(0.75))
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4), spacing: 8) {
                ForEach(Self.neonPresets) { preset in
                    let isSelected = appState.settings.glowOwnColors
                        && appState.settings.glowFirstRgb == preset.c1
                        && appState.settings.glowSecondRgb == preset.c2
                        && appState.settings.glowThirdRgb == preset.c3
                        && appState.settings.glowFourthRgb == preset.c4
                    Button {
                        appState.settings.glowOwnColors = true
                        appState.settings.glowMultiColor = true
                        appState.settings.glowFirstRgb = preset.c1
                        appState.settings.glowSecondRgb = preset.c2
                        appState.settings.glowThirdRgb = preset.c3
                        appState.settings.glowFourthRgb = preset.c4
                    } label: {
                        HStack(spacing: 6) {
                            LinearGradient(
                                colors: [rgbToColor(preset.c1), rgbToColor(preset.c2), rgbToColor(preset.c3), rgbToColor(preset.c4)],
                                startPoint: .leading,
                                endPoint: .trailing
                            )
                            .frame(width: 24, height: 14)
                            .clipShape(Capsule())
                            Text(preset.name)
                                .font(.caption2.weight(.semibold))
                                .lineLimit(1)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                        .background(
                            RoundedRectangle(cornerRadius: 8, style: .continuous)
                                .fill(isSelected ? Color.pink.opacity(0.35) : Color.white.opacity(0.07))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                                        .stroke(isSelected ? Color.pink : Color.white.opacity(0.08), lineWidth: 1)
                                )
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }

        GlassCard {
            Text("Shape & Placement").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.90))
            GlassSliderRow(title: "Thickness", value: $appState.settings.glowThickness, range: 4...64, format: "%.0fpt")
            GlassSliderRow(title: "Soft Reach", value: $appState.settings.glowSoftReach, range: 0.15...1.0, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Brightness", value: $appState.settings.glowBrightness, range: 0.1...2.0, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Corner Radius", value: $appState.settings.glowCornerRadius, range: 0...48, format: "%.0fpt")
            GlassSliderRow(title: "Screen Inset", value: $appState.settings.glowRingInset, range: 0...24, format: "%.0fpt")
            GlassSliderRow(title: "Core Sharpness", value: $appState.settings.glowCoreSharpness, range: 0.1...1.0, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Motion Speed", value: $appState.settings.liveSpeed, range: 0.2...2.5, format: "%.2fx")
            GlassSliderRow(title: "Beat Reaction Strength", value: $appState.settings.liveReaction, range: 0.0...2.0, format: "%.0f%%", multiplier: 100)

            Toggle("Hug MacBook Hardware Notch Contour", isOn: $appState.settings.glowHugNotch)
            if appState.settings.glowHugNotch {
                GlassSliderRow(title: "Notch Cutout Width Fine-Tune", value: $appState.settings.glowNotchWidthOffset, range: -40...40, format: "%+.0fpt")
                GlassSliderRow(title: "Notch Cutout Height Fine-Tune", value: $appState.settings.glowNotchHeightOffset, range: -20...20, format: "%+.0fpt")
            }
            Toggle("Keep Calm Glow When Idle", isOn: $appState.settings.glowCalmWhenIdle)
            Toggle("Render on All Displays", isOn: $appState.settings.glowAllDisplays)
            Toggle("Active on Lock Screen", isOn: $appState.settings.glowOnLock)
        }
    }

    // MARK: - Lock Screen

    @ViewBuilder
    private var lockScreenSection: some View {
        GlassCard {
            HStack {
                Text("Shows kinetic lyrics & Ambient Glow cleanly on macOS Lock Screen.")
                    .font(.callout).foregroundStyle(.white.opacity(0.78))
                Spacer()
                Button("Preview Lock Screen") {
                    LockScreenController.shared.showPreview()
                }
                .buttonStyle(.borderedProminent)
                .tint(.pink)
            }
        }

        GlassCard {
            Toggle("Player on Lock Screen while Music Plays", isOn: $appState.settings.lockScreen)
            Toggle("Open Full-Screen Lyrics on Lock Screen", isOn: $appState.settings.lockLyricsOpen)
            Picker("Glass Style", selection: $appState.settings.lockGlass) {
                Text("Liquid").tag(LockGlass.liquid)
                Text("Frosted").tag(LockGlass.frosted)
                Text("Dark").tag(LockGlass.dark)
            }
            .pickerStyle(.segmented)

            Picker("Clock Typography", selection: $appState.settings.lockClockFont) {
                Text("Breeze").tag(LockClockFont.breeze)
                Text("Crown").tag(LockClockFont.crown)
                Text("Fall").tag(LockClockFont.fall)
                Text("Flow").tag(LockClockFont.flow)
                Text("Fog").tag(LockClockFont.fog)
                Text("Gust").tag(LockClockFont.gust)
                Text("Petal").tag(LockClockFont.petal)
            }

            Picker("Live Shader Scene", selection: $appState.settings.liveScene) {
                Text("Aurora").tag(LiveSceneKind.aurora)
                Text("Silk").tag(LiveSceneKind.silk)
                Text("Tide").tag(LiveSceneKind.tide)
                Text("Ink Bloom").tag(LiveSceneKind.inkBloom)
                Text("Kaleidoscope").tag(LiveSceneKind.kaleidoscope)
                Text("Marble").tag(LiveSceneKind.marble)
                Text("Meadow").tag(LiveSceneKind.meadow)
                Text("Moon Sea").tag(LiveSceneKind.moonSea)
                Text("Rain").tag(LiveSceneKind.rain)
                Text("Snow").tag(LiveSceneKind.snow)
            }

            GlassSliderRow(title: "Live Shader Speed", value: $appState.settings.liveSpeed, range: 0.2...2.5, format: "%.2fx")
            GlassSliderRow(title: "Audio Reaction Strength", value: $appState.settings.liveReaction, range: 0.0...2.0, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Card Height Lift", value: $appState.settings.lockPlayerLift, range: 0...1, format: "%.0f%%", multiplier: 100)
            GlassSliderRow(title: "Card Size", value: $appState.settings.lockPlayerSize, range: 0.75...1.35, format: "%.2fx")
            Toggle("Animated Covers", isOn: $appState.settings.lockMotionCovers)
            Toggle("Spinning Vinyl Disc", isOn: $appState.settings.lockRecordDisc)
            Toggle("Lock Sound", isOn: $appState.settings.lockSounds)
            Toggle("Unlock Sound", isOn: $appState.settings.unlockSound)
        }
    }

    // MARK: - Notch Island

    @ViewBuilder
    private var islandSection: some View {
        GlassCard {
            Toggle("Enable Notch Island", isOn: $appState.settings.islandEnabled)
            Picker("Surface", selection: $appState.settings.islandLook) {
                Text("Black").tag(IslandLook.black)
                Text("Glass").tag(IslandLook.glass)
            }
            .pickerStyle(.segmented)
            if appState.settings.islandLook == .glass {
                GlassSliderRow(title: "Glass Dark Tint", value: $appState.settings.glassTint, range: 0...1, format: "%.0f%%", multiplier: 100)
            }
            Picker("Shape", selection: $appState.settings.islandShape) {
                Text("Classic").tag(IslandShapeChoice.classic)
                Text("Floating").tag(IslandShapeChoice.floating)
            }
            .pickerStyle(.segmented)
            if appState.settings.islandShape == .floating {
                GlassSliderRow(title: "Floating Top Gap", value: $appState.settings.floatGap, range: 4...28, format: "%.0fpt")
            }
            GlassSliderRow(title: "Island Scale", value: $appState.settings.islandScale, range: 0.75...1.4, format: "%.2fx")
            Toggle("Prefer Built-in Notch Display", isOn: $appState.settings.islandOnMain)
            Toggle("Float Above Fullscreen Apps", isOn: $appState.settings.islandOnTop)
            Toggle("Simulate Notch on external/non-notch screens", isOn: $appState.settings.simulateNotch)
            Toggle("Expand on Hover", isOn: $appState.settings.expandOnHover)
            GlassSliderRow(title: "Hover Speed", value: $appState.settings.hoverSpeed, range: 0.08...1.2, format: "%.2fs")
            Toggle("Show Like Button in Island", isOn: $appState.settings.likeButton)
            Toggle("Track Browser & YouTube Media", isOn: $appState.settings.browserVideos)
        }
    }

    // MARK: - ytm-rs & Performance

    @ViewBuilder
    private var ytmRsPerfSection: some View {
        GlassCard {
            HStack(spacing: 10) {
                Circle()
                    .fill(LyricsService.shared.hasYtmRsSupportFolder ? Color.green : Color.orange)
                    .frame(width: 10, height: 10)
                VStack(alignment: .leading, spacing: 2) {
                    Text(LyricsService.shared.hasYtmRsSupportFolder ? "ytm-rs Connected (app.ron + lyrics_cache/*.json.gz)" : "ytm-rs Ready (YouTube + LRCLIB active)")
                        .font(.headline).foregroundStyle(.white)
                    Text("Matches active queue sessions from io.github.grapedjuice.ytm-rs, Safari/Chrome YouTube, Spotify & Apple Music.")
                        .font(.caption).foregroundStyle(.white.opacity(0.68))
                }
            }
            Toggle("Catch rich lyrics from ytm-rs cache", isOn: $appState.settings.ytmRsIntegration)
        }

        GlassCard {
            Text("Rust + GPU Efficiency").font(.subheadline.bold()).foregroundStyle(.white.opacity(0.88))
            Text("Video wallpaper runs through hardware VideoToolbox and auto-pauses when faded into lyrics. Ambient Ring shaders sleep at 0 FPS when paused and skip audio-tap CPU overhead unless Beat Sync is explicitly enabled.")
                .font(.caption)
                .foregroundStyle(.white.opacity(0.68))

            Picker("Frame Rate", selection: $appState.settings.ecoFps) {
                Text("Eco 30fps").tag(UInt32(30))
                Text("Smooth 60fps").tag(UInt32(60))
                Text("ProMotion 120fps").tag(UInt32(120))
            }
            .pickerStyle(.segmented)

            Toggle("Keep Display Awake While Lyrics Open", isOn: $appState.settings.lyricsKeepScreenOn)

            Divider().overlay(.white.opacity(0.08))

            HStack {
                Text("Restore all controls, Dock settings, and shader tunings to factory defaults.")
                    .font(.caption)
                    .foregroundStyle(.white.opacity(0.65))
                Spacer()
                Button("Reset All Defaults") {
                    appState.resetAllSettingsToDefaults()
                }
                .buttonStyle(.bordered)
            }
        }
    }

    private func albumSwatchCircle(_ c: RgbColor) -> some View {
        Circle()
            .fill(Color(red: Double(c.r), green: Double(c.g), blue: Double(c.b)))
            .frame(width: 18, height: 18)
            .overlay(Circle().stroke(.white.opacity(0.25), lineWidth: 1))
    }

    private func rgbToColor(_ hex: UInt32) -> Color {
        Color(
            red: Double((hex >> 16) & 0xFF) / 255.0,
            green: Double((hex >> 8) & 0xFF) / 255.0,
            blue: Double(hex & 0xFF) / 255.0
        )
    }

    private func hexColorBinding(get: @escaping () -> UInt32, set: @escaping (UInt32) -> Void) -> Binding<Color> {
        Binding(
            get: { rgbToColor(get()) },
            set: { newColor in
                let ns = NSColor(newColor).usingColorSpace(.deviceRGB) ?? .white
                let r = UInt32((ns.redComponent * 255).rounded().clamped(to: 0...255))
                let g = UInt32((ns.greenComponent * 255).rounded().clamped(to: 0...255))
                let b = UInt32((ns.blueComponent * 255).rounded().clamped(to: 0...255))
                set((r << 16) | (g << 8) | b)
            }
        )
    }
}

private struct GlassCard<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            content()
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(Color.white.opacity(0.07))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.white.opacity(0.10), lineWidth: 1))
        )
    }
}

private struct GlassSliderRow: View {
    let title: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    let format: String
    var multiplier: Double = 1.0

    var body: some View {
        HStack {
            Text(title).font(.callout).foregroundStyle(.white.opacity(0.88))
            Spacer()
            Slider(value: $value, in: range).frame(width: 220).tint(.pink)
            Text(String(format: format, value * multiplier))
                .font(.caption.monospacedDigit())
                .foregroundStyle(.white.opacity(0.75))
                .frame(width: 58, alignment: .trailing)
        }
    }
}

private extension Comparable {
    func clamped(to limits: ClosedRange<Self>) -> Self {
        min(max(self, limits.lowerBound), limits.upperBound)
    }
}
