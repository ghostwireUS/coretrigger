// What a button on the gun can do, in the config's words and in plain ones.

import AppKit

struct GunButton: Identifiable {
    let id: String
    let bit: Int
    let label: String
}

/// `bit` is the button's place in the gun's reports, which is not the order of the button map:
/// measured, see the table in docs/macos-notes.md ("Buttons, trigger, d-pad").
let gunButtons = [
    GunButton(id: "trigger", bit: 0, label: "Trigger"),
    GunButton(id: "pump", bit: 1, label: "Pump"),
    GunButton(id: "front_left", bit: 2, label: "Front left"),
    GunButton(id: "front_right", bit: 3, label: "Front right"),
    GunButton(id: "rear_left", bit: 4, label: "Rear left"),
    GunButton(id: "rear_right", bit: 5, label: "Rear right"),
    GunButton(id: "up", bit: 8, label: "D-pad up"),
    GunButton(id: "down", bit: 9, label: "D-pad down"),
    GunButton(id: "left", bit: 10, label: "D-pad left"),
    GunButton(id: "right", bit: 11, label: "D-pad right"),
]

/// As in the driver's `Buttons::default`.
let defaultActions = [
    "trigger": "mouse_left", "front_left": "mouse_right", "rear_left": "key:1",
    "front_right": "mouse_middle", "rear_right": "key:5", "up": "key:up", "down": "key:down",
    "left": "key:left", "right": "key:right", "pump": "mouse_right",
]

let mouseActions = ["mouse_left", "mouse_right", "mouse_middle"]
let keyActions = ["return", "space", "escape", "tab", "up", "down", "left", "right"].map { "key:\($0)" }
let functionActions = (1...12).map { "key:f\($0)" }
let numberActions = "1234567890".map { "key:\($0)" }
let letterActions = "abcdefghijklmnopqrstuvwxyz".map { "key:\($0)" }
let gunActions = ["pause", "turbo", "turbo_reload"]

func actionLabel(_ a: String) -> String {
    let named = [
        "none": "Nothing", "mouse_left": "Left click", "mouse_right": "Right click",
        "mouse_middle": "Middle click", "pause": "Pause the gun", "turbo": "Rapid fire",
        "turbo_reload": "Rapid fire with reload", "border_toggle": "Show or hide the border",
        "key:return": "Return", "key:enter": "Return", "key:space": "Space", "key: ": "Space",
        "key:escape": "Escape", "key:esc": "Escape", "key:tab": "Tab", "key:up": "Up arrow",
        "key:down": "Down arrow", "key:left": "Left arrow", "key:right": "Right arrow",
    ]
    if let n = named[a] { return n }
    if a.hasPrefix("key:") {
        let k = String(a.dropFirst(4))
        return k.count == 1 && k != k.lowercased() ? "Shift-\(k) key" : "\(k.uppercased()) key"
    }
    if a.hasPrefix("joy:") { return "Joystick button \(a.dropFirst(4))" }
    return a
}

/// The action for a key pressed on the keyboard, if the gun can send that key.
func actionFor(_ e: NSEvent) -> String? {
    let codes: [UInt16: String] = [
        36: "return", 76: "return", 53: "escape", 48: "tab", 49: "space",
        123: "left", 124: "right", 125: "down", 126: "up",
        122: "f1", 120: "f2", 99: "f3", 118: "f4", 96: "f5", 97: "f6",
        98: "f7", 100: "f8", 101: "f9", 109: "f10", 103: "f11", 111: "f12",
    ]
    if let k = codes[e.keyCode] { return "key:\(k)" }
    guard let c = e.charactersIgnoringModifiers?.lowercased(), c.count == 1,
          c.range(of: "^[a-z0-9+,.-]$", options: .regularExpression) != nil
    else { return nil }
    return "key:\(c)"
}
