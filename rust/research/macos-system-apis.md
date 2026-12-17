# Primary-Source Research: macOS System APIs (Verified on macOS 27.2.1 / arm64)

## 1. MediaRemote Now Playing
- **Observed behavior on macOS 27.2.1 (26B131)**:
  - `dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_NOW)` succeeds.
  - Calling `MRMediaRemoteGetNowPlayingInfo` directly from an ad-hoc signed Mach-O binary returns `nil` (`count = -1`), due to macOS 15.4+ private framework caller entitlement gating.
  - Loading a clean-room Objective-C bridge dylib (`libneedle_mr_bridge.dylib`) inside Apple-signed `/usr/bin/perl` via `DynaLoader::dl_load_file` executes inside the `/usr/bin/perl` process signature and returns full Now Playing metadata (verified: 19 keys returned including `kMRMediaRemoteNowPlayingInfoTitle`, `Artist`, `Album`, `Duration`, `ElapsedTime`, `PlaybackRate`, `Timestamp`, `ArtworkData`, `ArtworkMIMEType`).
- **Additional MediaRemote symbols**: `MRMediaRemoteSendCommand` (0=Play, 1=Pause, 2=TogglePlayPause, 4=NextTrack, 5=PreviousTrack) and `MRMediaRemoteSetElapsedTime`, `MRMediaRemoteGetNowPlayingClient` (for `bundleIdentifier` / `parentApplicationBundleIdentifier`).

## 2. Clock.app Active Timers (`com.apple.mobiletimerd`)
- **Verified preference domain**: `com.apple.mobiletimerd`, key `MTTimers`.
- **Observed schema**: Dictionary containing `"MTTimers"` array of `{ "$MTTimer": { ... } }`:
  - `MTTimerState`: `Int` (`1` = stopped, `2` = paused, `3` = running)
  - `MTTimerDuration`: `Double` (seconds)
  - `MTTimerTitle`: optional `String` (`"CURRENT_TIMER"` or custom label)
  - `MTTimerFireTime`: `{ "$MTTimerTimeInterval": { "MTTimerTimeInterval": Double } }` or `{ "$MTTimerDate": { "MTTimerDate": Date } }`
  - `MTTimerLastModifiedDate`: `Date` (note: when running with `MTTimerDate`, target end is `MTTimerDate`; when `MTTimerTimeInterval`, `MTTimerLastModifiedDate + MTTimerTimeInterval` or remaining interval when paused).

## 3. Display Brightness (`DisplayServices.framework`)
- **Verified symbols in `/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices`**:
  - `DisplayServicesCanChangeBrightness(CGDirectDisplayID) -> Bool`
  - `DisplayServicesGetBrightness(CGDirectDisplayID, UnsafeMutablePointer<Float>) -> Int32`
  - `DisplayServicesSetBrightness(CGDirectDisplayID, Float) -> Int32`

## 4. Lock Screen Space (`SkyLight.framework`)
- **Verified symbols in `/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight`**:
  - `SLSMainConnectionID() -> Int32`
  - `SLSSpaceCreate(cid: Int32, options: Int32, attributes: CFDictionary?) -> UInt64`
  - `SLSSpaceSetAbsoluteLevel(cid: Int32, space: UInt64, level: Int32) -> Int32` (level `400` places windows at lock-screen space level)
  - `SLSSpaceAddWindowsAndRemoveFromSpaces(cid: Int32, space: UInt64, windows: CFArray, flags: Int32) -> Int32`
  - `SLSShowSpaces(cid: Int32, spaces: CFArray) -> Int32`
- **Lock notifications** (`DistributedNotificationCenter.default()`):
  - `com.apple.screenIsLocked`
  - `com.apple.screenIsUnlocked`
  - `com.apple.screensaver.didstart` / `com.apple.screensaver.didstop`

## 5. Audio Capture & Volume
- **System volume/mute**: Public `CoreAudio` (`AudioObjectGetPropertyData` / `AudioObjectSetPropertyData` with `kAudioHardwarePropertyDefaultOutputDevice`, `kAudioHardwareServiceDeviceProperty_VirtualMainVolume`, `kAudioDevicePropertyMute`).
- **System audio beat tap**: Public macOS 14.2+ `CoreAudio` `CATapDescription` + `AudioHardwareCreateProcessTap` + `AudioHardwareCreateAggregateDevice` + `AudioDeviceCreateIOProcIDWithBlock` (falls back gracefully if Audio Capture permission is not granted).
