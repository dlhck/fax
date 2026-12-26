// The Share entry of Fax. It copies the shared files and web links into a new
// folder of the App Group, and opens Fax with the one-use id of that folder:
//
//   Shares/<id>/links           the http and https links, one on each line
//   Shares/<id>/files/<n>/<name>   a copy of each file
//
// Fax reads the folder and deletes it (`src/share.rs`). The extension sends no
// mail, makes no request and writes no path or link to a log.

import AppKit
import UniformTypeIdentifiers

@objc(ShareViewController)
final class ShareViewController: NSViewController {
    // Fax shows the message, so the extension shows nothing.
    override func loadView() {
        view = NSView(frame: .zero)
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        Task { await share() }
    }

    private func share() async {
        guard let context = extensionContext else { return }
        var folder: URL?
        do {
            let new = try newFolder()
            folder = new.url
            let items = context.inputItems.compactMap { $0 as? NSExtensionItem }
            try await copy(items.flatMap { $0.attachments ?? [] }, to: new.url)
            try await openFax(id: new.id)
            context.completeRequest(returningItems: nil)
        } catch {
            if let folder { try? FileManager.default.removeItem(at: folder) }
            context.cancelRequest(withError: error)
        }
    }

    private func newFolder() throws -> (id: String, url: URL) {
        guard let group = Bundle.main.object(forInfoDictionaryKey: "FaxShareGroup") as? String,
            let container = FileManager.default.containerURL(
                forSecurityApplicationGroupIdentifier: group)
        else { throw CocoaError(.fileNoSuchFile) }
        let id = UUID().uuidString
        let url = container.appendingPathComponent("Shares/\(id)", isDirectory: true)
        try FileManager.default.createDirectory(
            at: url, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        return (id, url)
    }

    private func copy(_ providers: [NSItemProvider], to folder: URL) async throws {
        var links: [String] = []
        for (index, provider) in providers.enumerated() {
            let place = folder.appendingPathComponent("files/\(index)", isDirectory: true)
            if provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
                try await copyFile(of: provider, to: place)
            } else if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
                let url = try await self.url(of: provider, type: .url)
                if ["http", "https"].contains(url.scheme?.lowercased()) {
                    links.append(url.absoluteString)
                }
            } else {
                try await copyData(of: provider, to: place)
            }
        }
        if !links.isEmpty {
            try links.joined(separator: "\n").write(
                to: folder.appendingPathComponent("links"), atomically: true, encoding: .utf8)
        }
    }

    private func url(of provider: NSItemProvider, type: UTType) async throws -> URL {
        let item = try await provider.loadItem(forTypeIdentifier: type.identifier)
        if let url = item as? URL { return url }
        if let data = item as? Data, let url = URL(dataRepresentation: data, relativeTo: nil) {
            return url
        }
        throw CocoaError(.fileReadUnknown)
    }

    private func copyFile(of provider: NSItemProvider, to place: URL) async throws {
        let url = try await self.url(of: provider, type: .fileURL)
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        try copy(url, to: place)
    }

    /// macOS removes the file when the callback returns, so copy it there.
    private func copyData(of provider: NSItemProvider, to place: URL) async throws {
        let type = provider.registeredTypeIdentifiers.first ?? UTType.data.identifier
        try await withCheckedThrowingContinuation { (done: CheckedContinuation<Void, Error>) in
            _ = provider.loadFileRepresentation(forTypeIdentifier: type) { url, error in
                do {
                    guard let url else { throw error ?? CocoaError(.fileReadUnknown) }
                    try self.copy(url, to: place)
                    done.resume()
                } catch {
                    done.resume(throwing: error)
                }
            }
        }
    }

    private nonisolated func copy(_ url: URL, to place: URL) throws {
        let files = FileManager.default
        try files.createDirectory(at: place, withIntermediateDirectories: true)
        let copy = place.appendingPathComponent(url.lastPathComponent)
        // Fax attaches no folder. An empty one is sufficient for its message.
        if try url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory == true {
            try files.createDirectory(at: copy, withIntermediateDirectories: false)
        } else {
            try files.copyItem(at: url, to: copy)
        }
    }

    /// Open the app that contains this extension, not another app with the
    /// scheme `fax`: Fax.app/Contents/PlugIns/FaxShare.appex.
    private func openFax(id: String) async throws {
        let app = Bundle.main.bundleURL
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        guard let url = URL(string: "fax://share?id=\(id)") else { throw CocoaError(.featureUnsupported) }
        _ = try await NSWorkspace.shared.open(
            [url], withApplicationAt: app, configuration: NSWorkspace.OpenConfiguration())
    }
}
