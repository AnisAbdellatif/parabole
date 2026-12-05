import SwiftUI

enum Theme {
    // 5% overscan-safe margins for 1920x1080 10-foot UI
    static let horizontalMargin: CGFloat = 96
    static let verticalMargin: CGFloat = 54
    static let sectionSpacing: CGFloat = 36
    static let itemSpacing: CGFloat = 24
    static let cardRadius: CGFloat = 16

    static let titleFont: Font = .system(size: 48, weight: .bold)
    static let headlineFont: Font = .system(size: 32, weight: .semibold)
    static let bodyFont: Font = .system(size: 26, weight: .regular)
    static let secondaryFont: Font = .system(size: 24, weight: .regular)

    static let surfaceColor = Color.white.opacity(0.08)
    static let elevatedSurface = Color.black.opacity(0.78)
    static let accentColor = Color.accentColor
}
