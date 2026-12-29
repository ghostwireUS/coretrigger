// The window's side of the driver's socket (src/ui.rs), and the state every page shows.

import AppKit
import SwiftUI

typealias Dict = [String: Any]

/// One request to the running driver. Blocking; call off the main thread.
enum Driver {
    static let path = (NSTemporaryDirectory() as NSString).appendingPathComponent("coretrigger-ui.sock")

    /// The reply's JSON and whatever bytes follow it, or nil if no driver is running.
    static func ask(_ command: String, _ body: String = "") -> (Dict, Data)? {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { return nil }
        defer { close(fd) }
        var on: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var limit = timeval(tv_sec: 2, tv_usec: 0)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &limit, socklen_t(MemoryLayout<timeval>.size))
        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let room = MemoryLayout.size(ofValue: addr.sun_path)
        guard path.utf8.count < room else { return nil }
        withUnsafeMutableBytes(of: &addr.sun_path) { $0.copyBytes(from: Array(path.utf8)) }
        let linked = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard linked == 0 else { return nil }
        let request = Array((command + "\n" + body).utf8)
        guard write(fd, request, request.count) == request.count else { return nil }
        shutdown(fd, SHUT_WR)
        var reply = Data()
        var buffer = [UInt8](repeating: 0, count: 65536)
        while true {
            let n = read(fd, &buffer, buffer.count)
            guard n >= 0 else { return nil }
            if n == 0 { break }
            reply.append(buffer, count: n)
        }
        guard let end = reply.firstIndex(of: 10),
              let json = try? JSONSerialization.jsonObject(with: reply[..<end]) as? Dict
        else { return nil }
        return (json, Data(reply[(end + 1)...]))
    }
}

struct Change {
    let path: [String]
    /// nil takes the setting out, so what lies under it counts again.
    let value: Any?

    private static func quote(_ s: String) -> String {
        var out = "\""
        for c in s.unicodeScalars {
            switch c {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case _ where c.value < 0x20 || c.value == 0x7f: out += String(format: "\\u%04X", c.value)
            default: out.unicodeScalars.append(c)
            }
        }
        return out + "\""
    }

    var toml: String {
        let head = "[[change]]\npath = [" + path.map(Self.quote).joined(separator: ", ") + "]\n"
        guard let value else { return head }
        let v: String
        switch value {
        case let b as Bool: v = b ? "true" : "false"
        case let i as Int: v = String(i)
        case let d as Double: v = String(d)
        default: v = Self.quote("\(value)")
        }
        return head + "value = \(v)\n"
    }
}

struct Gun: Identifiable {
    var id: String
    /// False when the gun would not tell its id, so nothing can be saved for it alone.
    var known: Bool
    var name: String
    var frames: Int
    var found: Int
    var fps: Double
    var aim: CGPoint?
    var pressed: Set<Int>
    var settings: Dict
}

struct CameraPicture {
    var image: CGImage
    var aim: CGPoint
    /// Around the border, in fractions of the picture; empty when it is not seen.
    var outline: [CGPoint]
}

struct CalibrationResult: Equatable {
    var shots, reached, targets: Int
    var mean, expected: Double
    var saved: Bool
}

enum Phase { case connecting, stopped, starting, running, restarting, calibrating }

func at(_ d: Dict, _ path: [String]) -> Any? {
    path.dropLast().reduce(d as Dict?) { $0?[$1] as? Dict }?[path.last ?? ""]
}

private func set(_ d: inout Dict, _ path: ArraySlice<String>, _ value: Any?) {
    guard let first = path.first else { return }
    if path.count == 1 {
        d[first] = value
    } else if value == nil && d[first] == nil {
        return
    } else {
        var inner = d[first] as? Dict ?? [:]
        set(&inner, path.dropFirst(), value)
        d[first] = inner
    }
}

private func point(_ v: Any?) -> CGPoint? {
    guard let a = v as? [Double], a.count == 2 else { return nil }
    return CGPoint(x: a[0], y: a[1])
}

final class Model: ObservableObject {
    @Published var phase = Phase.connecting
    @Published var global: Dict = [:]
    @Published var display: Dict = [:]
    /// The guns attached now or, for the moments the driver takes to restart, just before.
    @Published var guns: [Gun] = []
    @Published var problem: String?
    @Published var configError: String?
    @Published var saveError: String?
    @Published var borderShown = true
    @Published var calibration: CalibrationResult?
    @Published var calibrationError: String?
    @Published var picture: CameraPicture?
    /// Share of the last few seconds' pictures with the border in them, by gun.
    @Published var seen: [String: Double] = [:]
    @Published var gunID: String?
    @Published var saving = false
    @Published var gameTables: Dict = [:]
    @Published var playNote: String?

    var wantsPicture = false
    var wantsButtons = false

    private let queue = DispatchQueue(label: "driver")
    private var timer: Timer?
    private var asking = false
    private var nextAsk = Date.distantPast
    private var pending: [Change] = []
    private var sending = false
    private var lastSeenGuns = Date.distantPast
    private var startedAt = Date.distantPast
    private var history: [String: [(Date, Int, Int)]] = [:]

    init() {
        let t = Timer(timeInterval: 0.1, repeats: true) { [weak self] _ in self?.tick() }
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    var gun: Gun? { guns.first { $0.id == gunID } ?? guns.first }
    /// Offer the recoil settings: the gun is said to have it, or it is on already.
    var hasRecoil: Bool {
        guard let s = gun?.settings else { return false }
        return s["has_recoil"] as? Bool ?? false || at(s, ["recoil", "enabled"]) as? Bool ?? false
    }

    func setHasRecoil(_ on: Bool) {
        // Without the page there would be no way to turn it off, so do that too.
        let off: [([String], Any)] = on ? [] : [(["recoil", "enabled"], false)]
        saveGun([(["has_recoil"], on)] + off)
    }

    var ready: Bool { [.running, .restarting, .calibrating].contains(phase) }

    // MARK: Reading

    private func tick() {
        flush()
        guard !asking, Date() >= nextAsk else { return }
        // Asking costs the driver time it could spend tracking, so only often while it shows.
        let watched = NSApp.isActive && NSApp.windows.contains { $0.isVisible && $0.occlusionState.contains(.visible) }
        nextAsk = Date().addingTimeInterval(!watched && phase != .starting ? 1 : wantsPicture || wantsButtons ? 0.05 : 0.4)
        asking = true
        let picture = wantsPicture
        queue.async {
            let state = Driver.ask("state")?.0
            let frame = picture ? Driver.ask("frame") : nil
            let shown = frame.flatMap { Self.decode($0.0, $0.1) }
            DispatchQueue.main.async {
                self.asking = false
                self.take(state)
                self.picture = picture ? shown : nil
            }
        }
    }

    private func take(_ s: Dict?) {
        guard let s else {
            // Give a driver that was just started time to come up.
            phase = Date().timeIntervalSince(startedAt) < 10 ? .starting : .stopped
            guns = []
            return
        }
        switch s["phase"] as? String {
        case "running": phase = .running
        case "calibrating": phase = .calibrating
        default: phase = .restarting
        }
        startedAt = .distantPast
        problem = s["problem"] as? String
        configError = s["config_error"] as? String
        calibrationError = s["calibration_error"] as? String
        calibration = (s["calibration"] as? Dict).map {
            CalibrationResult(shots: $0["shots"] as? Int ?? 0, reached: $0["reached"] as? Int ?? 0,
                              targets: $0["targets"] as? Int ?? 0, mean: $0["mean"] as? Double ?? 0,
                              expected: $0["expected"] as? Double ?? 0, saved: $0["saved"] as? Bool ?? false)
        }
        if let b = s["border"] as? Bool { borderShown = b }
        let settings = s["settings"] as? Dict ?? [:]
        global = settings["global"] as? Dict ?? [:]
        display = settings["display"] as? Dict ?? [:]
        gameTables = s["games"] as? Dict ?? [:]
        let now = Date()
        let fresh = (s["guns"] as? [Dict] ?? []).map { g -> Gun in
            let id = g["id"] as? String
            let name = g["name"] as? String ?? ""
            let settings = g["settings"] as? Dict ?? [:]
            return Gun(id: id ?? name, known: id != nil,
                       name: settings["name"] as? String ?? name,
                       frames: g["frames"] as? Int ?? 0, found: g["found"] as? Int ?? 0,
                       fps: g["fps"] as? Double ?? 0, aim: point(g["aim"]),
                       pressed: Set(g["pressed"] as? [Int] ?? []), settings: settings)
        }.sorted { $0.name < $1.name }
        if !fresh.isEmpty {
            guns = fresh
            lastSeenGuns = now
        } else if phase != .calibrating, now.timeIntervalSince(lastSeenGuns) > 6 {
            guns = []
        }
        for g in fresh { track(g, now) }
        for c in pending { apply(c) }
    }

    private func track(_ g: Gun, _ now: Date) {
        var h = history[g.id] ?? []
        if let last = h.last, g.frames < last.1 { h = [] }
        h.append((now, g.frames, g.found))
        h.removeAll { now.timeIntervalSince($0.0) > 3 }
        history[g.id] = h
        if let first = h.first, g.frames > first.1 {
            seen[g.id] = Double(g.found - first.2) / Double(g.frames - first.1)
        } else {
            seen[g.id] = 0
        }
    }

    private static func decode(_ info: Dict, _ bytes: Data) -> CameraPicture? {
        guard let w = info["w"] as? Int, let h = info["h"] as? Int, w > 0, h > 0, bytes.count == w * h,
              let provider = CGDataProvider(data: bytes as CFData),
              let image = CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 8, bytesPerRow: w,
                                  space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGBitmapInfo(rawValue: 0),
                                  provider: provider, decode: nil, shouldInterpolate: true,
                                  intent: .defaultIntent)
        else { return nil }
        return CameraPicture(image: image, aim: point(info["aim"]) ?? .zero,
                             outline: (info["outline"] as? [Any] ?? []).compactMap(point))
    }

    // MARK: Changing

    /// Save settings. They show at once; the driver saves them and restarts itself with them.
    func save(_ changes: [Change]) {
        saveError = nil
        for c in changes {
            pending.removeAll { $0.path == c.path }
            pending.append(c)
            apply(c)
        }
        saving = true
    }

    /// With a game in use, what is changed is the game's (see Games.swift).
    func saveScreen(_ screen: String) {
        save([Change(path: (game.map { ["games", $0.id] } ?? ["global"]) + ["screen"], value: screen)])
    }

    /// Into the display profile in use, if there is one: it would hide the plain setting.
    func saveDisplay(_ key: String, _ value: Any) {
        let base = game.map { ["games", $0.id, "display"] } ?? (global["profile"] as? String).map { ["profiles", $0] } ?? ["display"]
        save([Change(path: base + [key], value: value)])
    }

    /// Which way up the gun's camera is, whatever is played. The other setting follows it.
    func saveCameraFlip(_ flip: String) {
        save([Change(path: ["display", "flip"], value: flip == "auto" ? nil : flip),
              Change(path: ["display", "orientation"], value: nil)])
    }

    func saveGun(_ values: [([String], Any)]) {
        guard let g = gun, g.known else { return }
        save(values.map { path, value in
            // Whether the gun has recoil is a fact about the gun, whatever is played.
            let base = path == ["has_recoil"] ? nil : game.map { ["games", $0.id, "gun"] }
            return Change(path: (base ?? ["guns", g.id]) + path, value: value)
        })
    }

    private func apply(_ c: Change) {
        switch c.path.first {
        case "global": set(&global, c.path.dropFirst(), c.value)
        case "display": set(&display, c.path.dropFirst(), c.value)
        case "profiles": set(&display, c.path.dropFirst(2), c.value)
        case "games":
            set(&gameTables, c.path.dropFirst(), c.value)
            // And where it shows, if it is the game in use. What is under a setting taken out
            // comes with the driver's next answer.
            guard let value = c.value, c.path.count > 2, c.path[1] == game?.id else { break }
            switch c.path[2] {
            case "screen": global["screen"] = value
            case "display": set(&display, c.path.dropFirst(3), value)
            case "gun": for i in guns.indices { set(&guns[i].settings, c.path.dropFirst(3), value) }
            default: break
            }
        case "guns":
            if let i = guns.firstIndex(where: { $0.id == c.path[1] }) {
                set(&guns[i].settings, c.path.dropFirst(2), c.value)
            }
        default: break
        }
    }

    private func flush() {
        guard !pending.isEmpty, !sending, phase == .running else { return }
        sending = true
        let batch = pending
        queue.async {
            let reply = Driver.ask("set", batch.map(\.toml).joined())?.0
            DispatchQueue.main.async {
                self.sending = false
                // Between sessions: keep the changes and try again.
                if reply == nil || reply?["busy"] != nil { return }
                self.pending.removeAll { p in
                    batch.contains { $0.path == p.path && $0.toml == p.toml }
                }
                self.saveError = reply?["error"] as? String
                self.saving = !self.pending.isEmpty
                if self.phase == .running { self.phase = .restarting }
            }
        }
    }

    func send(_ command: String) {
        queue.async { _ = Driver.ask(command) }
    }

    func calibrate() {
        calibration = nil
        calibrationError = nil
        send("calibrate")
    }

    func showBorder(_ on: Bool) {
        borderShown = on
        send(on ? "border on" : "border off")
    }

    /// Start the driver: the app this one sits inside (CoreTrigger.app/Contents/Helpers).
    func start() {
        let app = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent()
        guard app.pathExtension == "app" else {
            saveError = "CoreTrigger.app was not found around this window's app."
            return
        }
        startedAt = Date()
        phase = .starting
        NSWorkspace.shared.openApplication(at: app, configuration: .init()) { _, error in
            guard let error else { return }
            DispatchQueue.main.async {
                self.startedAt = .distantPast
                self.saveError = error.localizedDescription
            }
        }
    }
}
