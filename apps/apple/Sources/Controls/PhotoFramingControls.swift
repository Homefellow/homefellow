import SwiftUI

/// One geometry for direct manipulation, keyboard and VoiceOver. A tap
/// moves the image by five percent of the circle in the chosen direction.
struct PhotoFramingControls: View {
    let name: String
    let image: Image
    let pixels: CGSize
    let night: Color
    let cream: Color
    let control: Color
    let radius: CGFloat
    @Binding var fit: PhotoFraming
    @State private var dragStart: CGSize?
    @State private var pinchStart: CGFloat?
    private let hole = PhotoFraming.diameter

    var body: some View {
        let size = fit.displayed(pixels)
        VStack(spacing: 8) {
            ZStack {
                night
                image.resizable().frame(width: size.width, height: size.height).offset(fit.offset)
                Rectangle().fill(night.opacity(0.6))
                    .mask {
                        Rectangle().overlay(Circle().frame(width: hole, height: hole)
                            .blendMode(.destinationOut)).compositingGroup()
                    }
                    .allowsHitTesting(false)
                Circle().strokeBorder(cream.opacity(0.9), lineWidth: 2).frame(width: hole, height: hole)
                    .allowsHitTesting(false)
            }
            .frame(width: hole + 40, height: hole + 40)
            .clipShape(RoundedRectangle(cornerRadius: radius, style: .continuous))
            .contentShape(Rectangle())
            .gesture(
                DragGesture().onChanged { drag in
                    let start = dragStart ?? fit.offset
                    dragStart = start
                    fit.place(CGSize(width: start.width + drag.translation.width,
                                     height: start.height + drag.translation.height), zoom: fit.zoom, in: pixels)
                }.onEnded { _ in dragStart = nil }
                .simultaneously(with: MagnifyGesture().onChanged { pinch in
                    let initial = pinchStart ?? fit.zoom
                    pinchStart = initial
                    resize(initial * pinch.magnification)
                }.onEnded { _ in pinchStart = nil })
            )
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("\(name)'s photo")
            .accessibilityValue("\(Int((fit.zoom * 100).rounded())) percent")
            HStack(spacing: 8) {
                Image(systemName: "minus.magnifyingglass").accessibilityHidden(true)
                Slider(value: Binding(get: { fit.zoom }, set: { resize($0) }), in: 1...4)
                    .frame(width: 190)
                    .accessibilityLabel("Size")
                    .accessibilityValue("\(Int((fit.zoom * 100).rounded())) percent")
                Image(systemName: "plus.magnifyingglass").accessibilityHidden(true)
            }
            HStack(spacing: 4) {
                ForEach(PhotoFraming.Step.allCases, id: \.self) { step in
                    let next = fit.moved(step, in: pixels)
                    button("Move picture " + step.rawValue, "arrow." + step.rawValue, disabled: fit == next) {
                        fit = next
                    }
                }
                button("Reset crop", "arrow.counterclockwise", disabled: fit == PhotoFraming()) {
                    fit = PhotoFraming()
                }
            }
        }
        .tint(control)
    }

    private func resize(_ zoom: CGFloat) { fit.place(fit.offset, zoom: zoom, in: pixels) }

    private func button(_ label: String, _ symbol: String, disabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol).frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .buttonStyle(.borderless)
        .accessibilityLabel(label)
        .help(label)
        .disabled(disabled)
    }
}
