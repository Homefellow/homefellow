import SwiftUI

/// The canonical Homefellow origami crane mark (matching `assets/brand/crane-mark.svg`, 120×68 aspect ratio).
struct MacCraneMark: View {
    var width: CGFloat = 108
    var color: Color = Color(rgb: 0xFFF6E5)

    private var height: CGFloat { width * (68.0 / 120.0) }

    var body: some View {
        Canvas { context, size in
            let scale = min(size.width / 120.0, size.height / 68.0)
            let dx = (size.width - 120.0 * scale) / 2.0
            let dy = (size.height - 68.0 * scale) / 2.0
            let strokeStyle = StrokeStyle(lineWidth: 2.0 * scale, lineCap: .round, lineJoin: .round)

            for points in Self.polygons {
                var path = Path()
                if let first = points.first {
                    path.move(to: CGPoint(x: dx + first.x * scale, y: dy + first.y * scale))
                    for pt in points.dropFirst() {
                        path.addLine(to: CGPoint(x: dx + pt.x * scale, y: dy + pt.y * scale))
                    }
                    path.closeSubpath()
                }
                context.fill(path, with: .color(color))
                context.stroke(path, with: .color(color), style: strokeStyle)
            }
        }
        .frame(width: width, height: height)
        .accessibilityHidden(true)
    }

    private static let polygons: [[CGPoint]] = [
        [
            CGPoint(x: 26.2, y: 2.2),
            CGPoint(x: 60.0, y: 36.0),
            CGPoint(x: 68.6, y: 47.6),
            CGPoint(x: 41.6, y: 47.6),
            CGPoint(x: 25.6, y: 3.6),
        ],
        [
            CGPoint(x: 81.6, y: 6.6),
            CGPoint(x: 73.4, y: 47.0),
            CGPoint(x: 63.6, y: 33.8),
        ],
        [
            CGPoint(x: 2.4, y: 25.8),
            CGPoint(x: 40.6, y: 51.6),
            CGPoint(x: 72.6, y: 51.6),
            CGPoint(x: 103.6, y: 17.6),
            CGPoint(x: 106.0, y: 17.6),
            CGPoint(x: 117.6, y: 28.0),
            CGPoint(x: 103.0, y: 25.6),
            CGPoint(x: 84.6, y: 55.6),
            CGPoint(x: 60.0, y: 66.2),
            CGPoint(x: 33.2, y: 56.0),
        ],
    ]
}
