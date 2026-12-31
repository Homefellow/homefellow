import Foundation
#if canImport(CoreGraphics)
import CoreGraphics
#endif
import Testing
@testable import HouseholdValues

@Suite("Fitting a portrait")
struct PhotoFramingTests {
    @Test func movingAndDraggingSelectTheSameSquareInImagePixels() {
        let pixels = CGSize(width: 2000, height: 1000)
        var drag = PhotoFraming()
        drag.place(CGSize(width: 130, height: 0), zoom: 2, in: pixels)
        var steps = PhotoFraming()
        steps.place(.zero, zoom: 2, in: pixels)
        for _ in 0..<10 { steps = steps.moved(.right, in: pixels) }
        #expect(steps == drag)
        #expect(PhotoFraming.crop(pixels, diameter: 260, offset: steps.offset, zoom: steps.zoom)
                == CGRect(x: 500, y: 250, width: 500, height: 500))
    }

    @Test(arguments: [CGSize(width: 1200, height: 1200), CGSize(width: 600, height: 1800),
                      CGSize(width: 1200, height: 801)])
    func returningToOriginalSizeKeepsAllFourEdgesCovered(_ pixels: CGSize) {
        for direction in PhotoFraming.Step.allCases {
            var frame = PhotoFraming()
            frame.place(.zero, zoom: 9, in: pixels)
            #expect(frame.zoom == 4)
            for _ in 0..<200 { frame = frame.moved(direction, in: pixels) }
            #expect(frame.moved(direction, in: pixels) == frame)
            frame.place(frame.offset, zoom: 0.2, in: pixels)
            #expect(frame.zoom == 1)
            let square = PhotoFraming.crop(pixels, diameter: 260, offset: frame.offset, zoom: frame.zoom)
            #expect(square.minX >= 0 && square.minY >= 0)
            #expect(square.maxX <= pixels.width && square.maxY <= pixels.height)
            #expect(square.width == min(pixels.width, pixels.height))
        }
    }
}
