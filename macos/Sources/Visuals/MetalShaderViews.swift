import AppKit
import MetalKit
import SwiftUI

struct MetalLiveUniforms {
    var resolution: SIMD2<Float>
    var time: Float
    var speed: Float
    var reaction: Float
    var bass: Float
    var mid: Float
    var treble: Float
    var beatStrength: Float
    var sceneKind: Int32
    var glowStyle: Int32
    var glowMotion: Int32
    var syncToMusic: Int32
    var glowMultiColor: Int32
    var glowThickness: Float
    var glowBrightness: Float
    var glowSoftReach: Float
    var glowInset: Float
    var glowCornerRadius: Float
    var glowCoreSharpness: Float
    var glowMasterAlpha: Float
    var notchWidth: Float
    var notchHeight: Float
    var primaryColor: SIMD4<Float>
    var secondaryColor: SIMD4<Float>
    var accentColor: SIMD4<Float>
    var quaternaryColor: SIMD4<Float>
}

struct MetalLyricsUniforms {
    var resolution: SIMD2<Float>
    var time: Float
    var progress: Float
    var bass: Float
    var beatStrength: Float
    var particleDensity: Float
    var scatterAmount: Float
    var rushFactor: Float
    var starStreaks: Float
    var warpTravel: Float
    var starFlowSpeed: Float = 1.0
    var primaryColor: SIMD4<Float>
    var secondaryColor: SIMD4<Float>
    var accentColor: SIMD4<Float>
    var quaternaryColor: SIMD4<Float>
}

/// Thread-safe instant telemetry bridge so static random stars stay frozen while a word holds
/// and ONLY surge/streak forward in exact sync with FlyThroughMetalView cursor advancement.
final class FlyMotionTelemetry: @unchecked Sendable {
    static let shared = FlyMotionTelemetry()
    var rushFactor: Float = 0.0
    var starTravel: Float = 0.0
}

/// Shared Metal device, command queue, samplers, and compiled pipeline cache across all overlays
/// to avoid per-window GPU queue and shader library duplication.
@MainActor
final class NeedleMetalContext {
    static let shared = NeedleMetalContext()

    let device: MTLDevice?
    let queue: MTLCommandQueue?
    let linearClampZeroSampler: MTLSamplerState?
    let linearClampEdgeSampler: MTLSamplerState?
    let blankTex: MTLTexture?
    private var pipelines: [String: MTLRenderPipelineState] = [:]

    private init() {
        let dev = MTLCreateSystemDefaultDevice()
        self.device = dev
        self.queue = dev?.makeCommandQueue()

        if let dev {
            let s0 = MTLSamplerDescriptor()
            s0.minFilter = .linear
            s0.magFilter = .linear
            s0.mipFilter = .linear
            s0.sAddressMode = .clampToZero
            s0.tAddressMode = .clampToZero
            linearClampZeroSampler = dev.makeSamplerState(descriptor: s0)

            let s1 = MTLSamplerDescriptor()
            s1.minFilter = .linear
            s1.magFilter = .linear
            s1.mipFilter = .linear
            s1.sAddressMode = .clampToEdge
            s1.tAddressMode = .clampToEdge
            linearClampEdgeSampler = dev.makeSamplerState(descriptor: s1)

            let bDesc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 2, height: 2, mipmapped: false)
            bDesc.usage = [.shaderRead]
            let tex = dev.makeTexture(descriptor: bDesc)
            var whitePx: [UInt8] = [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255]
            tex?.replace(region: MTLRegionMake2D(0, 0, 2, 2), mipmapLevel: 0, withBytes: &whitePx, bytesPerRow: 8)
            blankTex = tex
        } else {
            linearClampZeroSampler = nil
            linearClampEdgeSampler = nil
            blankTex = nil
        }
    }

    func pipeline(libraryNamed libName: String, vertex: String, fragment: String, premultipliedBlend: Bool) -> MTLRenderPipelineState? {
        let key = "\(libName)|\(vertex)|\(fragment)|\(premultipliedBlend ? 1 : 0)"
        if let hit = pipelines[key] { return hit }
        guard let dev = device, let lib = NeedleShaderLoader.library(named: libName, device: dev) else { return nil }
        let desc = MTLRenderPipelineDescriptor()
        desc.vertexFunction = lib.makeFunction(name: vertex)
        desc.fragmentFunction = lib.makeFunction(name: fragment)
        desc.colorAttachments[0].pixelFormat = .bgra8Unorm
        if premultipliedBlend {
            desc.colorAttachments[0].isBlendingEnabled = true
            desc.colorAttachments[0].rgbBlendOperation = .add
            desc.colorAttachments[0].alphaBlendOperation = .add
            desc.colorAttachments[0].sourceRGBBlendFactor = .one
            desc.colorAttachments[0].destinationRGBBlendFactor = .oneMinusSourceAlpha
            desc.colorAttachments[0].sourceAlphaBlendFactor = .one
            desc.colorAttachments[0].destinationAlphaBlendFactor = .oneMinusSourceAlpha
        } else if fragment != "needle_lyrics_backdrop_fragment" && fragment != "needle_cover_glass_fragment" {
            desc.colorAttachments[0].isBlendingEnabled = true
            desc.colorAttachments[0].sourceRGBBlendFactor = .sourceAlpha
            desc.colorAttachments[0].destinationRGBBlendFactor = .oneMinusSourceAlpha
        }
        if let p = try? dev.makeRenderPipelineState(descriptor: desc) {
            pipelines[key] = p
            return p
        }
        return nil
    }
}

/// Registers bundled expressive `.ttf`/`.otf` fonts and builds crisp AttributedStrings
/// with automatic `Tamil Sangam MN` + Emoji glyph fallback so custom Latin scripts never show boxes.
@MainActor
final class LyricsFontLibrary {
    static let shared = LyricsFontLibrary()

    struct Spec {
        let key: String
        let postScript: String?
        let scaleBoost: CGFloat
    }

    static let expressivePool: [Spec] = [
        Spec(key: "Amsterdam", postScript: "Amsterdam", scaleBoost: 1.38),
        Spec(key: "BeautifulPeople", postScript: "BeautifulPeoplePersonalUse", scaleBoost: 1.30),
        Spec(key: "BeautyMountains", postScript: "BeautyMountainsPersonalUse", scaleBoost: 1.18),
        Spec(key: "BiteChocolate", postScript: "BiteChocolate", scaleBoost: 1.24),
        Spec(key: "BlackberryJam", postScript: "BlackberryJamPersonalUse", scaleBoost: 1.26),
        Spec(key: "BorderWall", postScript: "BorderWallRegular", scaleBoost: 1.04),
        Spec(key: "DontClickMe", postScript: "DontClickMeDEMO-Regular", scaleBoost: 1.06),
        Spec(key: "SignPainter", postScript: "SignPainter-HouseScript", scaleBoost: 1.16),
        Spec(key: "SnellRoundhand", postScript: "SnellRoundhand-Bold", scaleBoost: 1.32),
        Spec(key: "Zapfino", postScript: "Zapfino", scaleBoost: 1.42),
        Spec(key: "DidotBold", postScript: "Didot-Bold", scaleBoost: 1.08),
        Spec(key: "MarkerFelt", postScript: "MarkerFelt-Wide", scaleBoost: 1.05),
        Spec(key: "Phosphate", postScript: "Phosphate-Solid", scaleBoost: 1.02),
        Spec(key: "SystemRounded", postScript: nil, scaleBoost: 1.00),
    ]

    private var registered = false

    private init() {
        registerBundledFonts()
    }

    func registerBundledFonts() {
        guard !registered else { return }
        registered = true
        guard let urls = Bundle.main.urls(forResourcesWithExtension: nil, subdirectory: "Fonts") else { return }
        for url in urls where ["ttf", "otf"].contains(url.pathExtension.lowercased()) {
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
        }
    }

    func resolveSpec(preset: LyricsFontPreset, variant: UInt32) -> Spec {
        switch preset {
        case .randomMix: return Self.expressivePool[Int(variant) % Self.expressivePool.count]
        case .amsterdam: return Self.expressivePool[0]
        case .beautifulPeople: return Self.expressivePool[1]
        case .beautyMountains: return Self.expressivePool[2]
        case .biteChocolate: return Self.expressivePool[3]
        case .blackberryJam: return Self.expressivePool[4]
        case .borderWall: return Self.expressivePool[5]
        case .dontClickMe: return Self.expressivePool[6]
        case .signPainter: return Self.expressivePool[7]
        case .snellRoundhand: return Self.expressivePool[8]
        case .zapfino: return Self.expressivePool[9]
        case .didotBold: return Self.expressivePool[10]
        case .markerFelt: return Self.expressivePool[11]
        case .phosphate: return Self.expressivePool[12]
        case .systemRounded: return Self.expressivePool[13]
        }
    }

    func nsFont(for spec: Spec, ptSize: CGFloat) -> NSFont {
        let targetPt = ptSize * spec.scaleBoost
        if let ps = spec.postScript, let rawFont = NSFont(name: ps, size: targetPt) {
            let tamilDesc = NSFontDescriptor(fontAttributes: [.name: "TamilSangamMN-Bold"])
            let emojiDesc = NSFontDescriptor(fontAttributes: [.name: "AppleColorEmoji"])
            let fallbackDesc = NSFontDescriptor(fontAttributes: [.name: ".SFNS-Bold"])
            let cascaded = rawFont.fontDescriptor.addingAttributes([
                kCTFontCascadeListAttribute as NSFontDescriptor.AttributeName: [tamilDesc, emojiDesc, fallbackDesc]
            ])
            return NSFont(descriptor: cascaded, size: targetPt) ?? rawFont
        }
        let baseDesc = NSFont.systemFont(ofSize: ptSize, weight: .black).fontDescriptor
        let roundedDesc = baseDesc.withDesign(.rounded) ?? baseDesc
        return NSFont(descriptor: roundedDesc, size: ptSize) ?? NSFont.systemFont(ofSize: ptSize, weight: .black)
    }

    func attributedText(_ text: String, preset: LyricsFontPreset, variant: UInt32, basePt: CGFloat, color: NSColor = .white) -> NSAttributedString {
        registerBundledFonts()
        let spec = resolveSpec(preset: preset, variant: variant)
        let primaryFont = nsFont(for: spec, ptSize: basePt)
        let tamilFallback = NSFont(name: "TamilSangamMN-Bold", size: basePt * 1.02)
            ?? NSFont.systemFont(ofSize: basePt, weight: .bold)

        let out = NSMutableAttributedString()
        let ctPrimary = primaryFont as CTFont
        for ch in text {
            let s = String(ch)
            let isAsciiOrCommon = ch.asciiValue != nil || ch == "’" || ch == "—" || ch == "…"
            var chosenFont = primaryFont
            if !isAsciiOrCommon && s.unicodeScalars.allSatisfy({ $0.value > 0x024F }) {
                var utf16 = Array(s.utf16)
                var glyphs = [CGGlyph](repeating: 0, count: utf16.count)
                if !CTFontGetGlyphsForCharacters(ctPrimary, &utf16, &glyphs, utf16.count) || glyphs.contains(0) {
                    chosenFont = tamilFallback
                }
            }
            out.append(NSAttributedString(string: s, attributes: [.font: chosenFont, .foregroundColor: color]))
        }
        return out
    }

    func swiftUIFont(preset: LyricsFontPreset, variant: UInt32, size: CGFloat) -> Font {
        registerBundledFonts()
        let spec = resolveSpec(preset: preset, variant: variant)
        if let ps = spec.postScript, let ns = NSFont(name: ps, size: size * spec.scaleBoost) {
            return Font(ns as CTFont)
        }
        return .system(size: size, weight: .bold, design: .rounded)
    }
}

/// Shared bounded GPU glyph atlas (capped at 32 entries @ 1.35x scale) shared across Desktop,
/// Lock Screen, and Preview so Fly-Through typography keeps RAM low.
@MainActor
final class FlyGlyphAtlas {
    static let shared = FlyGlyphAtlas()

    private struct CacheEntry {
        let tex: MTLTexture
        let sizePt: CGSize
        let texPerPt: Float
    }

    private var entries: [String: CacheEntry] = [:]
    private var order: [String] = []
    private let maxEntries = 32

    func trimForTrackChange() {
        while order.count > 8 {
            let old = order.removeFirst()
            entries.removeValue(forKey: old)
        }
    }

    func glyph(text: String, between: String, trailing: String, fontPreset: LyricsFontPreset, fontVariant: UInt32, rasterPt: CGFloat) -> (tex: MTLTexture, sizePt: CGSize, texPerPt: Float)? {
        var composed = ""
        if !between.isEmpty { composed += between + " " }
        composed += text
        if !trailing.isEmpty { composed += " " + trailing }
        let clean = composed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, let device = NeedleMetalContext.shared.device, let queue = NeedleMetalContext.shared.queue else { return nil }

        let spec = LyricsFontLibrary.shared.resolveSpec(preset: fontPreset, variant: fontVariant)
        let key = "\(Int(rasterPt))|\(spec.key)|\(clean)"
        if let hit = entries[key] {
            return (hit.tex, hit.sizePt, hit.texPerPt)
        }

        let attr = LyricsFontLibrary.shared.attributedText(clean, preset: fontPreset, variant: fontVariant, basePt: rasterPt)
        let bounds = attr.boundingRect(with: NSSize(width: 1800, height: 480), options: [.usesLineFragmentOrigin, .usesFontLeading])
        let padPt: CGFloat = 24.0
        let ptW = max(ceil(bounds.width) + padPt * 2, 28)
        let ptH = max(ceil(bounds.height) + padPt * 2, 28)

        let texScale: CGFloat = 1.35
        let pxW = min(max(Int((ptW * texScale).rounded()), 32), 1024)
        let pxH = min(max(Int((ptH * texScale).rounded()), 32), 512)

        var raw = [UInt8](repeating: 0, count: pxW * pxH * 4)
        let cs = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: &raw,
            width: pxW,
            height: pxH,
            bitsPerComponent: 8,
            bytesPerRow: pxW * 4,
            space: cs,
            bitmapInfo: CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return nil }

        ctx.translateBy(x: 0, y: CGFloat(pxH))
        ctx.scaleBy(x: texScale, y: -texScale)

        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        let drawRect = NSRect(
            x: (ptW - bounds.width) * 0.5 - bounds.origin.x,
            y: (ptH - bounds.height) * 0.5 - bounds.origin.y,
            width: ceil(bounds.width) + 6,
            height: ceil(bounds.height) + 6
        )
        attr.draw(in: drawRect)
        NSGraphicsContext.restoreGraphicsState()

        let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: pxW, height: pxH, mipmapped: true)
        desc.usage = [.shaderRead]
        desc.storageMode = .shared
        guard let tex = device.makeTexture(descriptor: desc) else { return nil }
        tex.replace(region: MTLRegionMake2D(0, 0, pxW, pxH), mipmapLevel: 0, withBytes: &raw, bytesPerRow: pxW * 4)

        if let cmd = queue.makeCommandBuffer(), let blit = cmd.makeBlitCommandEncoder() {
            blit.generateMipmaps(for: tex)
            blit.endEncoding()
            cmd.commit()
        }

        while order.count >= maxEntries {
            let oldest = order.removeFirst()
            entries.removeValue(forKey: oldest)
        }
        let item = CacheEntry(tex: tex, sizePt: CGSize(width: ptW, height: ptH), texPerPt: Float(texScale))
        entries[key] = item
        order.append(key)
        return (item.tex, item.sizePt, item.texPerPt)
    }
}

/// MTKView subclass that enforces exact `bounds.size * logicalScale` drawable dimensions on layout.
/// Prevents Cocoa initial-zero bounds from locking Metal textures at tiny sizes like 64x64.
final class ScaledMTKView: MTKView {
    var logicalScale: CGFloat = 1.0

    override func layout() {
        super.layout()
        let w = max((bounds.width * logicalScale).rounded(), 64)
        let h = max((bounds.height * logicalScale).rounded(), 64)
        let target = CGSize(width: w, height: h)
        if drawableSize != target {
            drawableSize = target
        }
    }
}

enum NeedleShaderLoader {
    private static var cache: [String: MTLLibrary] = [:]

    static func library(named name: String, device: MTLDevice) -> MTLLibrary? {
        if let existing = cache[name] { return existing }
        if let url = Bundle.main.url(forResource: name, withExtension: "metal"),
           let src = try? String(contentsOf: url, encoding: .utf8),
           let lib = try? device.makeLibrary(source: src, options: nil)
        {
            cache[name] = lib
            return lib
        }
        return device.makeDefaultLibrary()
    }
}

struct LiveSceneMetalView: NSViewRepresentable {
    let scene: LiveSceneKind
    let speed: Double
    let reaction: Double
    let palette: ColorPalette
    let levels: AudioLevels
    var ecoFps: Int = 60
    var syncToMusic: Bool = false
    var paused: Bool = false

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> ScaledMTKView {
        let view = ScaledMTKView()
        let ctx = NeedleMetalContext.shared
        view.device = ctx.device
        view.logicalScale = 0.75
        view.framebufferOnly = true
        view.colorPixelFormat = .bgra8Unorm
        view.autoResizeDrawable = false
        view.preferredFramesPerSecond = min(ecoFps, 45)
        view.enableSetNeedsDisplay = false
        view.isPaused = paused
        view.delegate = context.coordinator
        context.coordinator.setup(fragmentName: "needle_live_scene_fragment")
        return view
    }

    func updateNSView(_ nsView: ScaledMTKView, context: Context) {
        let targetFps = min(ecoFps, 45)
        if nsView.preferredFramesPerSecond != targetFps {
            nsView.preferredFramesPerSecond = targetFps
        }
        if nsView.isPaused != paused {
            nsView.isPaused = paused
        }
        nsView.needsLayout = true
        let targetSize = nsView.drawableSize.width > 1 ? nsView.drawableSize : CGSize(width: 800, height: 600)
        context.coordinator.uniforms = makeUniforms(size: targetSize)
    }

    private func makeUniforms(size: CGSize) -> MetalLiveUniforms {
        MetalLiveUniforms(
            resolution: SIMD2<Float>(Float(max(size.width, 1)), Float(max(size.height, 1))),
            time: Float(CACurrentMediaTime().truncatingRemainder(dividingBy: 10_000)),
            speed: Float(speed),
            reaction: Float(reaction),
            bass: levels.bass,
            mid: levels.mid,
            treble: levels.treble,
            beatStrength: levels.beatStrength,
            sceneKind: Self.sceneIndex(scene),
            glowStyle: 0,
            glowMotion: 0,
            syncToMusic: syncToMusic ? 1 : 0,
            glowMultiColor: 1,
            glowThickness: 22,
            glowBrightness: 0.9,
            glowSoftReach: 0.68,
            glowInset: 0,
            glowCornerRadius: 26,
            glowCoreSharpness: 0.42,
            glowMasterAlpha: 1.0,
            notchWidth: 0,
            notchHeight: 0,
            primaryColor: SIMD4<Float>(palette.primary.r, palette.primary.g, palette.primary.b, 1),
            secondaryColor: SIMD4<Float>(palette.secondary.r, palette.secondary.g, palette.secondary.b, 1),
            accentColor: SIMD4<Float>(palette.accent.r, palette.accent.g, palette.accent.b, 1),
            quaternaryColor: SIMD4<Float>(palette.quaternary.r, palette.quaternary.g, palette.quaternary.b, 1)
        )
    }

    private static func sceneIndex(_ kind: LiveSceneKind) -> Int32 {
        switch kind {
        case .aurora: return 0
        case .silk: return 1
        case .tide: return 2
        case .inkBloom: return 3
        case .kaleidoscope: return 4
        case .marble: return 5
        case .meadow: return 6
        case .moonSea: return 7
        case .rain: return 8
        case .snow: return 9
        }
    }

    final class Coordinator: NSObject, MTKViewDelegate {
        private var pipeline: MTLRenderPipelineState?
        private let startTime = CACurrentMediaTime()
        var uniforms = MetalLiveUniforms(
            resolution: SIMD2<Float>(800, 600),
            time: 0, speed: 1, reaction: 1,
            bass: 0, mid: 0, treble: 0, beatStrength: 0,
            sceneKind: 0, glowStyle: 0, glowMotion: 0, syncToMusic: 0, glowMultiColor: 1,
            glowThickness: 22, glowBrightness: 0.9, glowSoftReach: 0.68,
            glowInset: 0, glowCornerRadius: 26, glowCoreSharpness: 0.42, glowMasterAlpha: 1.0,
            notchWidth: 0, notchHeight: 0,
            primaryColor: SIMD4<Float>(1, 0.24, 0.62, 1),
            secondaryColor: SIMD4<Float>(0.25, 0.88, 1, 1),
            accentColor: SIMD4<Float>(0.65, 0.45, 1, 1),
            quaternaryColor: SIMD4<Float>(1, 0.82, 0.4, 1)
        )

        @MainActor
        func setup(fragmentName: String) {
            pipeline = NeedleMetalContext.shared.pipeline(
                libraryNamed: "LiveShaders",
                vertex: "needle_fullscreen_vertex",
                fragment: fragmentName,
                premultipliedBlend: false
            )
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        @MainActor
        func draw(in view: MTKView) {
            guard let pipeline, let queue = NeedleMetalContext.shared.queue,
                  let drawable = view.currentDrawable,
                  let pass = view.currentRenderPassDescriptor,
                  let cmd = queue.makeCommandBuffer(),
                  let enc = cmd.makeRenderCommandEncoder(descriptor: pass)
            else { return }
            var u = uniforms
            u.resolution = SIMD2<Float>(Float(max(view.drawableSize.width, 1)), Float(max(view.drawableSize.height, 1)))
            u.time = Float(CACurrentMediaTime() - startTime)
            enc.setRenderPipelineState(pipeline)
            enc.setFragmentBytes(&u, length: MemoryLayout<MetalLiveUniforms>.stride, index: 0)
            enc.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
            enc.endEncoding()
            cmd.present(drawable)
            cmd.commit()
        }
    }
}

struct LyricsBackdropMetalView: NSViewRepresentable {
    let palette: ColorPalette
    let levels: AudioLevels
    let progress: Double
    var particleDensity: Double = 0.6
    var scatterAmount: Double = 0.58
    var rushFactor: Double = 0.35
    var starStreaks: Double = 0.78
    var starFlowSpeed: Double = 1.0
    var ecoFps: Int = 60
    var paused: Bool = false

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> ScaledMTKView {
        let view = ScaledMTKView()
        view.device = NeedleMetalContext.shared.device
        view.logicalScale = 1.0
        view.framebufferOnly = true
        view.colorPixelFormat = .bgra8Unorm
        view.autoResizeDrawable = false
        view.preferredFramesPerSecond = min(ecoFps, 60)
        view.isPaused = paused
        view.delegate = context.coordinator
        context.coordinator.setup()
        return view
    }

    func updateNSView(_ nsView: ScaledMTKView, context: Context) {
        let targetFps = min(ecoFps, 60)
        if nsView.preferredFramesPerSecond != targetFps {
            nsView.preferredFramesPerSecond = targetFps
        }
        if nsView.isPaused != paused {
            nsView.isPaused = paused
        }
        nsView.needsLayout = true
        context.coordinator.palette = palette
        context.coordinator.levels = levels
        context.coordinator.progress = Float(progress)
        context.coordinator.particleDensity = Float(particleDensity)
        context.coordinator.scatterAmount = Float(scatterAmount)
        context.coordinator.rushFactor = Float(rushFactor)
        context.coordinator.starStreaks = Float(starStreaks)
        context.coordinator.starFlowSpeed = Float(starFlowSpeed)
    }

    final class Coordinator: NSObject, MTKViewDelegate {
        private var pipeline: MTLRenderPipelineState?
        private let startTime = CACurrentMediaTime()
        private var lastFrameTime = CACurrentMediaTime()
        private var smoothedRush: Float = 0
        private var smoothTravel: Float = 0
        var palette = extractPaletteFromRgb(rgbSamples: [])
        var levels = AudioLevels(bass: 0, mid: 0, treble: 0, overall: 0, beatStrength: 0, beatCount: 0, isSilent: true)
        var progress: Float = 0
        var particleDensity: Float = 0.6
        var scatterAmount: Float = 0.58
        var rushFactor: Float = 0.35
        var starStreaks: Float = 0.78
        var starFlowSpeed: Float = 1.0

        @MainActor
        func setup() {
            pipeline = NeedleMetalContext.shared.pipeline(
                libraryNamed: "LyricsShaders",
                vertex: "needle_lyrics_vertex",
                fragment: "needle_lyrics_backdrop_fragment",
                premultipliedBlend: false
            )
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        @MainActor
        func draw(in view: MTKView) {
            guard let pipeline, let queue = NeedleMetalContext.shared.queue,
                  let drawable = view.currentDrawable,
                  let pass = view.currentRenderPassDescriptor,
                  let cmd = queue.makeCommandBuffer(),
                  let enc = cmd.makeRenderCommandEncoder(descriptor: pass)
            else { return }
            let now = CACurrentMediaTime()
            let dt = min(max(Float(now - lastFrameTime), 0.001), 0.05)
            lastFrameTime = now

            // Smooth continuous star flow controlled by user Star Flow Speed slider + gentle surge boost
            let liveRush = FlyMotionTelemetry.shared.rushFactor
            smoothedRush += (liveRush - smoothedRush) * min(1.0, dt * 16.0)
            let snappedRush: Float = smoothedRush < 0.008 ? 0.0 : smoothedRush
            let flow = max(starFlowSpeed, 0.0)
            if flow > 0.001 {
                smoothTravel += dt * flow * (0.36 + snappedRush * 0.58)
            }

            var u = MetalLyricsUniforms(
                resolution: SIMD2<Float>(Float(max(view.drawableSize.width, 1)), Float(max(view.drawableSize.height, 1))),
                time: Float(now - startTime),
                progress: progress,
                bass: levels.bass,
                beatStrength: levels.beatStrength,
                particleDensity: particleDensity,
                scatterAmount: scatterAmount,
                rushFactor: snappedRush,
                starStreaks: starStreaks,
                warpTravel: smoothTravel,
                starFlowSpeed: flow,
                primaryColor: SIMD4<Float>(palette.primary.r, palette.primary.g, palette.primary.b, 1),
                secondaryColor: SIMD4<Float>(palette.secondary.r, palette.secondary.g, palette.secondary.b, 1),
                accentColor: SIMD4<Float>(palette.accent.r, palette.accent.g, palette.accent.b, 1),
                quaternaryColor: SIMD4<Float>(palette.quaternary.r, palette.quaternary.g, palette.quaternary.b, 1)
            )
            enc.setRenderPipelineState(pipeline)
            enc.setFragmentBytes(&u, length: MemoryLayout<MetalLyricsUniforms>.stride, index: 0)
            enc.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
            enc.endEncoding()
            cmd.present(drawable)
            cmd.commit()
        }
    }
}

/// Multi-display click-through Metal Neon Ring Glow overlay hugging display edges and MacBook notch.
/// Automatically fades off and pauses Metal (`isPaused = true`, 0 FPS) when music is paused/stopped.
@MainActor
final class BeatGlowWindowController {
    static let shared = BeatGlowWindowController()
    private var panels: [CGDirectDisplayID: NSPanel] = [:]

    func setup() {
        relayout()
    }

    func relayout() {
        let state = NeedleAppState.shared
        let settings = state.settings
        let masterAlpha = state.crossfadePlan.ambientGlowAlpha
        let allowedOnLock = !state.isScreenLocked || settings.glowOnLock

        guard settings.beatGlow && masterAlpha > 0.004 && allowedOnLock else {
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

        var activeIDs: Set<CGDirectDisplayID> = []
        for screen in targetScreens {
            guard let id = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? CGDirectDisplayID else { continue }
            activeIDs.insert(id)
            let notch = NotchPanelController.hardwareNotchMetrics(screen)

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
                p.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.screenSaverWindow)) - 1)
                p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
                p.contentView = NSHostingView(
                    rootView: BeatGlowOverlayView(
                        notchWidthPx: notch.hasNotch ? Float(notch.width) : 0,
                        notchHeightPx: notch.hasNotch ? Float(notch.height) : 0,
                        backingScale: 1.0
                    )
                    .environmentObject(NeedleAppState.shared)
                )
                panels[id] = p
                panel = p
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

private struct BeatGlowOverlayView: View {
    @EnvironmentObject var appState: NeedleAppState
    let notchWidthPx: Float
    let notchHeightPx: Float
    let backingScale: Float

    var body: some View {
        BeatGlowMetalView(
            settings: appState.settings,
            palette: appState.palette,
            levels: appState.audioLevels,
            masterAlpha: appState.crossfadePlan.ambientGlowAlpha,
            notchWidthPx: notchWidthPx,
            notchHeightPx: notchHeightPx,
            backingScale: backingScale
        )
        .ignoresSafeArea()
    }
}

struct BeatGlowMetalView: NSViewRepresentable {
    let settings: NeedleSettings
    let palette: ColorPalette
    let levels: AudioLevels
    var masterAlpha: Double = 1.0
    var notchWidthPx: Float = 0
    var notchHeightPx: Float = 0
    var backingScale: Float = 2.0

    func makeCoordinator() -> LiveSceneMetalView.Coordinator { LiveSceneMetalView.Coordinator() }

    func makeNSView(context: Context) -> ScaledMTKView {
        let view = ScaledMTKView()
        view.device = NeedleMetalContext.shared.device
        view.logicalScale = 0.75
        view.framebufferOnly = true
        view.layer?.isOpaque = false
        view.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        view.colorPixelFormat = .bgra8Unorm
        view.autoResizeDrawable = false
        view.preferredFramesPerSecond = min(Int(settings.ecoFps), 45)
        view.isPaused = masterAlpha <= 0.002
        view.delegate = context.coordinator
        context.coordinator.setup(fragmentName: "needle_glow_rim_fragment")
        return view
    }

    func updateNSView(_ nsView: ScaledMTKView, context: Context) {
        let targetFps = min(Int(settings.ecoFps), 45)
        if nsView.preferredFramesPerSecond != targetFps {
            nsView.preferredFramesPerSecond = targetFps
        }
        let shouldPause = masterAlpha <= 0.002
        if nsView.isPaused != shouldPause {
            nsView.isPaused = shouldPause
        }
        nsView.needsLayout = true
        let targetSize = nsView.drawableSize.width > 1 ? nsView.drawableSize : CGSize(width: 800, height: 600)

        let c1: SIMD4<Float>
        let c2: SIMD4<Float>
        let c3: SIMD4<Float>
        let c4: SIMD4<Float>
        if settings.glowOwnColors {
            c1 = rgbFromHex(settings.glowFirstRgb)
            c2 = rgbFromHex(settings.glowSecondRgb)
            c3 = rgbFromHex(settings.glowThirdRgb)
            c4 = rgbFromHex(settings.glowFourthRgb)
        } else {
            c1 = SIMD4<Float>(palette.primary.r, palette.primary.g, palette.primary.b, 1)
            c2 = SIMD4<Float>(palette.secondary.r, palette.secondary.g, palette.secondary.b, 1)
            c3 = SIMD4<Float>(palette.accent.r, palette.accent.g, palette.accent.b, 1)
            c4 = SIMD4<Float>(palette.quaternary.r, palette.quaternary.g, palette.quaternary.b, 1)
        }
        let scale = Float(nsView.logicalScale)
        context.coordinator.uniforms = MetalLiveUniforms(
            resolution: SIMD2<Float>(Float(max(targetSize.width, 1)), Float(max(targetSize.height, 1))),
            time: Float(CACurrentMediaTime()),
            speed: Float(settings.liveSpeed),
            reaction: Float(settings.liveReaction),
            bass: settings.glowSyncToMusic ? levels.bass : 0,
            mid: settings.glowSyncToMusic ? levels.mid : 0,
            treble: settings.glowSyncToMusic ? levels.treble : 0,
            beatStrength: settings.glowSyncToMusic ? levels.beatStrength : 0,
            sceneKind: 0,
            glowStyle: glowStyleIndex(settings.beatGlowStyle),
            glowMotion: glowMotionIndex(settings.glowMotion),
            syncToMusic: settings.glowSyncToMusic ? 1 : 0,
            glowMultiColor: settings.glowMultiColor ? 1 : 0,
            glowThickness: Float(settings.glowThickness) * scale,
            glowBrightness: Float(settings.glowBrightness),
            glowSoftReach: Float(settings.glowSoftReach),
            glowInset: Float(settings.glowRingInset) * scale,
            glowCornerRadius: Float(settings.glowCornerRadius) * scale,
            glowCoreSharpness: Float(settings.glowCoreSharpness),
            glowMasterAlpha: Float(masterAlpha),
            notchWidth: settings.glowHugNotch && notchWidthPx > 1 ? max(1, notchWidthPx + Float(settings.glowNotchWidthOffset)) * scale : 0,
            notchHeight: settings.glowHugNotch && notchHeightPx > 1 ? max(1, notchHeightPx + Float(settings.glowNotchHeightOffset)) * scale : 0,
            primaryColor: c1,
            secondaryColor: c2,
            accentColor: c3,
            quaternaryColor: c4
        )
    }

    private func rgbFromHex(_ hex: UInt32) -> SIMD4<Float> {
        SIMD4<Float>(
            Float((hex >> 16) & 0xFF) / 255.0,
            Float((hex >> 8) & 0xFF) / 255.0,
            Float(hex & 0xFF) / 255.0,
            1
        )
    }

    private func glowStyleIndex(_ s: BeatGlowStyle) -> Int32 {
        switch s {
        case .neonRing: return 0
        case .softRim: return 1
        case .edgeAura: return 2
        case .pulseBars: return 3
        case .cornerBloom: return 4
        case .prismRim: return 5
        case .calmAmbient: return 6
        }
    }

    private func glowMotionIndex(_ m: GlowMotion) -> Int32 {
        switch m {
        case .calmFlow: return 0
        case .steady: return 1
        case .orbit: return 2
        case .wave: return 3
        case .breathe: return 4
        case .heartbeat: return 5
        case .reactive: return 6
        }
    }
}

// MARK: - Metal 3D Fly-Through Word & Bokeh Renderer

struct FlyWordUniforms {
    var center: SIMD2<Float>
    var halfSize: SIMD2<Float>
    var glyphHalfSize: SIMD2<Float>
    var viewport: SIMD2<Float>
    var uvBounds: SIMD4<Float>
    var velScreen: SIMD2<Float>
    var _pad0: SIMD2<Float> = .zero
    var heroColor: SIMD4<Float>
    var mutedColor: SIMD4<Float>
    var bloomColor: SIMD4<Float>
    var angleRad: Float
    var blurRadius: Float
    var velScale: Float
    var alpha: Float
    var heroMix: Float
    var glowHalo: Float
    var isBokeh: Float
    var texPerPt: Float
    var sweepProgress: Float = 0
    var sweepIntensity: Float = 0
    var _padSweep0: Float = 0
    var _padSweep1: Float = 0
}

struct FlyThroughMetalView: NSViewRepresentable {
    let chunks: [FlyWordChunk]
    let elapsedProvider: () -> Double
    let isPlaying: Bool
    let settings: NeedleSettings
    let palette: ColorPalette
    let viewportSize: CGSize
    let isCompact: Bool
    let isLockMode: Bool
    let isWallpaperMode: Bool
    let heroColor: Color
    let mutedColor: Color
    let bloomColor: Color

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> ScaledMTKView {
        let view = ScaledMTKView()
        view.device = NeedleMetalContext.shared.device
        view.logicalScale = 1.5
        view.framebufferOnly = true
        view.colorPixelFormat = .bgra8Unorm
        view.wantsLayer = true
        view.layer?.isOpaque = false
        view.layer?.backgroundColor = NSColor.clear.cgColor
        view.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        view.autoResizeDrawable = false
        view.preferredFramesPerSecond = isPlaying ? min(Int(settings.ecoFps), 120) : 4
        view.isPaused = false
        view.delegate = context.coordinator
        context.coordinator.setup()
        updateCoordinator(context.coordinator)
        return view
    }

    func updateNSView(_ nsView: ScaledMTKView, context: Context) {
        let targetFps = isPlaying ? min(Int(settings.ecoFps), 120) : 4
        if nsView.preferredFramesPerSecond != targetFps {
            nsView.preferredFramesPerSecond = targetFps
        }
        nsView.needsLayout = true
        updateCoordinator(context.coordinator)
    }

    private func updateCoordinator(_ coord: Coordinator) {
        coord.chunks = chunks
        coord.elapsedProvider = elapsedProvider
        coord.settings = settings
        coord.viewportSize = viewportSize
        coord.isCompact = isCompact
        coord.isLockMode = isLockMode
        coord.isWallpaperMode = isWallpaperMode
        coord.heroRgba = Self.toSimd4(heroColor)
        coord.mutedRgba = Self.toSimd4(mutedColor)
        coord.bloomRgba = Self.toSimd4(bloomColor)
    }

    private static func toSimd4(_ color: Color) -> SIMD4<Float> {
        let ns = NSColor(color).usingColorSpace(.deviceRGB) ?? .white
        return SIMD4<Float>(Float(ns.redComponent), Float(ns.greenComponent), Float(ns.blueComponent), 1.0)
    }

    final class Coordinator: NSObject, MTKViewDelegate {
        private var pipeline: MTLRenderPipelineState?
        private var lastCameraCursor: Double?

        var chunks: [FlyWordChunk] = [] {
            didSet {
                if oldValue.first?.id != chunks.first?.id || oldValue.count != chunks.count {
                    lastCameraCursor = nil
                }
            }
        }
        var elapsedProvider: () -> Double = { 0 }
        var settings: NeedleSettings = defaultSettings()
        var viewportSize: CGSize = CGSize(width: 800, height: 600)
        var isCompact: Bool = false
        var isLockMode: Bool = false
        var isWallpaperMode: Bool = false
        var heroRgba = SIMD4<Float>(1.0, 0.96, 0.76, 1.0)
        var mutedRgba = SIMD4<Float>(1.0, 1.0, 1.0, 1.0)
        var bloomRgba = SIMD4<Float>(1.0, 0.86, 0.48, 1.0)

        @MainActor
        func setup() {
            pipeline = NeedleMetalContext.shared.pipeline(
                libraryNamed: "LyricsShaders",
                vertex: "needle_fly_word_vertex",
                fragment: "needle_fly_word_fragment",
                premultipliedBlend: true
            )
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        @MainActor
        func draw(in view: MTKView) {
            let ctx = NeedleMetalContext.shared
            guard let pipeline, let queue = ctx.queue, let linearSampler = ctx.linearClampZeroSampler,
                  let blankTex = ctx.blankTex,
                  let drawable = view.currentDrawable,
                  let pass = view.currentRenderPassDescriptor,
                  let cmd = queue.makeCommandBuffer()
            else { return }

            pass.colorAttachments[0].loadAction = .clear
            pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)

            let w = max(Float(view.bounds.width > 1 ? view.bounds.width : viewportSize.width), 32)
            let h = max(Float(view.bounds.height > 1 ? view.bounds.height : viewportSize.height), 32)
            let vp = SIMD2<Float>(w, h)
            let centerX = w * (0.5 + Float(settings.lyricsPosX))
            let centerY = h * ((isLockMode ? 0.45 : (settings.lyricsStyle == .flyCamera ? 0.52 : 0.50)) + Float(settings.lyricsPosY))

            let heroBasePt: CGFloat = isCompact
                ? 28
                : (isWallpaperMode ? CGFloat(max(settings.lyricsFontSize * 1.85, 62.0)) : CGFloat(max(settings.lyricsFontSize * 1.32, 46.0)))

            let scatter = settings.lyricsStyle == .bigWords ? settings.lyricsScatter * 0.35 : settings.lyricsScatter
            let elapsed = elapsedProvider()
            let bounceAmp = settings.lyricsBounceEnabled ? settings.lyricsBounceAmount : 0.0
            let nodes: [FlyCameraNode] = if settings.lyricsStyle == .flyCamera {
                computeFlyCameraModeNodes(
                    chunks: chunks,
                    positionSecs: elapsed,
                    scatter: scatter,
                    tilt: settings.lyricsTilt,
                    blurStrength: settings.lyricsMotionBlur,
                    bounceStrength: bounceAmp,
                    arrival: settings.flyCameraArrival,
                    behindLift: settings.flyCameraBehindLift,
                    behindOpacity: settings.flyCameraBehindOpacity,
                    behindBlur: settings.flyCameraBehindBlur,
                    passZoom: settings.flyCameraPassZoom,
                    spreadX: settings.lyricsSpreadX,
                    spreadY: settings.lyricsSpreadY,
                    shutterAngle: settings.lyricsShutterAngle,
                    thirdWordChance: settings.lyricsThirdWordChance
                )
            } else {
                computeFlyCameraNodes(
                    chunks: chunks,
                    positionSecs: elapsed,
                    scatter: scatter,
                    tilt: settings.lyricsTilt,
                    blurStrength: settings.lyricsMotionBlur,
                    bounceStrength: bounceAmp,
                    spreadX: settings.lyricsSpreadX,
                    spreadY: settings.lyricsSpreadY,
                    shutterAngle: settings.lyricsShutterAngle,
                    thirdWordChance: settings.lyricsThirdWordChance
                )
            }
            if let top = nodes.first {
                FlyMotionTelemetry.shared.rushFactor = Float(top.rushFactor)
                if let prevC = lastCameraCursor {
                    let delta = top.cameraCursor - prevC
                    if delta > 0.0001 && delta < 2.2 {
                        FlyMotionTelemetry.shared.starTravel += Float(delta * 0.48)
                    }
                }
                lastCameraCursor = top.cameraCursor
            } else {
                FlyMotionTelemetry.shared.rushFactor = 0.0
            }

            guard let enc = cmd.makeRenderCommandEncoder(descriptor: pass) else { return }
            enc.setRenderPipelineState(pipeline)
            enc.setFragmentSamplerState(linearSampler, index: 0)

            // Draw subtle 3D floating bokeh light orbs behind/between lyrics when enabled
            if settings.lyricsFloatingElements && !isCompact {
                let t = Float(elapsed)
                let rushBoost = Float(nodes.first?.rushFactor ?? 0.0)
                let orbCount = min(max(Int(settings.lyricsBokehCount), 0), 24)
                for idx in 0..<orbCount {
                    let seed = Float(idx)
                    let phase = fmodf(t * (0.28 + 0.07 * sin(seed * 1.9)) + seed * 0.37, 1.0)
                    let dz = max(1.6 - phase * 1.4, 0.18)
                    let sx = sin(seed * 4.13) * 0.28 / dz
                    let sy = cos(seed * 2.71) * 0.24 / dz
                    let orbR = (10.0 + 14.0 * (0.5 + 0.5 * cos(seed * 3.1))) / dz
                    let fade = sin(phase * .pi) * (0.12 + 0.14 * rushBoost)

                    var orbU = FlyWordUniforms(
                        center: SIMD2<Float>(centerX + sx * w, centerY + sy * h),
                        halfSize: SIMD2<Float>(orbR, orbR),
                        glyphHalfSize: SIMD2<Float>(orbR, orbR),
                        viewport: vp,
                        uvBounds: SIMD4<Float>(0, 0, 1, 1),
                        velScreen: .zero,
                        heroColor: heroRgba,
                        mutedColor: mutedRgba,
                        bloomColor: bloomRgba,
                        angleRad: 0,
                        blurRadius: 0,
                        velScale: 0,
                        alpha: fade,
                        heroMix: 0,
                        glowHalo: 0,
                        isBokeh: 1.0,
                        texPerPt: 1.0
                    )
                    enc.setVertexBytes(&orbU, length: MemoryLayout<FlyWordUniforms>.stride, index: 0)
                    enc.setFragmentBytes(&orbU, length: MemoryLayout<FlyWordUniforms>.stride, index: 0)
                    enc.setFragmentTexture(blankTex, index: 0)
                    enc.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
                }
            }

            // Draw words in far-to-near depth order
            let rasterPt: CGFloat = isCompact ? 50.0 : 66.0
            let scaleMult = Float(heroBasePt / rasterPt)
            let haloStrength = Float(max(0.0, settings.lyricsGlowHalo))

            for node in nodes {
                let between = settings.lyricsEmojiMix ? node.betweenEmoji : ""
                let trailing = settings.lyricsEmojiMix ? node.trailingEmoji : ""
                guard let entry = FlyGlyphAtlas.shared.glyph(
                    text: node.text,
                    between: between,
                    trailing: trailing,
                    fontPreset: settings.lyricsFont,
                    fontVariant: node.fontVariant,
                    rasterPt: rasterPt
                ) else {
                    continue
                }

                let nodeScale = Float(node.scale) * scaleMult
                let gHalf = SIMD2<Float>(Float(entry.sizePt.width) * 0.5 * nodeScale, Float(entry.sizePt.height) * 0.5 * nodeScale)
                let vx = Float(node.velXNorm) * w
                let vy = Float(node.velYNorm) * h
                let velLen = hypot(vx, vy)
                let padMargin = min(max(velLen * 1.35 + Float(node.blurRadius) * 2.8 + 32.0, 22.0), 260.0)
                let qHalf = gHalf + SIMD2<Float>(padMargin, padMargin)
                let rx = qHalf.x / max(gHalf.x, 1.0)
                let ry = qHalf.y / max(gHalf.y, 1.0)

                var u = FlyWordUniforms(
                    center: SIMD2<Float>(centerX + Float(node.offsetXNorm) * w, centerY + Float(node.offsetYNorm) * h),
                    halfSize: qHalf,
                    glyphHalfSize: gHalf,
                    viewport: vp,
                    uvBounds: SIMD4<Float>(0.5 - 0.5 * rx, 0.5 - 0.5 * ry, 0.5 + 0.5 * rx, 0.5 + 0.5 * ry),
                    velScreen: SIMD2<Float>(vx, vy),
                    heroColor: heroRgba,
                    mutedColor: mutedRgba,
                    bloomColor: bloomRgba,
                    angleRad: Float(node.tiltDeg * .pi / 180.0),
                    blurRadius: Float(node.blurRadius),
                    velScale: Float(node.velScale) / max(Float(node.scale), 0.1),
                    alpha: Float(node.opacity),
                    heroMix: Float(node.heroMix),
                    glowHalo: haloStrength,
                    isBokeh: 0.0,
                    texPerPt: entry.texPerPt / max(Float(node.scale) * scaleMult, 0.2),
                    sweepProgress: Float(node.wordProgress),
                    sweepIntensity: settings.lyricsSweepEnabled ? Float(settings.lyricsSweepIntensity) : 0.0
                )

                enc.setVertexBytes(&u, length: MemoryLayout<FlyWordUniforms>.stride, index: 0)
                enc.setFragmentBytes(&u, length: MemoryLayout<FlyWordUniforms>.stride, index: 0)
                enc.setFragmentTexture(entry.tex, index: 0)
                enc.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
            }

            enc.endEncoding()
            cmd.present(drawable)
            cmd.commit()
        }
    }
}

// MARK: - Liquid Glass Cover Backdrop View

struct CoverGlassUniforms {
    var resolution: SIMD2<Float>
    var time: Float
    var blurAmount: Float
    var brightness: Float
    var vignetteAmount: Float
    var refractionStrength: Float
    var _pad0: Float = 0
}

struct CoverLiquidGlassMetalView: NSViewRepresentable {
    let artwork: NSImage?
    var ecoFps: Int = 60
    var blurAmount: Double = 0.32
    var brightness: Double = 0.84
    var vignetteAmount: Double = 0.30
    var refractionStrength: Double = 0.35

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> ScaledMTKView {
        let view = ScaledMTKView()
        view.device = NeedleMetalContext.shared.device
        view.logicalScale = 1.5
        view.framebufferOnly = true
        view.colorPixelFormat = .bgra8Unorm
        view.autoResizeDrawable = false
        view.preferredFramesPerSecond = min(ecoFps, 45)
        view.delegate = context.coordinator
        context.coordinator.setup()
        context.coordinator.updateArtwork(artwork)
        context.coordinator.blurAmount = Float(blurAmount)
        context.coordinator.brightness = Float(brightness)
        context.coordinator.vignetteAmount = Float(vignetteAmount)
        context.coordinator.refractionStrength = Float(refractionStrength)
        return view
    }

    func updateNSView(_ nsView: ScaledMTKView, context: Context) {
        let targetFps = min(ecoFps, 45)
        if nsView.preferredFramesPerSecond != targetFps {
            nsView.preferredFramesPerSecond = targetFps
        }
        nsView.needsLayout = true
        context.coordinator.updateArtwork(artwork)
        context.coordinator.blurAmount = Float(blurAmount)
        context.coordinator.brightness = Float(brightness)
        context.coordinator.vignetteAmount = Float(vignetteAmount)
        context.coordinator.refractionStrength = Float(refractionStrength)
    }

    final class Coordinator: NSObject, MTKViewDelegate {
        private var pipeline: MTLRenderPipelineState?
        private var coverTex: MTLTexture?
        private var lastArtworkId: ObjectIdentifier?
        private let startTime = CACurrentMediaTime()
        var blurAmount: Float = 0.32
        var brightness: Float = 0.84
        var vignetteAmount: Float = 0.30
        var refractionStrength: Float = 0.35

        @MainActor
        func setup() {
            pipeline = NeedleMetalContext.shared.pipeline(
                libraryNamed: "LyricsShaders",
                vertex: "needle_lyrics_vertex",
                fragment: "needle_cover_glass_fragment",
                premultipliedBlend: false
            )
        }

        @MainActor
        func updateArtwork(_ image: NSImage?) {
            guard let image else {
                coverTex = nil
                lastArtworkId = nil
                return
            }
            let id = ObjectIdentifier(image)
            if lastArtworkId == id && coverTex != nil { return }
            lastArtworkId = id

            let ctxMtl = NeedleMetalContext.shared
            guard let device = ctxMtl.device, let queue = ctxMtl.queue, let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return }
            let sz = 1024
            var raw = [UInt8](repeating: 0, count: sz * sz * 4)
            guard let ctx = CGContext(
                data: &raw,
                width: sz,
                height: sz,
                bitsPerComponent: 8,
                bytesPerRow: sz * 4,
                space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return }
            ctx.interpolationQuality = .high
            ctx.draw(cg, in: CGRect(x: 0, y: 0, width: sz, height: sz))

            let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: sz, height: sz, mipmapped: true)
            desc.usage = [.shaderRead]
            desc.storageMode = .shared
            guard let tex = device.makeTexture(descriptor: desc) else { return }
            tex.replace(region: MTLRegionMake2D(0, 0, sz, sz), mipmapLevel: 0, withBytes: &raw, bytesPerRow: sz * 4)
            if let cmd = queue.makeCommandBuffer(), let blit = cmd.makeBlitCommandEncoder() {
                blit.generateMipmaps(for: tex)
                blit.endEncoding()
                cmd.commit()
            }
            coverTex = tex
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        @MainActor
        func draw(in view: MTKView) {
            let ctx = NeedleMetalContext.shared
            guard let pipeline, let queue = ctx.queue, let sampler = ctx.linearClampEdgeSampler, let coverTex,
                  let drawable = view.currentDrawable,
                  let pass = view.currentRenderPassDescriptor,
                  let cmd = queue.makeCommandBuffer(),
                  let enc = cmd.makeRenderCommandEncoder(descriptor: pass)
            else { return }
            var u = CoverGlassUniforms(
                resolution: SIMD2<Float>(Float(max(view.drawableSize.width, 1)), Float(max(view.drawableSize.height, 1))),
                time: Float(CACurrentMediaTime() - startTime),
                blurAmount: blurAmount,
                brightness: brightness,
                vignetteAmount: vignetteAmount,
                refractionStrength: refractionStrength
            )
            enc.setRenderPipelineState(pipeline)
            enc.setFragmentBytes(&u, length: MemoryLayout<CoverGlassUniforms>.stride, index: 0)
            enc.setFragmentTexture(coverTex, index: 0)
            enc.setFragmentSamplerState(sampler, index: 0)
            enc.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
            enc.endEncoding()
            cmd.present(drawable)
            cmd.commit()
        }
    }
}
