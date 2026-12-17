import AppKit
import SwiftUI

/// Viewport-locked 60/120fps Kinetic Lyrics stage.
/// Guarantees dead-center placement (`GeometryReader`-bounded), smooth Z-depth Fly-Through motion blur,
/// pinpoint Metal stardust, and seeded inline/trailing random aesthetic emojis.
struct KineticLyricsStageView: View {
    @EnvironmentObject var appState: NeedleAppState
    let compactMode: Bool
    let isWallpaperMode: Bool
    let isLockMode: Bool
    let isPreviewBanner: Bool

    var body: some View {
        let s = appState.settings
        let fps = Double(min(Int(s.ecoFps), 120))
        let hasActiveMedia = isPreviewBanner || appState.currentTrack != nil

        GeometryReader { geo in
            ZStack {
                BackdropStageView(
                    backdrop: compactMode ? .aura : s.lyricsBackdrop,
                    liveScene: s.liveScene,
                    liveSpeed: s.liveSpeed,
                    liveReaction: s.liveReaction,
                    syncToMusic: s.glowSyncToMusic,
                    picturesEnabled: !compactMode && s.lyricsPictures,
                    floatingElements: !compactMode && s.lyricsFloatingElements,
                    scatter: s.lyricsScatter,
                    rushFactor: 0.0,
                    starStreaks: compactMode ? 0.35 : s.lyricsStarStreaks,
                    starFlowSpeed: compactMode ? 0.65 : s.lyricsStarFlowSpeed,
                    starDensity: compactMode ? 0.45 : s.lyricsStarDensity,
                    coverBlur: s.coverBgBlur,
                    coverBrightness: s.coverBgBrightness,
                    coverVignette: s.coverBgVignette,
                    coverRefraction: s.coverBgRefraction,
                    ecoFps: Int(fps),
                    palette: appState.palette,
                    levels: appState.audioLevels,
                    artwork: appState.artworkImage,
                    progress: appState.lyricFrame.lineProgress,
                    viewportSize: geo.size
                )
                .frame(width: geo.size.width, height: geo.size.height)

                Group {
                    if isPreviewBanner {
                        PreviewStageContent(settings: s, palette: appState.palette, viewportSize: geo.size)
                    } else if !hasActiveMedia {
                        emptyIdleView
                    } else if appState.lyricsLoading {
                        loadingView
                    } else if let doc = appState.lyricsDoc {
                        if doc.isInstrumental {
                            InstrumentalDotsView(
                                levels: appState.audioLevels,
                                palette: appState.palette,
                                isSyncing: s.glowSyncToMusic,
                                mode: s.lyricsInterludeVisual,
                                isCompact: compactMode
                            )
                        } else if doc.lines.isEmpty {
                            noLyricsView
                        } else if s.lyricsStyle == .lines && doc.isSynced {
                            ScrollingLinesStage(doc: doc, compactMode: compactMode, isWallpaperMode: isWallpaperMode)
                        } else if doc.isSynced {
                            ContinuousKineticStage(
                                doc: doc,
                                chunks: appState.flyChunks,
                                compactMode: compactMode,
                                isWallpaperMode: isWallpaperMode,
                                isLockMode: isLockMode,
                                fps: fps,
                                viewportSize: geo.size
                            )
                        } else {
                            PlainLyricsScrollStage(doc: doc, compactMode: compactMode)
                        }
                    } else {
                        noLyricsView
                    }
                }
                .frame(width: geo.size.width, height: geo.size.height, alignment: .center)
            }
            .frame(width: geo.size.width, height: geo.size.height)
            .clipped()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var emptyIdleView: some View {
        VStack(spacing: 8) {
            Image(systemName: "quote.bubble")
                .font(.system(size: compactMode ? 20 : 34))
                .foregroundStyle(.white.opacity(0.60))
            Text("Play a song in ytm-rs, YouTube, Spotify, or Apple Music")
                .font(.system(size: compactMode ? 11 : 15, weight: .medium, design: .rounded))
                .foregroundStyle(.white.opacity(0.78))
                .multilineTextAlignment(.center)
        }
        .padding()
    }

    private var loadingView: some View {
        VStack(spacing: 8) {
            ProgressView().controlSize(.small).tint(.white)
            Text("Catching synced lyrics...")
                .font(.system(size: compactMode ? 11 : 14, weight: .medium))
                .foregroundStyle(.white.opacity(0.72))
        }
    }

    private var noLyricsView: some View {
        let s = appState.settings
        let isPlaying = appState.currentTrack?.isPlaying == true
        return Group {
            if isPlaying || s.lyricsInterludeVisual != .classicNotes {
                InstrumentalDotsView(
                    levels: appState.audioLevels,
                    palette: appState.palette,
                    isSyncing: s.glowSyncToMusic,
                    mode: s.lyricsInterludeVisual,
                    isCompact: compactMode,
                    caption: (isWallpaperMode || compactMode) ? nil : (appState.currentTrack?.title ?? nil)
                )
            } else {
                let fg = lyricsForegroundColor(mode: s.lyricsTextColor, backdrop: s.lyricsBackdrop, palette: appState.palette)
                Text("No lyrics for this song")
                    .font(.system(size: compactMode ? 12 : 18, weight: .semibold, design: .rounded))
                    .foregroundStyle(fg.opacity(0.84))
            }
        }
        .padding()
    }
}

// MARK: - Backdrop Layer Strictly Bounded to Viewport (Fixes Center Alignment Bug)

struct BackdropStageView: View {
    let backdrop: LyricsBackdropMode
    let liveScene: LiveSceneKind
    let liveSpeed: Double
    let liveReaction: Double
    let syncToMusic: Bool
    let picturesEnabled: Bool
    let floatingElements: Bool
    let scatter: Double
    var rushFactor: Double = 0.35
    var starStreaks: Double = 0.78
    var starFlowSpeed: Double = 1.0
    var starDensity: Double = 0.72
    var coverBlur: Double = 0.32
    var coverBrightness: Double = 0.84
    var coverVignette: Double = 0.30
    var coverRefraction: Double = 0.35
    let ecoFps: Int
    let palette: ColorPalette
    let levels: AudioLevels
    let artwork: NSImage?
    let progress: Double
    var viewportSize: CGSize = CGSize(width: 1440, height: 900)

    var body: some View {
        let w = max(viewportSize.width, 64)
        let h = max(viewportSize.height, 64)

        ZStack {
            switch backdrop {
            case .black:
                Color.black
            case .white:
                Color(white: 0.96)
            case .cover:
                if let artwork {
                    CoverLiquidGlassMetalView(
                        artwork: artwork,
                        ecoFps: ecoFps,
                        blurAmount: coverBlur,
                        brightness: coverBrightness,
                        vignetteAmount: coverVignette,
                        refractionStrength: coverRefraction
                    )
                    .frame(width: w, height: h)
                    .clipped()
                } else {
                    Color.black
                }
            case .aura:
                LyricsBackdropMetalView(
                    palette: palette,
                    levels: levels,
                    progress: progress,
                    particleDensity: floatingElements ? starDensity : min(starDensity, 0.35),
                    scatterAmount: scatter,
                    rushFactor: rushFactor,
                    starStreaks: starStreaks,
                    starFlowSpeed: starFlowSpeed,
                    ecoFps: ecoFps
                )
            case .live:
                LiveSceneMetalView(
                    scene: liveScene,
                    speed: liveSpeed,
                    reaction: liveReaction,
                    palette: palette,
                    levels: levels,
                    ecoFps: ecoFps,
                    syncToMusic: syncToMusic
                )
            }

            if picturesEnabled && backdrop != .white && backdrop != .cover, let artwork {
                Image(nsImage: artwork)
                    .resizable()
                    .aspectRatio(contentMode: .fill)
                    .frame(width: w, height: h)
                    .blur(radius: 9)
                    .opacity(0.30)
                    .mask(
                        RadialGradient(
                            colors: [.white, .white.opacity(0.75), .clear],
                            center: .center,
                            startRadius: min(w, h) * 0.14,
                            endRadius: max(w, h) * 0.62
                        )
                    )
                    .clipped()
            }
        }
        .frame(width: w, height: h)
        .clipped()
    }
}

// MARK: - Live Settings Preview Banner ("Turn the lights down low · Stay until the morning")

private struct PreviewStageContent: View {
    let settings: NeedleSettings
    let palette: ColorPalette
    let viewportSize: CGSize

    private static let loopDuration: Double = 9.4
    private static let sampleDoc: LyricsDocument = parseLrc(
        lrcText: """
        [00:00.00]<00:00.00>Turn <00:00.38>the <00:00.74>lights <00:01.14>down <00:01.58>low
        [00:02.15]<00:02.15>Let <00:02.52>the <00:02.86>needle <00:03.32>find <00:03.72>the <00:04.06>song
        [00:04.65]<00:04.65>Every <00:05.12>word <00:05.58>arrives <00:06.10>on <00:06.50>time
        [00:07.15]<00:07.15>Stay <00:07.60>until <00:08.08>the <00:08.50>morning
        """,
        durationSecs: loopDuration
    )

    var body: some View {
        let chunks = buildFlyChunks(
            doc: Self.sampleDoc,
            emojiMix: settings.lyricsEmojiMix,
            intensity: settings.lyricsEmojiIntensity
        )
        if settings.lyricsStyle == .flyThrough || settings.lyricsStyle == .flyCamera || settings.lyricsStyle == .bigWords || settings.lyricsStyle == .zoom {
            FlyThroughNodesCanvas(
                chunks: chunks,
                elapsedProvider: { Date().timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: Self.loopDuration) },
                isPlaying: true,
                settings: settings,
                palette: palette,
                viewportSize: viewportSize,
                isCompact: true,
                isLockMode: false,
                isWallpaperMode: false
            )
        } else {
            TimelineView(.animation(minimumInterval: 1.0 / 60.0)) { tl in
                let elapsed = tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: Self.loopDuration)
                let frame = computeLyricFrame(doc: Self.sampleDoc, positionSecs: elapsed)
                let idx = frame.activeLineIndex.map(Int.init) ?? 0
                let activeLine = Self.sampleDoc.lines.indices.contains(idx) ? Self.sampleDoc.lines[idx].text : "Stay until the morning"
                StyledSinglePhraseCanvas(
                    prevText: idx > 0 ? Self.sampleDoc.lines[idx - 1].text : "",
                    activeText: activeLine,
                    nextText: Self.sampleDoc.lines.indices.contains(idx + 1) ? Self.sampleDoc.lines[idx + 1].text : "",
                    words: frame.activeWords,
                    lineProgress: frame.lineProgress,
                    fx: analyzeLyricLineFx(text: activeLine, intensity: settings.lyricsEmojiMix ? settings.lyricsEmojiIntensity : .off),
                    inlineEmoji: chunks.first(where: { elapsed >= $0.startSecs && elapsed <= $0.endSecs })?.trailingEmoji ?? "✨",
                    settings: settings,
                    palette: palette,
                    time: tl.date.timeIntervalSinceReferenceDate,
                    baseSize: 28,
                    isCompact: true
                )
            }
        }
    }
}

// MARK: - Full 60/120fps Continuous Playback Stage (Zero Stutter + Dead-Center Lock)

private struct ContinuousKineticStage: View {
    @EnvironmentObject var appState: NeedleAppState
    let doc: LyricsDocument
    let chunks: [FlyWordChunk]
    let compactMode: Bool
    let isWallpaperMode: Bool
    let isLockMode: Bool
    let fps: Double
    let viewportSize: CGSize

    var body: some View {
        let s = appState.settings
        let isPlaying = appState.currentTrack?.isPlaying == true
        let activeFps = isPlaying ? max(fps, 30.0) : 2.0

        if s.lyricsStyle == .flyThrough || s.lyricsStyle == .flyCamera || s.lyricsStyle == .bigWords || s.lyricsStyle == .zoom {
            ZStack {
                FlyThroughNodesCanvas(
                    chunks: chunks,
                    elapsedProvider: { appState.continuousPositionSecs(at: Date()) },
                    isPlaying: isPlaying,
                    settings: s,
                    palette: appState.palette,
                    viewportSize: viewportSize,
                    isCompact: compactMode,
                    isLockMode: isLockMode,
                    isWallpaperMode: isWallpaperMode
                )

                TimelineView(.animation(minimumInterval: isPlaying ? 0.25 : 1.0)) { tl in
                    let elapsed = appState.continuousPositionSecs(at: tl.date)
                    let frame = computeLyricFrame(doc: doc, positionSecs: elapsed)
                    let activeIdx = frame.activeLineIndex.map(Int.init) ?? 0
                    let activeLine = doc.lines.indices.contains(activeIdx) ? doc.lines[activeIdx] : nil

                    if frame.isInstrumentalBreak || activeLine?.isInstrumental == true {
                        InstrumentalDotsView(
                            levels: appState.audioLevels,
                            palette: appState.palette,
                            isSyncing: s.glowSyncToMusic,
                            mode: s.lyricsInterludeVisual,
                            isCompact: compactMode
                        )
                    } else if let activeLine {
                        TranslationRomanOverlay(
                            line: activeLine,
                            settings: s,
                            palette: appState.palette,
                            isWallpaperMode: isWallpaperMode
                        )
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                        .padding(.bottom, isWallpaperMode ? 84 : 28)
                    }
                }
            }
            .frame(width: viewportSize.width, height: viewportSize.height, alignment: .center)
        } else {
            TimelineView(.animation(minimumInterval: 1.0 / activeFps)) { tl in
                let elapsed = appState.continuousPositionSecs(at: tl.date)
                let frame = computeLyricFrame(doc: doc, positionSecs: elapsed)
                let activeIdx = frame.activeLineIndex.map(Int.init) ?? 0
                let activeLine = doc.lines.indices.contains(activeIdx) ? doc.lines[activeIdx] : nil

                if frame.isInstrumentalBreak || activeLine?.isInstrumental == true {
                    InstrumentalDotsView(
                        levels: appState.audioLevels,
                        palette: appState.palette,
                        isSyncing: s.glowSyncToMusic,
                        mode: s.lyricsInterludeVisual,
                        isCompact: compactMode
                    )
                } else {
                    let prevText = activeIdx > 0 && doc.lines.indices.contains(activeIdx - 1) ? doc.lines[activeIdx - 1].text : ""
                    let nextText = doc.lines.indices.contains(activeIdx + 1) ? doc.lines[activeIdx + 1].text : ""
                    let activeChunk = chunks.last(where: { elapsed >= $0.startSecs && elapsed <= $0.endSecs + 0.35 })
                    let inlineEmoji = activeChunk?.trailingEmoji.isEmpty == false
                        ? (activeChunk?.trailingEmoji ?? "")
                        : (activeChunk?.betweenEmoji ?? "")
                    let baseFont = compactMode ? 22.0 : (isWallpaperMode ? max(s.lyricsFontSize * 1.18, 48.0) : s.lyricsFontSize)

                    let enterBlur = frame.lineProgress < 0.14 ? (1.0 - frame.lineProgress / 0.14) : 0.0
                    let exitBlur = frame.lineProgress > 0.88 ? ((frame.lineProgress - 0.88) / 0.12) : 0.0
                    let transBlur = CGFloat(max(enterBlur, exitBlur) * min(s.lyricsMotionBlur, 2.0) * 4.2)

                    VStack(spacing: isWallpaperMode ? 16 : 8) {
                        StyledSinglePhraseCanvas(
                            prevText: prevText,
                            activeText: activeLine?.text ?? "",
                            nextText: nextText,
                            words: frame.activeWords,
                            lineProgress: frame.lineProgress,
                            fx: appState.lineFxMap[activeIdx],
                            inlineEmoji: inlineEmoji,
                            settings: s,
                            palette: appState.palette,
                            time: tl.date.timeIntervalSinceReferenceDate,
                            baseSize: baseFont,
                            isCompact: compactMode
                        )
                        if let activeLine {
                            TranslationRomanOverlay(line: activeLine, settings: s, palette: appState.palette, isWallpaperMode: isWallpaperMode)
                        }
                    }
                    .blur(radius: transBlur)
                    .animation(.easeOut(duration: 0.22), value: activeIdx)
                    .padding(.horizontal, compactMode ? 14 : 44)
                    .offset(y: isLockMode ? -18 : 0)
                }
            }
            .frame(width: viewportSize.width, height: viewportSize.height, alignment: .center)
        }
    }
}

// MARK: - Metal GPU Fly-Through Stage (`z > 0` wings -> `(0,0)` Dead Center -> `z < 0` Directional Shutter Blur)

private struct FlyThroughNodesCanvas: View {
    let chunks: [FlyWordChunk]
    let elapsedProvider: () -> Double
    let isPlaying: Bool
    let settings: NeedleSettings
    let palette: ColorPalette
    let viewportSize: CGSize
    let isCompact: Bool
    let isLockMode: Bool
    let isWallpaperMode: Bool

    var body: some View {
        let fg = lyricsForegroundColor(mode: settings.lyricsTextColor, backdrop: settings.lyricsBackdrop, palette: palette)
        let accent = lyricsAccentColor(palette: palette)
        let isLightBackdrop = settings.lyricsBackdrop == .white
        let heroTextColor: Color = (settings.lyricsTextColor == .fromAlbum && !isLightBackdrop)
            ? Color(
                red: Double(palette.primary.r) * 0.45 + 0.55,
                green: Double(palette.primary.g) * 0.36 + 0.46,
                blue: Double(palette.primary.b) * 0.30 + 0.34
            )
            : fg
        let upcomingTextColor: Color = isLightBackdrop ? .black : .white
        let bloomColor: Color = accent

        FlyThroughMetalView(
            chunks: chunks,
            elapsedProvider: elapsedProvider,
            isPlaying: isPlaying,
            settings: settings,
            palette: palette,
            viewportSize: viewportSize,
            isCompact: isCompact,
            isLockMode: isLockMode,
            isWallpaperMode: isWallpaperMode,
            heroColor: heroTextColor,
            mutedColor: upcomingTextColor,
            bloomColor: bloomColor
        )
        .frame(width: viewportSize.width, height: viewportSize.height)
    }
}

// MARK: - Other Expressive Styles (`EmojiPop`, `Lens`, `Stars`, `Terminal`, `Chrome`, `Collage`, etc.)

private struct StyledSinglePhraseCanvas: View {
    let prevText: String
    let activeText: String
    let nextText: String
    let words: [WordProgress]
    let lineProgress: Double
    let fx: LyricLineFx?
    let inlineEmoji: String
    let settings: NeedleSettings
    let palette: ColorPalette
    let time: Double
    let baseSize: Double
    let isCompact: Bool

    var body: some View {
        let fg = lyricsForegroundColor(mode: settings.lyricsTextColor, backdrop: settings.lyricsBackdrop, palette: palette)
        let accent = lyricsAccentColor(palette: palette)
        let tiltDeg = settings.lyricsTilt * 12.0
        let activeWords = words.isEmpty
            ? activeText.split(separator: " ").map { WordProgress(text: String($0), progress: lineProgress, isBg: false) }
            : words
        let shownEmoji = settings.lyricsEmojiMix ? (inlineEmoji.isEmpty ? (fx?.primaryEmoji ?? "") : inlineEmoji) : ""

        let bounce = settings.lyricsBounceEnabled ? settings.lyricsBounceAmount : 0.0
        let fontPreset = settings.lyricsFont
        let glowHalo = settings.lyricsGlowHalo
        let wordSeed = UInt32(abs(activeText.hashValue) & 0xFFFF)

        switch settings.lyricsStyle {
        case .emojiPop:
            HStack(spacing: isCompact ? 8 : 18) {
                if settings.lyricsEmojiMix, let extra = fx?.accentEmojis.first, !extra.isEmpty {
                    Text(extra)
                        .font(.system(size: CGFloat(baseSize * 0.88)))
                        .rotationEffect(.degrees(-8 + 10 * sin(time * 2.4)))
                }
                ActiveWordsFlowView(words: activeWords, fontSize: baseSize * 1.05, fg: fg, accent: accent, wordRise: true, style: .emojiPop, bounceStrength: bounce, fontPreset: fontPreset, glowHalo: glowHalo, baseSeed: wordSeed)
                if !shownEmoji.isEmpty {
                    Text(shownEmoji)
                        .font(.system(size: CGFloat(baseSize * 1.08)))
                        .scaleEffect(1.0 + 0.16 * abs(sin(time * 2.8)))
                        .rotationEffect(.degrees(8 * cos(time * 2.1)))
                }
            }

        case .lens:
            ZStack {
                VStack(spacing: 10) {
                    Text(prevText).foregroundStyle(fg.opacity(0.32)).blur(radius: 3.5)
                    Text(nextText).foregroundStyle(fg.opacity(0.32)).blur(radius: 3.5)
                }
                .font(.system(size: CGFloat(baseSize * 0.65), weight: .semibold, design: .rounded))

                HStack(spacing: 10) {
                    ActiveWordsFlowView(words: activeWords, fontSize: baseSize, fg: fg, accent: accent, wordRise: true, style: .lens, bounceStrength: bounce, fontPreset: fontPreset, glowHalo: glowHalo, baseSeed: wordSeed)
                    if !shownEmoji.isEmpty {
                        Text(shownEmoji).font(.system(size: CGFloat(baseSize * 0.85)))
                    }
                }
                .padding(.horizontal, isCompact ? 16 : 36)
                .padding(.vertical, isCompact ? 10 : 22)
                .background(
                    Capsule()
                        .fill(.ultraThinMaterial)
                        .overlay(Capsule().stroke(fg.opacity(0.28), lineWidth: 1.2))
                )
                .shadow(color: accent.opacity(0.35), radius: 22)
            }

        case .stars, .tunnel, .spiral, .globe:
            ZStack {
                if settings.lyricsStyle == .tunnel {
                    ForEach(0..<3, id: \.self) { ring in
                        RoundedRectangle(cornerRadius: 42, style: .continuous)
                            .stroke(accent.opacity(0.25 - Double(ring) * 0.06), lineWidth: 1.5)
                            .frame(width: isCompact ? 260 : 620, height: isCompact ? 90 : 220)
                            .scaleEffect(0.75 + Double(ring) * 0.22 + 0.06 * sin(time * 1.6 + Double(ring)))
                    }
                }
                let arcAngle: Double = settings.lyricsStyle == .spiral ? sin(time * 1.1) * tiltDeg : (settings.lyricsStyle == .globe ? sin(lineProgress * .pi) * 5.0 : 0)
                VStack(spacing: isCompact ? 6 : 16) {
                    Text(prevText)
                        .font(.system(size: CGFloat(baseSize * 0.50), weight: .medium, design: .rounded))
                        .foregroundStyle(fg.opacity(0.36))
                    HStack(spacing: 10) {
                        ActiveWordsFlowView(words: activeWords, fontSize: baseSize, fg: fg, accent: accent, wordRise: settings.lyricsWordRise, style: settings.lyricsStyle, bounceStrength: bounce, fontPreset: fontPreset, glowHalo: glowHalo, baseSeed: wordSeed)
                        if !shownEmoji.isEmpty {
                            Text(shownEmoji).font(.system(size: CGFloat(baseSize * 0.88)))
                        }
                    }
                    .rotationEffect(.degrees(arcAngle))
                    Text(nextText)
                        .font(.system(size: CGFloat(baseSize * 0.50), weight: .medium, design: .rounded))
                        .foregroundStyle(fg.opacity(0.36))
                }
            }

        case .terminal:
            VStack(alignment: .leading, spacing: 6) {
                Text("> \(activeText) \(shownEmoji)_")
                    .font(.system(size: CGFloat(baseSize * 0.80), weight: .bold, design: .monospaced))
                    .foregroundStyle(Color.green.opacity(0.94))
                    .shadow(color: .green.opacity(0.55), radius: 10)
                if !nextText.isEmpty {
                    Text("  \(nextText)")
                        .font(.system(size: CGFloat(baseSize * 0.48), weight: .regular, design: .monospaced))
                        .foregroundStyle(Color.green.opacity(0.42))
                }
            }

        case .chrome:
            HStack(spacing: 10) {
                Text(activeText)
                    .font(.system(size: CGFloat(baseSize * 1.08), weight: .black, design: .rounded))
                    .foregroundStyle(
                        LinearGradient(
                            colors: [.white, Color(white: 0.72), .white, Color(white: 0.45), .white],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
                    .shadow(color: .white.opacity(0.35), radius: 8)
                if !shownEmoji.isEmpty {
                    Text(shownEmoji).font(.system(size: CGFloat(baseSize * 0.88)))
                }
            }

        case .waveform:
            VStack(spacing: 10) {
                HStack(spacing: 10) {
                    ActiveWordsFlowView(words: activeWords, fontSize: baseSize, fg: fg, accent: accent, wordRise: true, style: .waveform, bounceStrength: bounce, fontPreset: fontPreset, glowHalo: glowHalo, baseSeed: wordSeed)
                    if !shownEmoji.isEmpty {
                        Text(shownEmoji).font(.system(size: CGFloat(baseSize * 0.85)))
                    }
                }
                HStack(spacing: 4) {
                    ForEach(0..<18, id: \.self) { i in
                        Capsule()
                            .fill(accent.opacity(0.72))
                            .frame(width: isCompact ? 3 : 5, height: CGFloat(8 + 20 * abs(sin(time * 3.5 + Double(i) * 0.55))))
                    }
                }
            }

        case .collage:
            VStack(spacing: 12) {
                HStack(spacing: 14) {
                    if !prevText.isEmpty {
                        Text(prevText)
                            .font(.system(size: CGFloat(baseSize * 0.56), weight: .bold, design: .serif))
                            .padding(.horizontal, 12).padding(.vertical, 6)
                            .background(RoundedRectangle(cornerRadius: 10).fill(.white.opacity(0.10)))
                            .foregroundStyle(fg.opacity(0.70))
                            .rotationEffect(.degrees(-tiltDeg * 0.55))
                    }
                    if !shownEmoji.isEmpty {
                        Text(shownEmoji).font(.system(size: CGFloat(baseSize * 0.90)))
                    }
                }
                ActiveWordsFlowView(words: activeWords, fontSize: baseSize, fg: fg, accent: accent, wordRise: true, style: .collage, bounceStrength: bounce, fontPreset: fontPreset, glowHalo: glowHalo, baseSeed: wordSeed)
                    .padding(.horizontal, 18).padding(.vertical, 10)
                    .background(RoundedRectangle(cornerRadius: 14).fill(accent.opacity(0.24)))
                    .rotationEffect(.degrees(tiltDeg * 0.30))
            }

        default:
            VStack(spacing: 10) {
                ZStack {
                    if settings.lyricsStyle == .prismFloat {
                        Text(activeText)
                            .font(.system(size: CGFloat(baseSize), weight: .bold, design: .rounded))
                            .foregroundStyle(.cyan.opacity(0.55))
                            .offset(x: -2.5, y: 1.5)
                        Text(activeText)
                            .font(.system(size: CGFloat(baseSize), weight: .bold, design: .rounded))
                            .foregroundStyle(.pink.opacity(0.55))
                            .offset(x: 2.5, y: -1.5)
                    }
                    HStack(spacing: 10) {
                        ActiveWordsFlowView(
                            words: activeWords,
                            fontSize: baseSize,
                            fg: fg,
                            accent: accent,
                            wordRise: settings.lyricsWordRise,
                            style: settings.lyricsStyle,
                            bounceStrength: bounce,
                            fontPreset: fontPreset,
                            glowHalo: glowHalo,
                            baseSeed: wordSeed
                        )
                        if !shownEmoji.isEmpty {
                            Text(shownEmoji)
                                .font(.system(size: CGFloat(baseSize * 0.86)))
                                .scaleEffect(1.0 + 0.1 * sin(time * 2.2))
                        }
                    }
                    .shadow(color: settings.lyricsStyle == .neonPulse ? accent.opacity(0.95) : .clear, radius: 18)
                    .shadow(color: settings.lyricsStyle == .stageSpotlight ? fg.opacity(0.60) : .clear, radius: 24)
                }
                if !nextText.isEmpty {
                    Text(nextText)
                        .font(.system(size: CGFloat(baseSize * 0.52), weight: .medium, design: .rounded))
                        .foregroundStyle(fg.opacity(0.45))
                }
            }
        }
    }
}

private struct TranslationRomanOverlay: View {
    let line: LyricLine
    let settings: NeedleSettings
    let palette: ColorPalette
    let isWallpaperMode: Bool

    var body: some View {
        VStack(spacing: 4) {
            let tScale = min(max(settings.lyricsTranslationSize, 0.65), 1.60)
            if settings.lyricsShowRomanization, let roman = line.romanization {
                Text(roman)
                    .font(.system(size: (isWallpaperMode ? 18 : 13) * tScale, weight: .medium, design: .rounded))
                    .foregroundStyle(.white.opacity(0.75))
                    .multilineTextAlignment(.center)
            }
            if settings.lyricsShowTranslations, let trans = line.translation {
                Text(trans)
                    .font(.system(size: (isWallpaperMode ? 18 : 13) * tScale, weight: .semibold, design: .rounded))
                    .foregroundStyle(lyricsAccentColor(palette: palette).opacity(0.92))
                    .multilineTextAlignment(.center)
            }
        }
    }
}

// MARK: - Classic Multi-Line Scroller (`Lines`) with Smooth Per-Word Illumination

private struct ScrollingLinesStage: View {
    @EnvironmentObject var appState: NeedleAppState
    let doc: LyricsDocument
    let compactMode: Bool
    let isWallpaperMode: Bool

    var body: some View {
        let s = appState.settings
        let activeIdx = appState.lyricFrame.activeLineIndex.map(Int.init) ?? 0
        let baseFont = compactMode ? 15.0 : (isWallpaperMode ? max(s.lyricsFontSize, 32.0) : s.lyricsFontSize)
        let fg = lyricsForegroundColor(mode: s.lyricsTextColor, backdrop: s.lyricsBackdrop, palette: appState.palette)
        let accent = lyricsAccentColor(palette: appState.palette)

        ScrollViewReader { proxy in
            ScrollView(showsIndicators: false) {
                VStack(spacing: compactMode ? 10 : 18) {
                    ForEach(Array(doc.lines.enumerated()), id: \.offset) { idx, line in
                        if !line.text.isEmpty || line.isInstrumental {
                            let isActive = idx == activeIdx
                            let dist = abs(idx - activeIdx)
                            let opacity: Double = isActive ? 1.0 : max(0.28, 0.72 - Double(dist) * 0.14)
                            let blurR: CGFloat = (!isActive && s.lyricsBlurUnsung && dist >= 1) ? CGFloat(min(3.4, Double(dist) * 0.85)) : 0
                            let fx = appState.lineFxMap[idx]

                            VStack(alignment: s.lyricsCentered ? .center : .leading, spacing: 4) {
                                HStack(spacing: 8) {
                                    if isActive {
                                        TimelineView(.animation(minimumInterval: 1.0 / 30.0)) { tl in
                                            let elapsed = appState.continuousPositionSecs(at: tl.date)
                                            let liveFrame = computeLyricFrame(doc: doc, positionSecs: elapsed)
                                            ActiveWordsFlowView(
                                                words: liveFrame.activeWords,
                                                fontSize: baseFont * 1.08,
                                                fg: fg,
                                                accent: accent,
                                                wordRise: s.lyricsWordRise,
                                                style: .lines,
                                                bounceStrength: s.lyricsBounceEnabled ? s.lyricsBounceAmount : 0.0,
                                                fontPreset: s.lyricsFont,
                                                glowHalo: s.lyricsGlowHalo,
                                                baseSeed: UInt32(idx &* 7)
                                            )
                                        }
                                    } else {
                                        Text(line.isInstrumental ? "•••" : line.text)
                                            .font(.system(size: CGFloat(baseFont * 0.88), weight: .semibold, design: .rounded))
                                            .foregroundStyle(fg.opacity(opacity))
                                    }
                                    if isActive && s.lyricsEmojiMix, let emoji = fx?.primaryEmoji, !emoji.isEmpty {
                                        Text(emoji).font(.system(size: CGFloat(baseFont * 0.88)))
                                    }
                                }
                                if isActive {
                                    TranslationRomanOverlay(line: line, settings: s, palette: appState.palette, isWallpaperMode: isWallpaperMode)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: (!s.lyricsCentered && line.agent == "v2") ? .trailing : (s.lyricsCentered ? .center : .leading))
                            .blur(radius: blurR)
                            .id(idx)
                            .contentShape(Rectangle())
                            .onTapGesture {
                                if !isWallpaperMode {
                                    MediaRemoteService.shared.seek(to: max(0, line.startSecs - s.lyricsOffsetSecs))
                                }
                            }
                        }
                    }
                }
                .padding(.horizontal, compactMode ? 14 : 42)
                .padding(.vertical, compactMode ? 16 : 60)
            }
            .onChange(of: activeIdx) { _, nextIdx in
                withAnimation(.spring(response: 0.44, dampingFraction: 0.84)) {
                    proxy.scrollTo(nextIdx, anchor: .center)
                }
            }
            .onAppear {
                proxy.scrollTo(activeIdx, anchor: .center)
            }
        }
    }
}

private struct PlainLyricsScrollStage: View {
    @EnvironmentObject var appState: NeedleAppState
    let doc: LyricsDocument
    let compactMode: Bool

    var body: some View {
        let fg = lyricsForegroundColor(mode: appState.settings.lyricsTextColor, backdrop: appState.settings.lyricsBackdrop, palette: appState.palette)
        ScrollView {
            VStack(alignment: appState.settings.lyricsCentered ? .center : .leading, spacing: 10) {
                ForEach(Array(doc.lines.enumerated()), id: \.offset) { idx, line in
                    HStack(spacing: 8) {
                        Text(line.text)
                            .font(.system(size: compactMode ? 13 : CGFloat(appState.settings.lyricsFontSize * 0.72), weight: .semibold, design: .rounded))
                            .foregroundStyle(fg.opacity(0.88))
                        if appState.settings.lyricsEmojiMix, let e = appState.lineFxMap[idx]?.primaryEmoji, !e.isEmpty {
                            Text(e)
                        }
                    }
                    .multilineTextAlignment(appState.settings.lyricsCentered ? .center : .leading)
                }
            }
            .padding(24)
        }
    }
}

private struct ActiveWordsFlowView: View {
    let words: [WordProgress]
    let fontSize: Double
    let fg: Color
    let accent: Color
    let wordRise: Bool
    let style: LyricsStyle
    var bounceStrength: Double = 0.0
    var fontPreset: LyricsFontPreset = .systemRounded
    var glowHalo: Double = 0.85
    var baseSeed: UInt32 = 0

    var body: some View {
        LyricsWrappingLayout(alignment: .center, spacing: 8, lineSpacing: 4) {
            ForEach(Array(words.enumerated()), id: \.offset) { idx, word in
                let p = word.progress
                let active = p > 0.03
                let lift = (wordRise && active) ? -3.2 * sin(min(p, 1.0) * .pi * 0.6) : 0.0
                let bouncePop = (bounceStrength > 0.01 && active && p < 0.38)
                    ? (1.0 + 0.14 * bounceStrength * sin(min(p / 0.38, 1.0) * .pi))
                    : 1.0
                let size = CGFloat(word.isBg ? fontSize * 0.78 : fontSize)
                let variant = (baseSeed &+ UInt32(idx &* 5)) % 14
                let resolvedFont: Font = (style == .terminal)
                    ? .system(size: size, weight: .bold, design: .monospaced)
                    : LyricsFontLibrary.shared.swiftUIFont(preset: fontPreset, variant: variant, size: size)

                Text(word.text)
                    .font(resolvedFont)
                    .foregroundStyle(active ? fg : fg.opacity(0.45))
                    .shadow(color: active ? accent.opacity(min(0.45 + glowHalo * 0.42, 0.96)) : .clear, radius: active ? CGFloat(10 + glowHalo * 9) : 0)
                    .shadow(color: active ? fg.opacity(min(0.18 + glowHalo * 0.18, 0.48)) : .clear, radius: active ? 4 : 0)
                    .italic(word.isBg)
                    .scaleEffect(bouncePop)
                    .offset(y: lift)
                    .animation(bounceStrength > 0.01 ? .interpolatingSpring(stiffness: 340, damping: 16) : .easeOut(duration: 0.14), value: active)
            }
        }
    }
}

// MARK: - Shared Color Resolvers

func lyricsAccentColor(palette: ColorPalette) -> Color {
    Color(red: Double(palette.primary.r), green: Double(palette.primary.g), blue: Double(palette.primary.b))
}

func lyricsForegroundColor(mode: LyricsTextColorMode, backdrop: LyricsBackdropMode, palette: ColorPalette) -> Color {
    switch mode {
    case .fromAlbum:
        if backdrop == .white {
            return Color(red: Double(palette.primary.r) * 0.45, green: Double(palette.primary.g) * 0.45, blue: Double(palette.primary.b) * 0.45)
        }
        return .white
    case .white: return .white
    case .black: return .black
    case .sand: return Color(red: 0.96, green: 0.89, blue: 0.75)
    case .amber: return Color(red: 1.00, green: 0.74, blue: 0.25)
    case .coral: return Color(red: 1.00, green: 0.46, blue: 0.40)
    case .pink: return Color(red: 1.00, green: 0.32, blue: 0.64)
    case .lavender: return Color(red: 0.78, green: 0.62, blue: 1.00)
    case .sky: return Color(red: 0.40, green: 0.78, blue: 1.00)
    case .teal: return Color(red: 0.24, green: 0.86, blue: 0.78)
    case .mint: return Color(red: 0.56, green: 0.95, blue: 0.68)
    }
}
