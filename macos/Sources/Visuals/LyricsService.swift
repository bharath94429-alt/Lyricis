import Foundation
import SwiftUI

@MainActor
final class LyricsService {
    static let shared = LyricsService()

    private var memoryCache: [String: LyricsDocument] = [:]
    private var cacheOrder: [String] = []
    private let maxCachedDocs = 6
    private let cacheDir: URL
    private let ytmRsSupportDir: String

    private init() {
        let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        cacheDir = appSupport.appendingPathComponent("MusicLyricsRust/LyricsCache", isDirectory: true)
        ytmRsSupportDir = appSupport.appendingPathComponent("ytm-rs", isDirectory: true).path
        try? FileManager.default.createDirectory(at: cacheDir, withIntermediateDirectories: true)
    }

    private func storeCached(_ doc: LyricsDocument, forKey key: String) {
        if memoryCache[key] == nil {
            while cacheOrder.count >= maxCachedDocs {
                let oldest = cacheOrder.removeFirst()
                memoryCache.removeValue(forKey: oldest)
            }
            cacheOrder.append(key)
        }
        memoryCache[key] = doc
    }

    var hasYtmRsSupportFolder: Bool {
        FileManager.default.fileExists(atPath: ytmRsSupportDir)
    }

    func loadLyrics(for track: TrackSnapshot, appState: NeedleAppState) async {
        let key = track.trackKey

        // 1. Check ytm-rs local rich/word-synced cache first when enabled
        if appState.settings.ytmRsIntegration && (track.isYtmRs || track.isYoutube) {
            if let ytmDoc = loadYtmRsLyricsForTrack(
                supportDir: ytmRsSupportDir,
                title: track.title,
                artist: track.artist,
                durationSecs: track.durationSecs
            ) {
                storeCached(ytmDoc, forKey: key)
                if appState.currentTrack?.trackKey == key {
                    appState.lyricsDoc = ytmDoc
                    appState.lyricsLoading = false
                    appState.rebuildLineFxCache()
                    appState.recomputeCrossfade(resetTransitionIfChanged: false)
                    updateCurrentFrame(appState)
                }
                if !ytmDoc.isWordSynced && track.isYtmRs {
                    scheduleYtmRsRetry(for: track, appState: appState, delaySeconds: 1.5)
                }
                return
            }
        }

        if let cached = memoryCache[key] {
            appState.lyricsDoc = cached
            appState.lyricsLoading = false
            appState.rebuildLineFxCache()
            appState.recomputeCrossfade(resetTransitionIfChanged: false)
            updateCurrentFrame(appState)
            return
        }

        let safeFile = key.data(using: .utf8)?.base64EncodedString()
            .replacingOccurrences(of: "/", with: "_") ?? "track"
        let diskURL = cacheDir.appendingPathComponent("\(safeFile).json")
        if let raw = try? String(contentsOf: diskURL, encoding: .utf8),
           let doc = try? parseLrclibJsonForTrack(jsonStr: raw, title: track.title, artist: track.artist, durationSecs: track.durationSecs),
           (!doc.lines.isEmpty || doc.isInstrumental)
        {
            storeCached(doc, forKey: key)
            if appState.currentTrack?.trackKey == key {
                appState.lyricsDoc = doc
                appState.rebuildLineFxCache()
                appState.recomputeCrossfade(resetTransitionIfChanged: false)
                updateCurrentFrame(appState)
            }
            if track.isYtmRs {
                scheduleYtmRsRetry(for: track, appState: appState, delaySeconds: 2.0)
            }
            return
        }

        appState.lyricsLoading = true
        defer {
            if appState.currentTrack?.trackKey == key {
                appState.lyricsLoading = false
            }
        }

        // 2. Smart Rust-prioritized LRCLIB waterfall with scored duration & title matching
        let urls = buildLrclibSearchUrls(
            title: track.title,
            artist: track.artist,
            album: track.album,
            durationSecs: track.durationSecs
        )

        var bestPlainFallback: LyricsDocument?
        for urlStr in urls {
            guard let url = URL(string: urlStr) else { continue }
            do {
                var req = URLRequest(url: url, timeoutInterval: 6.5)
                req.setValue("MusicLyricsRust/1.7 (macOS)", forHTTPHeaderField: "User-Agent")
                let (data, resp) = try await URLSession.shared.data(for: req)
                guard let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
                      let jsonStr = String(data: data, encoding: .utf8)
                else { continue }
                let doc = try parseLrclibJsonForTrack(
                    jsonStr: jsonStr,
                    title: track.title,
                    artist: track.artist,
                    durationSecs: track.durationSecs
                )
                if doc.isSynced || doc.isInstrumental {
                    try? jsonStr.write(to: diskURL, atomically: true, encoding: .utf8)
                    storeCached(doc, forKey: key)
                    if appState.currentTrack?.trackKey == key {
                        appState.lyricsDoc = doc
                        appState.rebuildLineFxCache()
                        appState.recomputeCrossfade(resetTransitionIfChanged: false)
                        updateCurrentFrame(appState)
                    }
                    if track.isYtmRs {
                        scheduleYtmRsRetry(for: track, appState: appState, delaySeconds: 1.8)
                    }
                    return
                } else if bestPlainFallback == nil && !doc.lines.isEmpty {
                    bestPlainFallback = doc
                }
            } catch {
                continue
            }
        }

        if let plain = bestPlainFallback {
            storeCached(plain, forKey: key)
            if appState.currentTrack?.trackKey == key {
                appState.lyricsDoc = plain
                appState.rebuildLineFxCache()
                appState.recomputeCrossfade(resetTransitionIfChanged: false)
                updateCurrentFrame(appState)
            }
            if track.isYtmRs {
                scheduleYtmRsRetry(for: track, appState: appState, delaySeconds: 1.5)
            }
            return
        }

        if appState.currentTrack?.trackKey == key {
            appState.lyricsDoc = LyricsDocument(
                isSynced: false,
                isWordSynced: false,
                isInstrumental: false,
                sourceLabel: "None",
                videoId: nil,
                lines: []
            )
            appState.rebuildLineFxCache()
            appState.recomputeCrossfade(resetTransitionIfChanged: false)
            if track.isYtmRs || track.isYoutube {
                scheduleYtmRsRetry(for: track, appState: appState, delaySeconds: 1.4)
                scheduleYtmRsRetry(for: track, appState: appState, delaySeconds: 3.4)
            }
        }
    }

    private func scheduleYtmRsRetry(for track: TrackSnapshot, appState: NeedleAppState, delaySeconds: Double) {
        Task {
            try? await Task.sleep(nanoseconds: UInt64(delaySeconds * 1_000_000_000))
            guard appState.currentTrack?.trackKey == track.trackKey else { return }
            if let ytmDoc = loadYtmRsLyricsForTrack(
                supportDir: ytmRsSupportDir,
                title: track.title,
                artist: track.artist,
                durationSecs: track.durationSecs
            ) {
                storeCached(ytmDoc, forKey: track.trackKey)
                appState.lyricsDoc = ytmDoc
                appState.rebuildLineFxCache()
                appState.recomputeCrossfade(resetTransitionIfChanged: false)
                updateCurrentFrame(appState)
            }
        }
    }

    private func updateCurrentFrame(_ appState: NeedleAppState) {
        if let doc = appState.lyricsDoc, doc.isSynced {
            appState.lyricFrame = computeLyricFrame(
                doc: doc,
                positionSecs: appState.liveElapsedSecs + appState.settings.lyricsOffsetSecs
            )
        }
    }
}

struct LyricsPageView: View {
    @EnvironmentObject var appState: NeedleAppState

    var body: some View {
        ZStack {
            KineticLyricsStageView(
                compactMode: true,
                isWallpaperMode: false,
                isLockMode: false,
                isPreviewBanner: false
            )
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
    }
}

/// Expressive animated Butterfly & Blooming Flower Canvas replacing plain `...` dots
/// during instrumental passages or while a track plays without lyrics.
struct InstrumentalDotsView: View {
    let levels: AudioLevels
    let palette: ColorPalette
    var isSyncing: Bool = false
    var mode: InterludeVisualMode = .butterflyFlower
    var isCompact: Bool = false
    var caption: String? = nil

    var body: some View {
        let primary = Color(red: Double(palette.primary.r), green: Double(palette.primary.g), blue: Double(palette.primary.b))
        let secondary = Color(red: Double(palette.secondary.r), green: Double(palette.secondary.g), blue: Double(palette.secondary.b))
        let accent = Color(red: Double(palette.accent.r), green: Double(palette.accent.g), blue: Double(palette.accent.b))

        VStack(spacing: isCompact ? 6 : 14) {
            if mode == .cherryBlossom {
                TimelineView(.animation(minimumInterval: 1.0 / 30.0)) { tl in
                    let t = tl.date.timeIntervalSinceReferenceDate
                    let sway = sin(t * 2.5) * 9.0
                    let beatBoost = isSyncing ? Double(levels.bass) * 0.16 : 0.0
                    let pulse = 1.0 + 0.09 * sin(t * 3.1) + beatBoost
                    let haloSize: CGFloat = isCompact ? 68 : 158
                    ZStack {
                        Circle()
                            .fill(
                                RadialGradient(
                                    colors: [Color(red: 1.0, green: 0.62, blue: 0.78).opacity(0.42), primary.opacity(0.18), .clear],
                                    center: .center,
                                    startRadius: 4,
                                    endRadius: haloSize * 0.55
                                )
                            )
                            .frame(width: haloSize, height: haloSize)
                        Text("🌸")
                            .font(.system(size: isCompact ? 34 : 74))
                            .rotationEffect(.degrees(sway))
                            .scaleEffect(pulse)
                    }
                }
            } else if mode == .classicNotes {
                TimelineView(.animation(minimumInterval: 1.0 / 30.0)) { tl in
                    let t = tl.date.timeIntervalSinceReferenceDate
                    HStack(spacing: 12) {
                        ForEach(0..<3, id: \.self) { idx in
                            let wave = 0.25 * sin(t * 2.4 + Double(idx) * 0.9)
                            let boost = isSyncing ? Double(levels.bass) * 0.45 : max(0, wave)
                            Image(systemName: idx == 1 ? "music.quarternote.3" : "music.note")
                                .font(.system(size: isCompact ? 16 : 26, weight: .bold))
                                .foregroundStyle(idx == 1 ? secondary : primary)
                                .scaleEffect(1.0 + CGFloat(boost))
                        }
                    }
                }
            } else {
                TimelineView(.animation(minimumInterval: 1.0 / 30.0)) { tl in
                    let t = tl.date.timeIntervalSinceReferenceDate
                    let kin = computeInterludeKinematics(timeSecs: t, bass: isSyncing ? levels.bass : 0.15)
                    let boxSize: CGFloat = isCompact ? 76 : 168

                    ZStack {
                        if mode == .butterflyFlower || mode == .bloomingFlower {
                            LotusBloomView(
                                bloom: kin.flowerBloom,
                                rotateDeg: kin.flowerRotateDeg,
                                primary: primary,
                                secondary: secondary,
                                accent: accent,
                                radius: boxSize * 0.42
                            )
                        }
                        if mode == .butterflyFlower || mode == .butterfly {
                            AnimatedButterflyView(
                                flap: kin.butterflyWingFlap,
                                primary: secondary,
                                accent: accent,
                                sparkle: kin.sparklePulse,
                                size: isCompact ? 28 : 54
                            )
                            .rotationEffect(.degrees(kin.butterflyTiltDeg))
                            .offset(
                                x: CGFloat(kin.butterflyXNorm) * boxSize * 1.15,
                                y: CGFloat(kin.butterflyYNorm) * boxSize * 0.85
                            )
                        }
                    }
                    .frame(width: boxSize * 1.55, height: boxSize * 1.15)
                }
            }

            if let caption, !caption.isEmpty {
                Text(caption)
                    .font(.system(size: isCompact ? 11 : 15, weight: .medium, design: .rounded))
                    .foregroundStyle(.white.opacity(0.68))
            }
        }
    }
}

private struct LotusBloomView: View {
    let bloom: Double
    let rotateDeg: Double
    let primary: Color
    let secondary: Color
    let accent: Color
    let radius: CGFloat

    var body: some View {
        ZStack {
            Circle()
                .fill(
                    RadialGradient(
                        colors: [primary.opacity(0.32), accent.opacity(0.14), .clear],
                        center: .center,
                        startRadius: 4,
                        endRadius: radius * 1.45
                    )
                )
                .frame(width: radius * 2.5, height: radius * 2.5)
                .scaleEffect(bloom)

            ForEach(0..<8, id: \.self) { idx in
                let angle = Double(idx) * 45.0 + rotateDeg * 0.4
                Capsule(style: .continuous)
                    .fill(
                        LinearGradient(
                            colors: [(idx % 2 == 0 ? primary : secondary).opacity(0.76), accent.opacity(0.28)],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
                    .frame(width: radius * 0.46, height: radius * (0.95 + 0.14 * bloom))
                    .offset(y: -radius * 0.42 * bloom)
                    .rotationEffect(.degrees(angle))
            }
            .shadow(color: primary.opacity(0.55), radius: 14)

            Circle()
                .fill(RadialGradient(colors: [.white, Color.yellow.opacity(0.9), primary.opacity(0.6)], center: .center, startRadius: 1, endRadius: radius * 0.34))
                .frame(width: radius * 0.46, height: radius * 0.46)
                .shadow(color: .white.opacity(0.7), radius: 8)
        }
    }
}

private struct AnimatedButterflyView: View {
    let flap: Double
    let primary: Color
    let accent: Color
    let sparkle: Double
    let size: CGFloat

    var body: some View {
        let wingScaleX = max(0.16, abs(cos(flap)))
        ZStack {
            // Left upper + lower wings
            VStack(spacing: -size * 0.08) {
                Ellipse()
                    .fill(LinearGradient(colors: [primary, accent], startPoint: .topLeading, endPoint: .bottomTrailing))
                    .frame(width: size * 0.56, height: size * 0.46)
                    .rotationEffect(.degrees(-24))
                Ellipse()
                    .fill(LinearGradient(colors: [accent.opacity(0.9), .white.opacity(0.75)], startPoint: .top, endPoint: .bottom))
                    .frame(width: size * 0.40, height: size * 0.34)
                    .rotationEffect(.degrees(18))
            }
            .offset(x: -size * 0.28)
            .scaleEffect(x: wingScaleX, y: 1.0, anchor: .trailing)

            // Right upper + lower wings
            VStack(spacing: -size * 0.08) {
                Ellipse()
                    .fill(LinearGradient(colors: [primary, accent], startPoint: .topTrailing, endPoint: .bottomLeading))
                    .frame(width: size * 0.56, height: size * 0.46)
                    .rotationEffect(.degrees(24))
                Ellipse()
                    .fill(LinearGradient(colors: [accent.opacity(0.9), .white.opacity(0.75)], startPoint: .top, endPoint: .bottom))
                    .frame(width: size * 0.40, height: size * 0.34)
                    .rotationEffect(.degrees(-18))
            }
            .offset(x: size * 0.28)
            .scaleEffect(x: wingScaleX, y: 1.0, anchor: .leading)

            // Luminous body + subtle stardust glint
            Capsule()
                .fill(Color.white.opacity(0.95))
                .frame(width: max(3, size * 0.11), height: size * 0.62)
                .shadow(color: primary.opacity(0.8 + sparkle * 0.2), radius: 10)
        }
    }
}

struct LyricsWrappingLayout: Layout {
    var alignment: HorizontalAlignment = .center
    var spacing: CGFloat = 8
    var lineSpacing: CGFloat = 6

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let maxW = proposal.width ?? 420
        let rows = computeRows(maxWidth: maxW, subviews: subviews)
        let totalH = rows.reduce(CGFloat(0)) { $0 + $1.height } + CGFloat(max(0, rows.count - 1)) * lineSpacing
        let widest = rows.map(\.width).max() ?? 0
        return CGSize(width: proposal.width ?? widest, height: totalH)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let rows = computeRows(maxWidth: bounds.width, subviews: subviews)
        var y = bounds.minY
        for row in rows {
            var x: CGFloat
            switch alignment {
            case .center:
                x = bounds.minX + (bounds.width - row.width) * 0.5
            case .trailing:
                x = bounds.maxX - row.width
            default:
                x = bounds.minX
            }
            for item in row.items {
                item.view.place(
                    at: CGPoint(x: x, y: y + (row.height - item.size.height) * 0.5),
                    proposal: ProposedViewSize(item.size)
                )
                x += item.size.width + spacing
            }
            y += row.height + lineSpacing
        }
    }

    private struct RowItem {
        let view: LayoutSubview
        let size: CGSize
    }

    private struct Row {
        var items: [RowItem] = []
        var width: CGFloat = 0
        var height: CGFloat = 0
    }

    private func computeRows(maxWidth: CGFloat, subviews: Subviews) -> [Row] {
        var rows: [Row] = [Row()]
        for sub in subviews {
            let sz = sub.sizeThatFits(.unspecified)
            let lastIdx = rows.count - 1
            let needed = rows[lastIdx].items.isEmpty ? sz.width : rows[lastIdx].width + spacing + sz.width
            if needed > maxWidth && !rows[lastIdx].items.isEmpty {
                rows.append(Row(items: [RowItem(view: sub, size: sz)], width: sz.width, height: sz.height))
            } else {
                rows[lastIdx].items.append(RowItem(view: sub, size: sz))
                rows[lastIdx].width = needed
                rows[lastIdx].height = max(rows[lastIdx].height, sz.height)
            }
        }
        return rows
    }
}
