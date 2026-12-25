import Foundation

/// Offsets are in display points from the centre of the circle. The
/// encoders crop in image coordinates, with the origin at the top left.
struct PhotoFraming: Equatable, Sendable {
    static let diameter: CGFloat = 260
    private(set) var zoom: CGFloat = 1
    private(set) var offset = CGSize(width: 0, height: 0)

    static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.zoom == rhs.zoom && lhs.offset.width == rhs.offset.width && lhs.offset.height == rhs.offset.height
    }

    func displayed(_ image: CGSize) -> CGSize {
        let scale = Self.diameter * zoom / max(1, min(image.width, image.height))
        return CGSize(width: image.width * scale, height: image.height * scale)
    }

    mutating func place(_ translation: CGSize, zoom next: CGFloat, in image: CGSize) {
        zoom = min(4, max(1, next))
        let size = displayed(image)
        func bound(_ point: CGFloat, _ length: CGFloat) -> CGFloat {
            let room = max(0, (length - Self.diameter) / 2)
            return min(room, max(-room, point))
        }
        offset = CGSize(width: bound(translation.width, size.width), height: bound(translation.height, size.height))
    }

    enum Step: String, CaseIterable {
        case left, right, up, down
    }

    func moved(_ step: Step, in size: CGSize) -> Self {
        var next = self
        var shift = offset
        let distance = Self.diameter / 20
        switch step {
        case .left: shift.width -= distance
        case .right: shift.width += distance
        case .up: shift.height -= distance
        case .down: shift.height += distance
        }
        next.place(shift, zoom: zoom, in: size)
        return next
    }

    static func crop(_ image: CGSize, diameter: CGFloat, offset: CGSize, zoom: CGFloat) -> CGRect {
        let side = min(image.width, image.height) / max(1, zoom)
        let perPoint = side / diameter
        func origin(_ length: CGFloat, _ shift: CGFloat) -> CGFloat {
            min(length - side, max(0, (length - side) / 2 - shift * perPoint))
        }
        let point = CGPoint(x: origin(image.width, offset.width), y: origin(image.height, offset.height))
        return CGRect(origin: point, size: CGSize(width: side, height: side))
    }
}
