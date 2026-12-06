import Foundation

extension PlayerModel {
    #if DEBUG
    public func openDebugRequest(_ request: PlayRequestItem) async {
        await close()
        isPresenting = true
        title = request.title
        isLive = request.isLive
        isLoading = true
        await engine.open(request)
        tickTask?.cancel()
        tickTask = Task { @MainActor [weak self] in
            while let self, !Task.isCancelled, self.isPresenting {
                self.updateMetrics(from: self.engine.report)
                try? await Task.sleep(for: .milliseconds(250))
            }
        }
    }
    #endif

    func cancelTasks() {
        tickTask?.cancel()
        tickTask = nil
        toastTask?.cancel()
        toastTask = nil
    }

    func resetState() {
        isPresenting = false
        isPlaying = false
        isLoading = false
        autoNext = nil
        zapView = nil
        toastText = nil
        errorText = nil
        tracks = []
        positionSeconds = 0
        durationSeconds = nil
        videoWidth = nil
        videoHeight = nil
        loggedReady = false
        loggedFailure = nil
    }

    func handle(_ event: CoreEvent) {
        switch event {
        case .playReady(let newSession): Task { await startSession(newSession) }
        case .playFailed(let detail): isLoading = false; setError(detail)
        case .error(let detail) where isPresenting && session == nil: isLoading = false; setError(detail)
        default: break
        }
    }

    func startSession(_ newSession: PlaySession) async {
        tickTask?.cancel()
        tickTask = nil
        let old = session
        session = nil
        if let old { await client.sessionClose(old) }

        session = newSession
        isPresenting = true
        title = newSession.title()
        isLive = newSession.isLive()
        streamId = newSession.streamId()
        errorText = nil
        autoNext = nil
        zapView = nil
        isLoading = true
        loggedReady = false
        loggedFailure = nil

        do {
            let request = try await client.sessionRequest(newSession)
            guard session === newSession else { return }
            await engine.open(request)
            tickTask = Task { @MainActor [weak self] in
                while let self, !Task.isCancelled, self.session != nil {
                    await self.stepTick()
                    try? await Task.sleep(for: .seconds(1))
                }
            }
        } catch {
            isLoading = false
            setError(AppError.from(error).text)
        }
    }
}
