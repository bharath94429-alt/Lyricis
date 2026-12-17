import AppKit
import Combine
import Foundation
import SwiftUI

/// Non-activating floating NSPanel anchored around the MacBook notch or top screen center.
final class NotchPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }

    init() {
        super.init(
            contentRect: NSRect(x: 0, y: 0, width: 320, height: 48),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        isFloatingPanel = true
        level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.statusWindow)) + 3)
        backgroundColor = .clear
        isOpaque = false
        hasShadow = false
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle, .stationary]
        isMovableByWindowBackground = false
        hidesOnDeactivate = false
    }
}

@MainActor
final class NotchPanelController: ObservableObject {
    static let shared = NotchPanelController()

    @Published private(set) var currentLayout: IslandFrameLayout?

    private var panel: NotchPanel?
    private var globalClickMonitor: Any?
    private var screenObserver: NSObjectProtocol?
    private var cancellables: Set<AnyCancellable> = []

    private init() {}

    func setup() {
        if panel == nil {
            let p = NotchPanel()
            let root = IslandRootView()
                .environmentObject(NeedleAppState.shared)
            let host = NSHostingView(rootView: AnyView(root))
            host.wantsLayer = true
            host.layer?.backgroundColor = NSColor.clear.cgColor
            p.contentView = host
            self.panel = p
        }

        screenObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.relayout()
                BeatGlowWindowController.shared.relayout()
                DesktopLyricsController.shared.syncWithState()
            }
        }

        globalClickMonitor = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleOutsideClick()
            }
        }

        let state = NeedleAppState.shared
        Publishers.CombineLatest3(
            state.$settings,
            state.$islandState,
            state.$currentTrack
        )
        .receive(on: RunLoop.main)
        .sink { [weak self] _, _, _ in
            self?.relayout()
        }
        .store(in: &cancellables)

        relayout()
    }

    func targetScreen() -> NSScreen? {
        let screens = NSScreen.screens
        if screens.isEmpty { return nil }
        let settings = NeedleAppState.shared.settings
        if !settings.islandOnMain, let notched = screens.first(where: { Self.hasHardwareNotch($0) }) {
            return notched
        }
        if let active = screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) }) {
            return settings.islandOnMain ? NSScreen.main ?? active : active
        }
        return NSScreen.main ?? screens.first
    }

    static func hasHardwareNotch(_ screen: NSScreen) -> Bool {
        if #available(macOS 12.0, *) {
            return screen.safeAreaInsets.top > 0
        }
        return false
    }

    static func hardwareNotchMetrics(_ screen: NSScreen) -> (hasNotch: Bool, width: Double, height: Double) {
        if #available(macOS 12.0, *), screen.safeAreaInsets.top > 0 {
            let height = Double(screen.safeAreaInsets.top)
            if let left = screen.auxiliaryTopLeftArea, let right = screen.auxiliaryTopRightArea {
                let notchWidth = Double(right.minX - left.maxX)
                if notchWidth > 40 {
                    return (true, notchWidth, height)
                }
            }
            return (true, 200.0, height)
        }
        return (false, 0.0, 0.0)
    }

    func relayout() {
        guard let panel, let screen = targetScreen() else { return }
        let state = NeedleAppState.shared
        let settings = state.settings

        if !settings.islandEnabled {
            panel.orderOut(nil)
            return
        }

        let metrics = Self.hardwareNotchMetrics(screen)
        let menuHeight = Double(screen.frame.maxY - screen.visibleFrame.maxY)
        let effectiveMenu = menuHeight > 18 ? menuHeight : 32.0

        let input = DisplayGeometryInput(
            screenX: Double(screen.frame.origin.x),
            screenY: Double(screen.frame.origin.y),
            screenWidth: Double(screen.frame.size.width),
            screenHeight: Double(screen.frame.size.height),
            menuBarHeight: effectiveMenu,
            hasHardwareNotch: metrics.hasNotch,
            hardwareNotchWidth: metrics.width,
            hardwareNotchHeight: metrics.height,
            simulateNotch: settings.simulateNotch,
            shape: settings.islandShape,
            floatGap: settings.floatGap,
            scale: settings.islandScale,
            mode: state.islandState.mode,
            activePage: state.islandState.activePage,
            hasPlayingMedia: state.currentTrack != nil && (state.currentTrack?.isPlaying == true || state.islandState.mode != .closed)
        )

        let layout = computeIslandLayout(input: input)
        currentLayout = layout

        let shouldHide = state.islandState.mode == .closed
            && !metrics.hasNotch
            && !layout.showSimulatedNotch
            && state.currentTrack == nil

        if shouldHide {
            panel.orderOut(nil)
            return
        }

        panel.level = settings.islandOnTop
            ? NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.statusWindow)) + 3)
            : .floating

        let targetRect = NSRect(
            x: layout.panelX,
            y: layout.panelY,
            width: layout.panelWidth,
            height: layout.panelHeight
        )
        panel.setFrame(targetRect, display: true, animate: false)
        if !panel.isVisible {
            panel.orderFrontRegardless()
        }
    }

    private func handleOutsideClick() {
        guard let panel, panel.isVisible else { return }
        if NeedleAppState.shared.islandState.mode == .expanded {
            if !panel.frame.contains(NSEvent.mouseLocation) {
                NeedleAppState.shared.sendIslandEvent(.collapse)
            }
        }
    }
}
