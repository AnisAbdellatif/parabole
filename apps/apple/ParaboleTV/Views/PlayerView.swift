import AVFoundation
import ParaboleKit
import SwiftUI

struct PlayerView: View {
    @Bindable var playerModel: PlayerModel
    @Bindable var liveStore: LiveStore

    @State private var showOverlay = false
    @State private var showChannels = false
    @State private var showTracks = false
    @FocusState private var backdropFocused: Bool

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()

            if let avEngine = playerModel.engine as? AVPlayerEngine {
                AVPlayerLayerView(player: avEngine.player)
                    .ignoresSafeArea()
            }

            if !showOverlay && !showChannels && !showTracks && playerModel.errorText == nil {
                Color.clear
                    .contentShape(Rectangle())
                    .focusable(true)
                    .focused($backdropFocused)
                    .onAppear { backdropFocused = true }
            }

            if playerModel.isLoading && playerModel.errorText == nil {
                ProgressView()
                    .scaleEffect(1.6)
            }

            if let toast = playerModel.toastText {
                VStack {
                    Text(toast)
                        .font(Theme.bodyFont)
                        .padding(.horizontal, 28)
                        .padding(.vertical, 14)
                        .background(Theme.elevatedSurface, in: Capsule())
                    Spacer()
                }
                .padding(.top, Theme.verticalMargin)
            }

            if let zap = playerModel.zapView, !zap.digits.isEmpty {
                VStack {
                    HStack {
                        Spacer()
                        Text(zap.digits)
                            .font(Theme.titleFont)
                            .padding(.horizontal, 28)
                            .padding(.vertical, 14)
                            .background(Theme.elevatedSurface, in: RoundedRectangle(cornerRadius: Theme.cardRadius))
                    }
                    Spacer()
                }
                .padding(Theme.horizontalMargin)
            }

            if let autoNext = playerModel.autoNext {
                PlayerAutoNextBanner(prompt: autoNext, playerModel: playerModel)
            }

            if let err = playerModel.errorText {
                PlayerErrorOverlay(detail: err, playerModel: playerModel)
            } else if showChannels {
                PlayerChannelListOverlay(
                    playerModel: playerModel,
                    liveStore: liveStore,
                    onDismiss: {
                        showChannels = false
                        backdropFocused = true
                    }
                )
            } else if showTracks {
                PlayerTracksOverlay(
                    playerModel: playerModel,
                    onDismiss: {
                        showTracks = false
                        backdropFocused = true
                    }
                )
            } else if showOverlay {
                PlayerControlsOverlay(
                    playerModel: playerModel,
                    hasChannels: !liveStore.channels.isEmpty,
                    onShowChannels: {
                        showOverlay = false
                        showChannels = true
                    },
                    onShowTracks: {
                        showOverlay = false
                        showTracks = true
                    }
                )
            }
        }
        .onMoveCommand { direction in
            handleMove(direction)
        }
        .onPlayPauseCommand {
            playerModel.togglePlayPause()
        }
        .onExitCommand {
            handleExit()
        }
    }

    private func handleMove(_ direction: MoveCommandDirection) {
        guard !showOverlay, !showChannels, !showTracks, playerModel.errorText == nil else { return }
        switch direction {
        case .up:
            if playerModel.isLive {
                Task { await playerModel.channelStep(delta: -1) }
            } else {
                showOverlay = true
            }
        case .down:
            if playerModel.isLive {
                Task { await playerModel.channelStep(delta: 1) }
            } else {
                showOverlay = true
            }
        case .left:
            if !playerModel.isLive {
                Task { await playerModel.seek(by: -10) }
            } else {
                showOverlay = true
            }
        case .right:
            if !playerModel.isLive {
                Task { await playerModel.seek(by: 10) }
            } else {
                showChannels = true
            }
        @unknown default:
            break
        }
    }

    private func handleExit() {
        if showTracks {
            showTracks = false
            backdropFocused = true
        } else if showChannels {
            showChannels = false
            backdropFocused = true
        } else if showOverlay {
            showOverlay = false
            backdropFocused = true
        } else {
            Task { await playerModel.close() }
        }
    }
}

private struct AVPlayerLayerView: UIViewRepresentable {
    let player: AVPlayer

    func makeUIView(context: Context) -> PlayerLayerUIView {
        let view = PlayerLayerUIView()
        view.playerLayer.videoGravity = .resizeAspect
        view.playerLayer.player = player
        return view
    }

    func updateUIView(_ uiView: PlayerLayerUIView, context: Context) {
        if uiView.playerLayer.player !== player {
            uiView.playerLayer.player = player
        }
    }

    final class PlayerLayerUIView: UIView {
        override static var layerClass: AnyClass { AVPlayerLayer.self }
        var playerLayer: AVPlayerLayer { layer as! AVPlayerLayer }
    }
}
