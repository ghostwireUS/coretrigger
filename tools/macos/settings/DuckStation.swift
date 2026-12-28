// The PlayStation had two light guns, and most games take only one of them. Before a game opens,
// DuckStation's first controller is set to the one it takes.

import AppKit

enum PSGun: String, CaseIterable, Identifiable {
    case guncon, justifier
    var id: Self { self }
    /// DuckStation's name for it, and everyone else's.
    var name: String { self == .guncon ? "GunCon" : "Justifier" }

    /// Games that take only the Justifier; the rest take the GunCon, or both. From DuckStation's
    /// game database, but for Revolution X, which that has as a GunCon game: it came out in 1996,
    /// before there was a GunCon.
    private static let justifierOnly = [
        "area 51", "crypt killer", "henry explorers", "die hard trilogy", "horned owl",
        "lethal enforcers", "mighty hits", "rebel assault", "revolution x", "silent hill",
    ]

    /// By the game's name or its file's.
    static func guess(_ names: String...) -> PSGun {
        for name in names {
            let words = name.lowercased().split { !$0.isLetter && !$0.isNumber }
            let plain = " " + words.joined(separator: " ") + " "
            // Their successors take both.
            if plain.contains(" trilogy 2 ") || plain.contains(" mighty hits special ") { return .guncon }
            if justifierOnly.contains(where: { plain.contains(" \($0) ") }) { return .justifier }
        }
        return .guncon
    }
}

enum DuckStation {
    static let id = "com.github.stenzek.duckstation"
    static let settings = FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Application Support/DuckStation/settings.ini")

    /// Plug `gun` into the first controller port. Only while DuckStation is closed: it reads the
    /// file when it starts, and writes over it. Without the file it has not been set up yet, and
    /// asks its own questions first.
    static func plugIn(_ gun: PSGun) throws {
        guard FileManager.default.fileExists(atPath: settings.path) else { return }
        let old = try String(contentsOf: settings, encoding: .utf8)
        try replace(settings, old, with(gun, old))
    }

    /// `ini` with the gun in `[Pad1]`. A gun's bindings that are there already are kept, so
    /// changes made in DuckStation last; a gamepad's are not a gun's.
    static func with(_ gun: PSGun, _ ini: String) -> String {
        var lines = ini.components(separatedBy: "\n")
        if !lines.contains(where: { $0.trimmingCharacters(in: .whitespaces) == "[Pad1]" }) {
            if lines.last == "" { lines.removeLast() }
            lines += ["", "[Pad1]", ""]
        }
        let start = lines.firstIndex { $0.trimmingCharacters(in: .whitespaces) == "[Pad1]" }! + 1
        var end = lines[start...].firstIndex { $0.hasPrefix("[") } ?? lines.endIndex
        while end > start, lines[end - 1].trimmingCharacters(in: .whitespaces).isEmpty { end -= 1 }

        var pad = Array(lines[start..<end])
        func key(_ line: String) -> String {
            line.split(separator: "=").first.map { $0.trimmingCharacters(in: .whitespaces) } ?? ""
        }
        let type = pad.first { key($0) == "Type" }?.split(separator: "=").last?.trimmingCharacters(in: .whitespaces)
        let wasGun = PSGun.allCases.contains { $0.name == type }
        func put(_ k: String, _ v: String, replace: Bool) {
            if let i = pad.firstIndex(where: { key($0) == k }) {
                if replace { pad[i] = "\(k) = \(v)" }
            } else {
                pad.append("\(k) = \(v)")
            }
        }
        put("Type", gun.name, replace: true)
        // The gun's rear buttons send 1 and 5.
        let buttons = gun == .guncon ? ("A", "B") : ("Start", "Back")
        for (k, v) in [("Pointer", "Pointer-0"), ("Trigger", "Pointer-0/LeftButton"),
                       ("ShootOffscreen", "Pointer-0/RightButton"),
                       (buttons.0, "Keyboard/1"), (buttons.1, "Keyboard/5")] {
            put(k, v, replace: !wasGun)
        }
        lines.replaceSubrange(start..<end, with: pad)
        return lines.joined(separator: "\n")
    }
}
