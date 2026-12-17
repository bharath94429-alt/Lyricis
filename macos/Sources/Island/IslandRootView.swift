import AppKit
import SwiftUI

struct IslandRootView: View {
    @EnvironmentObject var appState: NeedleAppState
    @ObservedObject var panelCtrl = NotchPanelController.shared

    var body: some View {
        let layout = panelCtrl.currentLayout
        let capW = layout?.contentWidth ?? 200
        let capH = layout?.contentHeight ?? 36
        let topPad = layout?.topOffset ?? 0
        let cornerR = layout?.cornerRadius ?? 14
        let earR = layout?.earRadius ?? 12

        ZStack(alignment: .top) {
            islandCapsule(width: capW, height: capH, cornerRadius: cornerR, earRadius: earR)
                .padding(.top, topPad)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .animation(.spring(response: 0.34, dampingFraction: 0.82), value: appState.islandState.mode)
        .animation(.spring(response: 0.30, dampingFraction: 0.85), value: appState.islandState.activePage)
    }

    @ViewBuilder
    private func islandCapsule(width: Double, height: Double, cornerRadius: Double, earRadius: Double) -> some View {
        let shape = NotchCapsuleShape(cornerRadius: cornerRadius, earRadius: earRadius)
        ZStack {
            if appState.settings.islandLook == .glass {
                VisualEffectBackdrop(material: .hudWindow, blendingMode: .behindWindow)
                    .overlay(Color.black.opacity(0.35 + appState.settings.glassTint * 0.45))
            } else {
                Color.black
            }

            contentForMode
                .padding(.horizontal, appState.islandState.mode == .expanded ? 16 : 12)
                .padding(.vertical, appState.islandState.mode == .expanded ? 12 : 4)
        }
        .frame(width: width, height: height)
        .clipShape(shape)
        .overlay(
            shape.stroke(
                Color.white.opacity(appState.settings.islandLook == .glass ? 0.22 : 0.12),
                lineWidth: 0.75
            )
        )
        .shadow(color: .black.opacity(0.45), radius: appState.islandState.mode == .expanded ? 18 : 6, y: 4)
        .contentShape(shape)
        .onHover { inside in
            appState.sendIslandEvent(inside ? .hoverEntered : .hoverExited)
        }
        .onTapGesture {
            if appState.islandState.mode != .expanded {
                appState.sendIslandEvent(.clicked)
            }
        }
        .gesture(
            DragGesture(minimumDistance: 24)
                .onEnded { val in
                    if appState.islandState.mode == .expanded {
                        if val.translation.width < -30 {
                            appState.sendIslandEvent(.stepPage(delta: 1))
                        } else if val.translation.width > 30 {
                            appState.sendIslandEvent(.stepPage(delta: -1))
                        } else if val.translation.height < -30 {
                            appState.sendIslandEvent(.collapse)
                        }
                    }
                }
        )
    }

    @ViewBuilder
    private var contentForMode: some View {
        switch appState.islandState.mode {
        case .closed, .peek:
            ClosedPeekContentView()
        case .expanded:
            ExpandedIslandView()
        }
    }
}

private struct ClosedPeekContentView: View {
    @EnvironmentObject var appState: NeedleAppState

    var body: some View {
        if let track = appState.currentTrack, track.isPlaying || appState.islandState.mode == .peek {
            HStack(spacing: 8) {
                ArtworkThumbnail(
                    image: appState.artworkImage,
                    size: 22,
                    cornerRadius: 6,
                    flipNonce: appState.islandState.coverFlipNonce
                )
                Spacer(minLength: 8)
                if appState.islandState.mode == .peek {
                    if let doc = appState.lyricsDoc, doc.isSynced,
                       let idx = appState.lyricFrame.activeLineIndex.map(Int.init),
                       doc.lines.indices.contains(idx), !doc.lines[idx].text.isEmpty
                    {
                        Text(doc.lines[idx].text)
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    } else {
                        Text(track.title)
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    }
                }
                MiniWaveformView(active: track.isPlaying, tint: Color(
                    red: Double(appState.palette.primary.r),
                    green: Double(appState.palette.primary.g),
                    blue: Double(appState.palette.primary.b)
                ))
            }
        } else {
            Color.clear
        }
    }
}

private struct ExpandedIslandView: View {
    @EnvironmentObject var appState: NeedleAppState

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 6) {
                ForEach(appState.islandState.enabledPages, id: \.self) { page in
                    Button {
                        appState.sendIslandEvent(.selectPage(page: page))
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: icon(for: page))
                                .font(.system(size: 10, weight: .semibold))
                            Text(title(for: page))
                                .font(.system(size: 10, weight: .semibold))
                        }
                        .padding(.horizontal, 9)
                        .padding(.vertical, 4)
                        .background(
                            Capsule().fill(
                                appState.islandState.activePage == page
                                    ? Color.white.opacity(0.20)
                                    : Color.clear
                            )
                        )
                        .foregroundStyle(appState.islandState.activePage == page ? .white : .white.opacity(0.58))
                    }
                    .buttonStyle(.plain)
                }

                Spacer(minLength: 4)

                Button {
                    appState.settings.desktopLyricsEnabled.toggle()
                    appState.saveSettings()
                } label: {
                    Image(systemName: appState.settings.desktopLyricsEnabled ? "macwindow.on.rectangle" : "macwindow")
                        .font(.system(size: 11))
                        .foregroundStyle(appState.settings.desktopLyricsEnabled ? .cyan : .white.opacity(0.65))
                }
                .buttonStyle(.plain)
                .help("Toggle Desktop Lyrics")

                Button {
                    SettingsWindowController.shared.show()
                } label: {
                    Image(systemName: "gearshape.fill")
                        .font(.system(size: 11))
                        .foregroundStyle(.white.opacity(0.65))
                }
                .buttonStyle(.plain)

                Button {
                    appState.sendIslandEvent(.collapse)
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: 12))
                        .foregroundStyle(.white.opacity(0.55))
                }
                .buttonStyle(.plain)
            }

            Divider().overlay(Color.white.opacity(0.12))

            Group {
                switch appState.islandState.activePage {
                case .player:
                    PlayerPageView()
                case .lyrics:
                    LyricsPageView()
                case .glow:
                    GlowQuickPageView()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func icon(for page: IslandPage) -> String {
        switch page {
        case .player: return "music.note"
        case .lyrics: return "quote.bubble.fill"
        case .glow: return "sparkles"
        }
    }

    private func title(for page: IslandPage) -> String {
        switch page {
        case .player: return "Music"
        case .lyrics: return "Lyrics"
        case .glow: return "Neon Ring"
        }
    }
}

private struct GlowQuickPageView: View {
    @EnvironmentObject var appState: NeedleAppState

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Toggle("Neon Ring Glow", isOn: Binding(
                    get: { appState.settings.beatGlow },
                    set: { appState.settings.beatGlow = $0; appState.saveSettings() }
                ))
                .toggleStyle(.switch)
                .controlSize(.small)
                .foregroundStyle(.white)

                Spacer()

                Toggle("Desktop Lyrics", isOn: Binding(
                    get: { appState.settings.desktopLyricsEnabled },
                    set: { appState.settings.desktopLyricsEnabled = $0; appState.saveSettings() }
                ))
                .toggleStyle(.switch)
                .controlSize(.small)
                .foregroundStyle(.white)
            }

            HStack(spacing: 10) {
                Picker("Style", selection: Binding(
                    get: { appState.settings.beatGlowStyle },
                    set: { appState.settings.beatGlowStyle = $0; appState.saveSettings() }
                )) {
                    Text("Neon Ring").tag(BeatGlowStyle.neonRing)
                    Text("Soft Rim").tag(BeatGlowStyle.softRim)
                    Text("Edge Aura").tag(BeatGlowStyle.edgeAura)
                    Text("Pulse Bars").tag(BeatGlowStyle.pulseBars)
                    Text("Corner Bloom").tag(BeatGlowStyle.cornerBloom)
                    Text("Prism Rim").tag(BeatGlowStyle.prismRim)
                    Text("Calm Ambient").tag(BeatGlowStyle.calmAmbient)
                }
                .controlSize(.small)

                Picker("Motion", selection: Binding(
                    get: { appState.settings.glowMotion },
                    set: { appState.settings.glowMotion = $0; appState.saveSettings() }
                )) {
                    Text("Calm Flow").tag(GlowMotion.calmFlow)
                    Text("Steady").tag(GlowMotion.steady)
                    Text("Orbit").tag(GlowMotion.orbit)
                    Text("Wave").tag(GlowMotion.wave)
                    Text("Breathe").tag(GlowMotion.breathe)
                    Text("Heartbeat").tag(GlowMotion.heartbeat)
                    Text("Reactive").tag(GlowMotion.reactive)
                }
                .controlSize(.small)
            }
            .foregroundStyle(.white)

            HStack(spacing: 12) {
                Text("Glow").font(.caption).foregroundStyle(.white.opacity(0.75))
                Slider(value: Binding(
                    get: { appState.settings.glowBrightness },
                    set: { appState.settings.glowBrightness = $0; appState.saveSettings() }
                ), in: 0.1...2.0)
                .controlSize(.mini)

                Text("Width").font(.caption).foregroundStyle(.white.opacity(0.75))
                Slider(value: Binding(
                    get: { appState.settings.glowThickness },
                    set: { appState.settings.glowThickness = $0; appState.saveSettings() }
                ), in: 4...48)
                .controlSize(.mini)
            }
        }
    }
}

struct NotchCapsuleShape: Shape {
    var cornerRadius: Double
    var earRadius: Double

    var animatableData: AnimatablePair<Double, Double> {
        get { AnimatablePair(cornerRadius, earRadius) }
        set {
            cornerRadius = newValue.first
            earRadius = newValue.second
        }
    }

    func path(in rect: CGRect) -> Path {
        if earRadius <= 0.1 {
            return RoundedRectangle(cornerRadius: cornerRadius, style: .continuous).path(in: rect)
        }
        let r = min(cornerRadius, rect.height * 0.45, rect.width * 0.45)
        let e = min(earRadius, rect.width * 0.12)
        var p = Path()
        p.move(to: CGPoint(x: rect.minX, y: rect.minY))
        p.addQuadCurve(
            to: CGPoint(x: rect.minX + e, y: rect.minY + e),
            control: CGPoint(x: rect.minX + e, y: rect.minY)
        )
        p.addLine(to: CGPoint(x: rect.minX + e, y: rect.maxY - r))
        p.addQuadCurve(
            to: CGPoint(x: rect.minX + e + r, y: rect.maxY),
            control: CGPoint(x: rect.minX + e, y: rect.maxY)
        )
        p.addLine(to: CGPoint(x: rect.maxX - e - r, y: rect.maxY))
        p.addQuadCurve(
            to: CGPoint(x: rect.maxX - e, y: rect.maxY - r),
            control: CGPoint(x: rect.maxX - e, y: rect.maxY)
        )
        p.addLine(to: CGPoint(x: rect.maxX - e, y: rect.minY + e))
        p.addQuadCurve(
            to: CGPoint(x: rect.maxX, y: rect.minY),
            control: CGPoint(x: rect.maxX - e, y: rect.minY)
        )
        p.closeSubpath()
        return p
    }
}

struct VisualEffectBackdrop: NSViewRepresentable {
    let material: NSVisualEffectView.Material
    let blendingMode: NSVisualEffectView.BlendingMode

    func makeNSView(context: Context) -> NSVisualEffectView {
        let v = NSVisualEffectView()
        v.material = material
        v.blendingMode = blendingMode
        v.state = .active
        return v
    }

    func updateNSView(_ nsView: NSVisualEffectView, context: Context) {
        nsView.material = material
        nsView.blendingMode = blendingMode
    }
}

struct ArtworkThumbnail: View {
    let image: NSImage?
    let size: CGFloat
    let cornerRadius: CGFloat
    let flipNonce: UInt64

    var body: some View {
        ZStack {
            if let image {
                Image(nsImage: image)
                    .resizable()
                    .aspectRatio(contentMode: .fill)
            } else {
                LinearGradient(
                    colors: [Color.cyan.opacity(0.6), Color.pink.opacity(0.6)],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
                Image(systemName: "music.note")
                    .font(.system(size: size * 0.42))
                    .foregroundStyle(.white.opacity(0.88))
            }
        }
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
        .rotation3DEffect(.degrees(Double(flipNonce % 2) * 360), axis: (x: 0, y: 1, z: 0))
        .animation(.spring(response: 0.45, dampingFraction: 0.72), value: flipNonce)
    }
}

struct MiniWaveformView: View {
    let active: Bool
    let tint: Color
    @State private var phase = false

    var body: some View {
        HStack(spacing: 2) {
            ForEach(0..<4, id: \.self) { idx in
                RoundedRectangle(cornerRadius: 1.5)
                    .fill(tint)
                    .frame(
                        width: 2.5,
                        height: active ? (phase ? CGFloat([12, 7, 14, 9][idx]) : CGFloat([6, 13, 8, 12][idx])) : 4
                    )
                    .animation(
                        active
                            ? .easeInOut(duration: 0.42 + Double(idx) * 0.08).repeatForever(autoreverses: true)
                            : .easeOut(duration: 0.2),
                        value: phase
                    )
            }
        }
        .frame(height: 16)
        .onAppear { phase = true }
    }
}
