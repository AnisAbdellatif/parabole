import Foundation

@MainActor
public protocol PlayerEngine: AnyObject {
    func open(_ request: PlayRequestItem) async
    var report: TickReport { get }
    func seek(by deltaSeconds: Double) async
    func togglePlayPause()
    func select(kind: TrackKindItem, id: Int64?)
    func close()
}
