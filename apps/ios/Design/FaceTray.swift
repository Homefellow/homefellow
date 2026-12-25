import PhotosUI
import SwiftUI
import UIKit

// The face tray (docs/app.md, "Faces", sections 2 and 15), for setup's cast page and Home alike: a photo always
// comes first (a menu with Choose a photo and Take a photo), then their letter (a finished choice), then the
// painted faces, the kind's own first, and last All faces, a sheet of every face in groups. A photo is fitted into
// the circle with one drag and pinch. A face chosen paints in with the ring of light. The household's own picture,
// the lit house, isn't offered for anyone.

/// Two rows: Add a photo, their letter, the painted faces, All faces.
struct FaceTray: View {
    let name: String
    let id: String
    let type: EntityType
    var kind: String?
    /// The picture chosen now: a face's id, a file's id, or nil for the letter.
    let current: String?
    /// A photo chosen in this tray but not yet saved.
    var pendingPhoto: UIImage?
    /// Whose picture it is is the person's own ("A picture for you"): the letter's tile says "Your letter".
    var isSelf = false
    /// Faces someone else in the household already has: offered after the rest.
    var used: Set<String> = []
    let pick: (PictureChoice) -> Void

    @State private var library = false
    @State private var camera = false
    @State private var item: PhotosPickerItem?
    @State private var fitting: FittingPhoto?
    @State private var allFaces = false
    @State private var ringFor: String?

    @Environment(\.dynamicTypeSize) private var typeSize
    /// A tile's side: 56 pt, growing a little with the text.
    private var side: CGFloat { PictureSize.tray.side(at: typeSize) }

    /// The face the tray opened with, held so a face tapped here stays where it is under the finger.
    @State private var openedWith: String??

    /// The kind's faces, with the one chosen when the tray opened first so it's in view, and one chosen from All
    /// faces that isn't among them brought in first too.
    private var trayFaces: [Face] {
        let own = FaceTrayOrder.own(for: type, kind: kind)
        var all = Array(FaceTrayOrder.usedLast(own, used: used).prefix(24))
        for id in [(openedWith ?? current), current] {
            guard let id, let face = Faces.named(id), all.first?.id != id else { continue }
            if id == current, id != (openedWith ?? current), all.contains(where: { $0.id == id }) { continue }
            all = [face] + all.filter { $0.id != id }
        }
        return all
    }

    var body: some View {
        // Two rows that scroll sideways, 12 pt apart: Add a photo first, the letter second, the faces, and All faces
        // last. About eight faces are in view at once.
        ScrollView(.horizontal, showsIndicators: false) {
            LazyHGrid(rows: [GridItem(.fixed(side + 6), spacing: Space.s), GridItem(.fixed(side + 6), spacing: Space.s)], spacing: Space.s) {
                photoTile
                letterTile
                ForEach(trayFaces) { face in faceTile(face) }
                allFacesTile
            }
            .padding(.horizontal, Space.margin)
            .padding(.vertical, Space.xs)
        }
        .onAppear { if openedWith == nil { openedWith = .some(current) } }
        .photosPicker(isPresented: $library, selection: $item, matching: .images, preferredItemEncoding: .compatible)
        .onChange(of: item) { _, picked in
            guard let picked else { return }
            Task {
                // A large photo is decoded and drawn smaller off the main thread.
                if let data = try? await picked.loadTransferable(type: Data.self),
                   let image = await Task.detached(priority: .userInitiated, operation: { UIImage(data: data).map { PhotoFit.upright($0, longest: 2048) } }).value {
                    fitting = FittingPhoto(image: image)
                }
                item = nil
            }
        }
        .fullScreenCover(isPresented: $camera) {
            CameraPicker { image in
                Task {
                    let small = await Task.detached(priority: .userInitiated) { PhotoFit.upright(image, longest: 2048) }.value
                    fitting = FittingPhoto(image: small)
                }
            }
            .ignoresSafeArea()
        }
        .sheet(item: $fitting) { f in
            PhotoFit(name: name, image: f.image) { cropped in pick(.photo(cropped)) }
        }
        .sheet(isPresented: $allFaces) {
            AllFacesSheet(type: type, kind: kind, current: current) { face in choose(face) }
        }
    }

    private var photoTile: some View {
        Menu {
            Button("Choose a photo", systemImage: "photo.on.rectangle") { library = true }
            if CameraPicker.isAvailable {
                Button("Take a photo", systemImage: "camera") { camera = true }
            }
        } label: {
            ZStack {
                if let pendingPhoto {
                    Image(uiImage: pendingPhoto).resizable().scaledToFill()
                } else {
                    Circle().fill(Palette.row)
                    Image(systemName: "camera").font(.system(size: side * 0.36, weight: .medium)).foregroundStyle(Palette.ink)
                }
            }
            .frame(width: side, height: side)
            .clipShape(Circle())
            .overlay(Circle().strokeBorder(Palette.ink.opacity(0.35), style: StrokeStyle(lineWidth: 1, dash: pendingPhoto == nil ? [4, 3] : [])))
            .padding(3)
        }
        .accessibilityLabel("Add a photo")
    }

    private var letterTile: some View {
        Button {
            Haptics.selection()
            pick(.letter)
        } label: {
            PictureView(picture: nil, name: name.isEmpty ? "?" : name, id: id, size: .tray)
                .padding(3)
                .overlay(Circle().strokeBorder(Palette.ink, lineWidth: current == nil && pendingPhoto == nil ? 2 : 0))
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(FaceTrayOrder.letterCaption(isSelf: isSelf))
        .accessibilityAddTraits(current == nil && pendingPhoto == nil ? .isSelected : [])
    }

    private func faceTile(_ face: Face) -> some View {
        let chosen = current == face.id && pendingPhoto == nil
        return Button { choose(face) } label: {
            PictureView(picture: face.id, name: name, id: id, size: .tray)
                .padding(3)
                .overlay(Circle().strokeBorder(Palette.ink, lineWidth: chosen ? 2 : 0))
                .ringOfLight(trigger: ringFor == face.id)
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(face.label)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    private var allFacesTile: some View {
        Button { allFaces = true } label: {
            ZStack {
                Circle().strokeBorder(Palette.ink.opacity(0.35), lineWidth: 1)
                Text("All faces").font(.custom(OnestWeight.medium.face, fixedSize: side * 0.2)).foregroundStyle(Palette.ink)
                    .multilineTextAlignment(.center)
            }
            .frame(width: side, height: side)
            .padding(3)
        }
        .buttonStyle(.padRow)
        .accessibilityLabel("All faces")
    }

    private func choose(_ face: Face) {
        Haptics.success()
        ringFor = face.id
        pick(.face(face.id))
    }
}

/// A photo waiting to be fitted.
struct FittingPhoto: Identifiable {
    let id = UUID()
    let image: UIImage
}

/// Every face, in groups, as a sheet.
struct AllFacesSheet: View {
    let type: EntityType
    var kind: String?
    let current: String?
    let pick: (Face) -> Void
    @Environment(\.dismiss) private var dismiss

    private var groups: [(title: String, faces: [Face])] {
        let all = FaceTrayOrder.faces(for: type, kind: kind)
        let made = Faces.groups.map { (title: $0.heading, faces: all.filter($0.has)) }.filter { !$0.faces.isEmpty }
        // The kind's own group first, as the tray has it.
        let firstID = all.first?.id
        return made.sorted { a, _ in a.faces.contains { $0.id == firstID } }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.l) {
                    ForEach(groups, id: \.title) { g in
                        VStack(alignment: .leading, spacing: Space.xs) {
                            Text(g.title).hfText(.heading).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 72), spacing: Space.s)], spacing: Space.s) {
                                ForEach(g.faces) { face in
                                    Button {
                                        pick(face)
                                        dismiss()
                                    } label: {
                                        PictureView(picture: face.id, name: face.label, id: face.id, size: .portrait)
                                            .padding(3)
                                            .overlay(Circle().strokeBorder(Palette.ink, lineWidth: current == face.id ? 2 : 0))
                                    }
                                    .buttonStyle(.padRow)
                                    .accessibilityLabel(face.label)
                                }
                            }
                        }
                    }
                }
                .sideMargins()
                .padding(.vertical, Space.m)
            }
            .sheetBackground()
            .navigationTitle("All faces")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
    }
}

/// "Fit Biscuit's photo": the photo under a 260 pt circle, moved with one drag and pinch, Use photo and Cancel.
struct PhotoFit: View {
    let name: String
    let image: UIImage
    let use: (UIImage) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var fit = PhotoFraming()
    @SwiftUI.AppStorage("home.photoLineShown") private var lineShown = false
    @State private var showLine = false

    var body: some View {
        NavigationStack {
            VStack(spacing: Space.m) {
                ScrollView {
                    VStack(spacing: Space.m) {
                        PhotoFramingControls(name: name, image: Image(uiImage: image), pixels: image.size,
                                             night: Palette.night, cream: Palette.cream, control: Palette.ink,
                                             radius: 12, fit: $fit)
                        if showLine {
                            Text("Photos stay on your family's phones.").hfText(.body).foregroundStyle(Palette.ink2)
                                .multilineTextAlignment(.center).sideMargins()
                        }
                    }
                    .padding(.vertical, Space.m)
                    .frame(maxWidth: .infinity)
                }
                Button("Use photo") {
                    lineShown = true
                    use(Photos.crop(image, diameter: PhotoFraming.diameter, offset: fit.offset, zoom: fit.zoom))
                    dismiss()
                }
                .buttonStyle(.main)
                .sideMargins()
            }
            .padding(.bottom, Space.m)
            .frame(maxWidth: .infinity)
            .sheetBackground()
            .navigationTitle("Fit \(name)'s photo")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
            .onAppear { showLine = !lineShown }
        }
        .presentationDetents([.large])
    }

    /// Drawn upright and shrunk so its longer side is at most `longest` pixels.
    nonisolated static func upright(_ image: UIImage, longest: CGFloat) -> UIImage {
        let w = image.size.width * image.scale, h = image.size.height * image.scale
        let k = min(1, longest / max(w, h, 1))
        let size = CGSize(width: (w * k).rounded(), height: (h * k).rounded())
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        return UIGraphicsImageRenderer(size: size, format: format).image { _ in image.draw(in: CGRect(origin: .zero, size: size)) }
    }
}

/// The camera, for "Take a photo".
struct CameraPicker: UIViewControllerRepresentable {
    let picked: (UIImage) -> Void
    @Environment(\.dismiss) private var dismiss

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let p = UIImagePickerController()
        p.sourceType = .camera
        p.delegate = context.coordinator
        return p
    }

    func updateUIViewController(_ controller: UIImagePickerController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(self) }

    final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let parent: CameraPicker
        init(_ parent: CameraPicker) { self.parent = parent }

        func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
            if let image = info[.originalImage] as? UIImage { parent.picked(image) }
            parent.dismiss()
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { parent.dismiss() }
    }

    static var isAvailable: Bool { UIImagePickerController.isSourceTypeAvailable(.camera) }
}
