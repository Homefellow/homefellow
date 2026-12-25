import Foundation

// The phone's own HTTPS for an `https://` mailbox (crates/ffi `Transport`). Rust calls `post` on the core's own
// queue, never the main thread, and waits for the answer. An answer is bounded while it downloads: one larger
// than Rust would take is cut off as it arrives, never held whole.

/// A POST through URLSession, following no redirects, its answer bounded as it arrives.
final class URLSessionTransport: NSObject, Transport, URLSessionDataDelegate, @unchecked Sendable {
    /// The largest answer taken: the same bound as Rust's.
    static let maxResponse = 32 * 1024 * 1024

    /// One request under way: what has arrived, and how it ended.
    private final class Pending {
        var data = Data()
        var response: HTTPURLResponse?
        var failure: String?
        let done = DispatchSemaphore(value: 0)
    }

    private let lock = NSLock()
    private var pending: [Int: Pending] = [:]
    private lazy var session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        // No answer within 20 s between bytes is no answer; a whole exchange (a photo going out on a slow line)
        // may take a few minutes.
        config.timeoutIntervalForRequest = 20
        config.timeoutIntervalForResource = 300
        config.waitsForConnectivity = false
        return URLSession(configuration: config, delegate: self, delegateQueue: nil)
    }()

    func post(url: String, headers: [Header], body: Data) throws -> Response {
        guard let u = URL(string: url), u.scheme == "https" else { throw TransportError.NoAnswer(reason: "not an https address") }
        guard AppleChannel.current.allowsRequest(u) else { throw TransportError.NoAnswer(reason: "wrong test mailbox") }
        var request = URLRequest(url: u)
        request.httpMethod = "POST"
        request.httpBody = body
        for h in headers { request.setValue(h.value, forHTTPHeaderField: h.name) }
        let task = session.dataTask(with: request)
        let p = Pending()
        lock.withLock { pending[task.taskIdentifier] = p }
        task.resume()
        p.done.wait()
        lock.withLock { pending[task.taskIdentifier] = nil }
        if let failure = p.failure { throw TransportError.NoAnswer(reason: failure) }
        guard let http = p.response else { throw TransportError.NoAnswer(reason: "no readable answer") }
        return Response(status: UInt16(clamping: http.statusCode), body: p.data)
    }

    private func entry(_ task: URLSessionTask) -> Pending? { lock.withLock { pending[task.taskIdentifier] } }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let p = entry(dataTask), let http = response as? HTTPURLResponse else { completionHandler(.cancel); return }
        // Refused at once when the answer says it's larger than will be taken.
        if http.expectedContentLength > Int64(Self.maxResponse) {
            p.failure = "the answer is too large"
            completionHandler(.cancel)
            return
        }
        p.response = http
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard let p = entry(dataTask) else { return }
        if p.data.count + data.count > Self.maxResponse {
            p.failure = "the answer is too large"
            dataTask.cancel()
            return
        }
        p.data.append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let p = entry(task) else { return }
        if let error, p.failure == nil { p.failure = error.localizedDescription }
        p.done.signal()
    }

    // The mailbox never redirects; following one would send a signed request somewhere else.
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}
