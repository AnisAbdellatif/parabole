import ParaboleKit
import SwiftUI

struct PlayerControlsOverlay: View {
    @Bindable var playerModel: PlayerModel
    let hasChannels: Bool
    let onShowChannels: () -> Void
    let onShowTracks: () -> Void

    var body: some View {
        VStack {
            HStack(spacing: Theme.itemSpacing) {
                Text(playerModel.title)
                    .font(Theme.titleFont)
                if playerModel.isLive {
                    Text("LIVE")
                        .font(Theme.secondaryFont)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 6)
                        .background(Color.red, in: Capsule())
                }
                Spacer()
                if playerModel.isLive && hasChannels {
                    Button("Channels", action: onShowChannels)
                        .font(Theme.bodyFont)
                }
                Button("Tracks", action: onShowTracks)
                    .font(Theme.bodyFont)
                Button("Close") {
                    Task { await playerModel.close() }
                }
                .font(Theme.bodyFont)
            }
            .padding(28)
            .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))

            Spacer()

            if !playerModel.isLive, let dur = playerModel.durationSeconds, dur > 0 {
                HStack(spacing: Theme.itemSpacing) {
                    Text(formatTime(playerModel.positionSeconds))
                        .font(Theme.secondaryFont)
                    ProgressView(value: min(playerModel.positionSeconds, dur), total: dur)
                    Text(formatTime(dur))
                        .font(Theme.secondaryFont)
                }
                .padding(24)
                .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
            }
        }
        .padding(.horizontal, Theme.horizontalMargin)
        .padding(.vertical, Theme.verticalMargin)
    }

    private func formatTime(_ seconds: Double) -> String {
        let total = max(0, Int(seconds.rounded()))
        let h = total / 3600
        let m = (total % 3600) / 60
        let s = total % 60
        return h > 0 ? String(format: "%d:%02d:%02d", h, m, s) : String(format: "%02d:%02d", m, s)
    }
}

struct PlayerChannelListOverlay: View {
    @Bindable var playerModel: PlayerModel
    @Bindable var liveStore: LiveStore
    let onDismiss: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.itemSpacing) {
            HStack {
                Text("Channels")
                    .font(Theme.titleFont)
                Spacer()
                Button("Back", action: onDismiss)
                    .font(Theme.bodyFont)
            }
            ScrollView {
                LazyVStack(spacing: 12) {
                    ForEach(liveStore.channels, id: \.id) { channel in
                        Button {
                            onDismiss()
                            Task { await playerModel.play(streamId: channel.id, title: channel.name) }
                        } label: {
                            HStack {
                                Text(channel.name)
                                    .font(Theme.bodyFont)
                                Spacer()
                                if channel.id == playerModel.streamId {
                                    Image(systemName: "play.fill")
                                }
                            }
                            .padding(20)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
            }
        }
        .padding(36)
        .frame(maxWidth: 720, maxHeight: .infinity)
        .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
        .padding(.vertical, Theme.verticalMargin)
    }
}

struct PlayerTracksOverlay: View {
    @Bindable var playerModel: PlayerModel
    let onDismiss: () -> Void

    var body: some View {
        let audio = playerModel.tracks.filter { $0.kind == .audio }
        let subs = playerModel.tracks.filter { $0.kind == .sub }
        VStack(alignment: .leading, spacing: Theme.itemSpacing) {
            HStack {
                Text("Audio & Subtitles")
                    .font(Theme.titleFont)
                Spacer()
                Button("Done", action: onDismiss)
                    .font(Theme.bodyFont)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Text("Audio").font(Theme.headlineFont)
                    if audio.isEmpty {
                        Text("Default audio").font(Theme.secondaryFont).foregroundStyle(.secondary)
                    } else {
                        ForEach(audio, id: \.id) { track in
                            trackRow(track.title ?? track.lang ?? "Audio \(track.id)", selected: track.selected) {
                                playerModel.selectTrack(kind: .audio, id: track.id)
                            }
                        }
                    }

                    Text("Subtitles").font(Theme.headlineFont).padding(.top, 12)
                    trackRow("Off", selected: subs.allSatisfy { !$0.selected }) {
                        playerModel.selectTrack(kind: .sub, id: nil)
                    }
                    ForEach(subs, id: \.id) { track in
                        trackRow(track.title ?? track.lang ?? "Subtitle \(track.id)", selected: track.selected) {
                            playerModel.selectTrack(kind: .sub, id: track.id)
                        }
                    }
                }
            }
        }
        .padding(36)
        .frame(maxWidth: 700, maxHeight: 720)
        .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
    }

    private func trackRow(_ label: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack {
                Text(label).font(Theme.bodyFont)
                Spacer()
                if selected { Image(systemName: "checkmark") }
            }
        }
    }
}

struct PlayerAutoNextBanner: View {
    let prompt: AutoNextPrompt
    @Bindable var playerModel: PlayerModel

    var body: some View {
        VStack {
            Spacer()
            HStack(spacing: Theme.itemSpacing) {
                Text("Up next in \(prompt.seconds)s: \(prompt.title)")
                    .font(Theme.bodyFont)
                Spacer()
                Button("Play Now") {
                    Task { await playerModel.confirmAutoNext(playNow: true) }
                }
                .font(Theme.bodyFont)
                Button("Cancel") {
                    Task { await playerModel.confirmAutoNext(playNow: false) }
                }
                .font(Theme.bodyFont)
            }
            .padding(28)
            .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
            .padding(.horizontal, Theme.horizontalMargin)
            .padding(.bottom, Theme.verticalMargin)
        }
    }
}

struct PlayerErrorOverlay: View {
    let detail: String
    @Bindable var playerModel: PlayerModel

    var body: some View {
        VStack(spacing: Theme.itemSpacing) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 56))
                .foregroundStyle(.yellow)
            Text(playerModel.title)
                .font(Theme.headlineFont)
            Text(detail)
                .font(Theme.bodyFont)
                .multilineTextAlignment(.center)
                .foregroundStyle(.secondary)
            HStack(spacing: Theme.itemSpacing) {
                if playerModel.isLive {
                    Button("Retry") {
                        Task { await playerModel.retry() }
                    }
                    .font(Theme.bodyFont)
                }
                Button("Close") {
                    Task { await playerModel.close() }
                }
                .font(Theme.bodyFont)
            }
        }
        .padding(44)
        .frame(maxWidth: 820)
        .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
    }
}
