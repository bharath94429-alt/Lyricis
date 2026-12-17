import SwiftUI

struct PlayerPageView: View {
    @EnvironmentObject var appState: NeedleAppState
    @ObservedObject private var progressStore = PlaybackProgressStore.shared
    @State private var isScrubbing = false
    @State private var scrubValue: Double = 0
    @State private var coverDragOffset: CGSize = .zero

    var body: some View {
        if let track = appState.currentTrack {
            HStack(spacing: 14) {
                ZStack(alignment: .bottomTrailing) {
                    ArtworkThumbnail(
                        image: appState.artworkImage,
                        size: 74,
                        cornerRadius: 12,
                        flipNonce: appState.islandState.coverFlipNonce
                    )
                    .offset(coverDragOffset)
                    .scaleEffect(coverDragOffset == .zero ? 1.0 : 1.08)
                    .overlay(alignment: .top) {
                        if abs(coverDragOffset.height) > 22 || abs(coverDragOffset.width) > 22 {
                            Text("Drop on Desktop")
                                .font(.system(size: 8, weight: .bold))
                                .padding(.horizontal, 5)
                                .padding(.vertical, 2)
                                .background(Capsule().fill(.pink))
                                .foregroundStyle(.white)
                                .offset(y: -14)
                        }
                    }
                    .gesture(
                        DragGesture(minimumDistance: 10)
                            .onChanged { val in
                                coverDragOffset = CGSize(
                                    width: val.translation.width * 0.35,
                                    height: val.translation.height * 0.35
                                )
                            }
                            .onEnded { val in
                                let dist = hypot(val.translation.width, val.translation.height)
                                withAnimation(.spring(response: 0.32, dampingFraction: 0.78)) {
                                    coverDragOffset = .zero
                                }
                                if dist > 48 {
                                    appState.settings.desktopAlbumOnDesktop = true
                                    appState.settings.desktopLyricsEnabled = true
                                    appState.settings.lyricsOnDesktop = true
                                    appState.recomputeCrossfade(resetTransitionIfChanged: true)
                                    appState.saveSettings()
                                }
                            }
                    )
                    .help("Drag album cover out onto Desktop")

                    if track.isYoutube || track.isBrowser {
                        Image(systemName: track.sourceSymbol)
                            .font(.system(size: 11, weight: .semibold))
                            .padding(4)
                            .background(Circle().fill(Color.black.opacity(0.80)))
                            .foregroundStyle(track.isYoutube ? Color.red : Color.white)
                            .offset(x: 4, y: 4)
                    }
                }

                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 5) {
                        Text(track.title)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                        if track.isExplicit {
                            Text("E")
                                .font(.system(size: 8, weight: .bold))
                                .padding(.horizontal, 4)
                                .padding(.vertical, 1)
                                .background(RoundedRectangle(cornerRadius: 3).fill(Color.white.opacity(0.22)))
                                .foregroundStyle(.white.opacity(0.9))
                        }
                        Spacer()
                        if appState.settings.likeButton {
                            Button {
                                appState.toggleLikeCurrentTrack()
                            } label: {
                                let liked = appState.likedTracks.contains(track.trackKey)
                                Image(systemName: liked ? "heart.fill" : "heart")
                                    .font(.system(size: 12))
                                    .foregroundStyle(liked ? .pink : .white.opacity(0.6))
                            }
                            .buttonStyle(.plain)
                        }
                    }

                    Text(track.artist.isEmpty ? track.sourceName : "\(track.artist) · \(track.sourceName)")
                        .font(.system(size: 11))
                        .foregroundStyle(.white.opacity(0.68))
                        .lineLimit(1)

                    let total = max(track.durationSecs, 1)
                    let shownElapsed = isScrubbing ? scrubValue : progressStore.elapsedSecs
                    VStack(spacing: 2) {
                        Slider(
                            value: Binding(
                                get: { min(shownElapsed, total) },
                                set: { val in
                                    isScrubbing = true
                                    scrubValue = val
                                }
                            ),
                            in: 0...total,
                            onEditingChanged: { editing in
                                if !editing {
                                    isScrubbing = false
                                    MediaRemoteService.shared.seek(to: scrubValue)
                                }
                            }
                        )
                        .controlSize(.mini)
                        .tint(.white)

                        HStack {
                            Text(formatDuration(secs: shownElapsed))
                            Spacer()
                            Text(formatDuration(secs: track.durationSecs))
                        }
                        .font(.system(size: 9, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.5))
                    }

                    HStack(spacing: 18) {
                        Button { MediaRemoteService.shared.previousTrack() } label: {
                            Image(systemName: "backward.fill")
                        }
                        Button { MediaRemoteService.shared.togglePlayPause() } label: {
                            Image(systemName: track.isPlaying ? "pause.fill" : "play.fill")
                                .font(.system(size: 16))
                        }
                        Button { MediaRemoteService.shared.nextTrack() } label: {
                            Image(systemName: "forward.fill")
                        }
                        if track.isYoutube || track.isBrowser {
                            Button {
                                MediaRemoteService.shared.seek(to: max(0, appState.liveElapsedSecs - 5))
                            } label: {
                                Image(systemName: "gobackward.5").font(.system(size: 12))
                            }
                            Button {
                                MediaRemoteService.shared.seek(to: appState.liveElapsedSecs + 5)
                            } label: {
                                Image(systemName: "goforward.5").font(.system(size: 12))
                            }
                        }
                        Spacer()
                        Button {
                            appState.sendIslandEvent(.selectPage(page: .lyrics))
                        } label: {
                            Label("Lyrics", systemImage: "quote.bubble")
                                .font(.system(size: 10, weight: .semibold))
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(Color.white.opacity(0.14)))
                        }
                    }
                    .buttonStyle(.plain)
                    .foregroundStyle(.white)
                    .font(.system(size: 13))
                }
            }
        } else {
            VStack(spacing: 6) {
                Image(systemName: "music.quarternote.3")
                    .font(.system(size: 26))
                    .foregroundStyle(.white.opacity(0.45))
                Text("Nothing Playing")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.white.opacity(0.8))
                Text("Play music in ytm-rs, YouTube, Spotify, or Apple Music")
                    .font(.system(size: 11))
                    .foregroundStyle(.white.opacity(0.5))
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}
