import AppKit
import SwiftUI

@main
struct MusicLyricsApp: App {
    @NSApplicationDelegateAdaptor(MusicLyricsAppDelegate.self) var appDelegate

    var body: some Scene {
        Settings {
            EmptyView()
        }
        .commands {
            CommandGroup(replacing: .appSettings) {
                Button("Control Panel / Settings...") {
                    SettingsWindowController.shared.show()
                }
                .keyboardShortcut(",", modifiers: .command)
            }
        }
    }
}

@MainActor
final class StatusBarController: NSObject, NSMenuDelegate {
    static let shared = StatusBarController()
    private var statusItem: NSStatusItem?

    func setVisible(_ visible: Bool) {
        if visible {
            if statusItem == nil {
                let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
                if let btn = item.button {
                    let img = NSImage(systemSymbolName: "music.quarternote.3", accessibilityDescription: "Music Lyrics")
                    img?.isTemplate = true
                    btn.image = img
                }
                let menu = NSMenu()
                menu.delegate = self
                item.menu = menu
                statusItem = item
            }
        } else if let existing = statusItem {
            NSStatusBar.system.removeStatusItem(existing)
            statusItem = nil
        }
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        let appState = NeedleAppState.shared

        let openItem = NSMenuItem(title: "Open Control Panel...", action: #selector(openSettings), keyEquivalent: ",")
        openItem.target = self
        menu.addItem(openItem)

        menu.addItem(.separator())

        let lyricsTitle = appState.settings.desktopLyricsEnabled ? "Hide Desktop Wallpaper Lyrics" : "Show Desktop Wallpaper Lyrics"
        let lyricsItem = NSMenuItem(title: lyricsTitle, action: #selector(toggleDesktopLyrics), keyEquivalent: "L")
        lyricsItem.keyEquivalentModifierMask = [.command, .shift]
        lyricsItem.target = self
        menu.addItem(lyricsItem)

        let videoItem = NSMenuItem(title: "Choose Live Wallpaper Video...", action: #selector(chooseVideo), keyEquivalent: "")
        videoItem.target = self
        menu.addItem(videoItem)

        let picItem = NSMenuItem(title: "Choose Custom Album Picture...", action: #selector(choosePicture), keyEquivalent: "")
        picItem.target = self
        menu.addItem(picItem)

        menu.addItem(.separator())

        let glowTitle = appState.settings.beatGlow ? "Turn Off Ambient Neon Ring" : "Turn On Ambient Neon Ring"
        let glowItem = NSMenuItem(title: glowTitle, action: #selector(toggleBeatGlow), keyEquivalent: "G")
        glowItem.keyEquivalentModifierMask = [.command, .shift]
        glowItem.target = self
        menu.addItem(glowItem)

        let islandTitle = appState.islandState.mode == .expanded ? "Collapse Notch Island" : "Expand Notch Island"
        let islandItem = NSMenuItem(title: islandTitle, action: #selector(toggleIsland), keyEquivalent: "")
        islandItem.target = self
        menu.addItem(islandItem)

        menu.addItem(.separator())

        let lockItem = NSMenuItem(title: "Preview Lock Screen", action: #selector(previewLockScreen), keyEquivalent: "")
        lockItem.target = self
        menu.addItem(lockItem)

        let loginTitle = appState.settings.launchAtLogin ? "Start at Login ✓" : "Enable Start at Login..."
        let loginItem = NSMenuItem(title: loginTitle, action: #selector(toggleLaunchAtLogin), keyEquivalent: "")
        loginItem.target = self
        menu.addItem(loginItem)

        menu.addItem(.separator())

        let quitItem = NSMenuItem(title: "Quit Music Lyrics", action: #selector(quitApp), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
    }

    @objc func openSettings() {
        SettingsWindowController.shared.show()
    }

    @objc func toggleDesktopLyrics() {
        NeedleAppState.shared.settings.desktopLyricsEnabled.toggle()
        NeedleAppState.shared.saveSettings()
    }

    @objc func chooseVideo() {
        NeedleAppState.shared.chooseLiveWallpaperVideo()
    }

    @objc func choosePicture() {
        NeedleAppState.shared.chooseCustomCoverImage()
    }

    @objc func toggleBeatGlow() {
        NeedleAppState.shared.settings.beatGlow.toggle()
        NeedleAppState.shared.saveSettings()
    }

    @objc func toggleIsland() {
        let appState = NeedleAppState.shared
        if appState.islandState.mode == .expanded {
            appState.sendIslandEvent(.collapse)
        } else {
            appState.sendIslandEvent(.clicked)
        }
    }

    @objc func previewLockScreen() {
        LockScreenController.shared.showPreview()
    }

    @objc func toggleLaunchAtLogin() {
        let appState = NeedleAppState.shared
        appState.setLaunchAtLogin(!appState.settings.launchAtLogin)
    }

    @objc func quitApp() {
        NSApplication.shared.terminate(nil)
    }
}

@MainActor
final class MusicLyricsAppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        NeedleAppState.shared.applyDockVisibility()
        NotchPanelController.shared.setup()
        DesktopLyricsController.shared.setup()
        MediaRemoteService.shared.start()
        LockScreenController.shared.start()
        BeatAudioTapService.shared.startIfEnabled()
        BeatGlowWindowController.shared.setup()
        NeedleAppState.shared.promptLaunchAtLoginIfNeeded()

        if ProcessInfo.processInfo.environment["MUSIC_LYRICS_NO_PROMPTS"] != "1",
           NeedleAppState.shared.settings.openSettingsOnLaunch
        {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                SettingsWindowController.shared.show()
            }
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        SettingsWindowController.shared.show()
        return true
    }

    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? {
        let menu = NSMenu()
        StatusBarController.shared.menuNeedsUpdate(menu)
        return menu
    }

    func applicationWillTerminate(_ notification: Notification) {
        MediaRemoteService.shared.stop()
        BeatAudioTapService.shared.stop()
    }
}
