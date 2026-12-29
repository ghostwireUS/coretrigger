// The Dreamcast took one kind of light gun, plugged in in place of the first controller. Flycast
// keeps that choice for all games, so one played with a gamepad since would have undone it.

import Foundation

enum Flycast {
    static let id = "com.flyinghead.Flycast"
    static let settings = FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Application Support/Flycast/emu.cfg")
    /// `MDT_LightGun` in Flycast's maple_cfg.h.
    private static let lightGun = "7"

    /// The console's light gun games: a disc's name can then tell which console it is for.
    static let games = [
        "confidential mission", "house of the dead 2", "virtua cop 2", "death crimson",
        "sega smash pack",
    ]

    /// Only while Flycast is closed: it reads the file when it starts, and writes over it.
    /// Without the file it has never been opened, and has no settings to change yet.
    static func plugIn() throws {
        guard FileManager.default.fileExists(atPath: settings.path) else { return }
        let old = try String(contentsOf: settings, encoding: .utf8)
        try replace(settings, old, with(old))
    }

    static func with(_ cfg: String) -> String {
        var lines = cfg.components(separatedBy: "\n")
        guard let head = lines.firstIndex(of: "[input]") else {
            return cfg + (cfg.isEmpty || cfg.hasSuffix("\n") ? "" : "\n") + "[input]\ndevice1 = \(lightGun)\n"
        }
        let end = lines[(head + 1)...].firstIndex { $0.hasPrefix("[") } ?? lines.endIndex
        let line = "device1 = \(lightGun)"
        if let i = lines[head..<end].firstIndex(where: {
            $0.split(separator: "=").first?.trimmingCharacters(in: .whitespaces) == "device1"
        }) {
            lines[i] = line
        } else {
            lines.insert(line, at: head + 1)
        }
        return lines.joined(separator: "\n")
    }
}

/// Write an emulator's settings if they changed, keeping once how they were before this app first
/// touched them.
func replace(_ file: URL, _ old: String, _ new: String) throws {
    guard new != old else { return }
    let backup = file.appendingPathExtension("before-coretrigger")
    // Or before it was renamed, when it had another name for the copy.
    let older = file.appendingPathExtension("before-sindenrs")
    if ![backup, older].contains(where: { FileManager.default.fileExists(atPath: $0.path) }) {
        try FileManager.default.copyItem(at: file, to: backup)
    }
    try new.write(to: file, atomically: true, encoding: .utf8)
}
