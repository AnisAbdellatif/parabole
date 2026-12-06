import Foundation

extension PlayerModel {
    public func channelStep(delta: Int32) async {
        guard let session else { return }
        guard let nextId = await client.sessionChannelStep(session, delta: delta) else { return }
        await play(streamId: nextId)
    }

    public func zapDigit(_ digit: UInt8) async {
        guard let session else { return }
        zapView = await client.sessionZapDigit(session, digit: digit)
    }

    public func zapPending() async -> ZapView? {
        guard let session else { return nil }
        let view = await client.sessionZapPending(session)
        zapView = view
        return view
    }

    public func zapPoll() async {
        guard let session else { return }
        if let targetId = await client.sessionZapPoll(session) {
            zapView = nil
            await play(streamId: targetId)
        }
    }

    public func zapCommit() async {
        guard let session else { return }
        zapView = nil
        if let targetId = await client.sessionZapCommit(session) {
            await play(streamId: targetId)
        }
    }

    public func zapCancel() async {
        guard let session else { return }
        zapView = nil
        await client.sessionZapCancel(session)
    }
}
