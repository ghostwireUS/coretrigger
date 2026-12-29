import AppKit
import SwiftUI

// MARK: Home

struct HomePage: View {
    @EnvironmentObject var model: Model
    @Binding var page: Page

    var body: some View {
        Form {
            Section {
                HStack(spacing: 14) {
                    Image(systemName: icon).font(.system(size: 34)).foregroundStyle(tint).frame(width: 44)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(headline).font(.title2.weight(.semibold))
                        Text(detail).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer()
                    if model.phase == .stopped {
                        Button("Start") { model.start() }.controlSize(.large).buttonStyle(.borderedProminent)
                    } else if model.phase == .running {
                        Button("Stop") { model.send("quit") }.controlSize(.large)
                            .help("Stop following the gun and take the border off the screen")
                    }
                }
                .padding(.vertical, 6)
                if noPicture {
                    Button("Open Camera Privacy Settings…") {
                        let pane = "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera"
                        if let url = URL(string: pane) { NSWorkspace.shared.open(url) }
                    }
                }
            }
            if model.ready {
                Section("Now") {
                    LabeledContent("Setup") {
                        Button { page = .games } label: {
                            HStack(spacing: 5) {
                                Text(model.game?.name ?? "Usual")
                                Image(systemName: "chevron.right").font(.caption).foregroundStyle(.tertiary)
                            }
                        }
                        .buttonStyle(.plain)
                    }
                    LabeledContent("Playing on", value: Displays.current(model.global["screen"] as? String)?.label ?? "–")
                    LabeledContent("Gun", value: model.gun?.name ?? "Not connected")
                    if let g = model.gun {
                        LabeledContent("Sees the border") {
                            Text(sees(g)).monospacedDigit()
                        }
                        LabeledContent("Camera speed") {
                            Text("\(Int(g.fps.rounded())) pictures a second").monospacedDigit()
                        }
                    }
                    Toggle("Show the border on the screen", isOn: Binding(
                        get: { model.borderShown }, set: { model.showBorder($0) }))
                }
                if let g = model.gun {
                    Section {
                        Toggle("My gun has recoil", isOn: Binding(
                            get: { model.hasRecoil }, set: { model.setHasRecoil($0) }))
                            .disabled(!g.known)
                    } footer: {
                        Text("Adds a Recoil page for setting how it kicks.")
                    }
                }
                Section("Set up") {
                    step(.display, "Choose the display you play on")
                    step(.aim, "Calibrate, so shots land where you aim")
                    step(.buttons, "Choose what each button does")
                    step(.games, "Keep a setup for each game")
                }
            }
        }
        .formStyle(.grouped)
    }

    private func step(_ p: Page, _ text: String) -> some View {
        Button { page = p } label: {
            HStack {
                Label(text, systemImage: p.icon)
                Spacer()
                Image(systemName: "chevron.right").foregroundStyle(.tertiary)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func sees(_ g: Gun) -> String {
        let s = model.seen[g.id] ?? 0
        return s == 0 ? "No – point it at the screen" : "\(Int((s * 100).rounded()))% of the time"
    }

    /// Running, a gun attached, and not one picture from its camera.
    private var noPicture: Bool {
        model.phase == .running && (model.guns.first.map { $0.frames == 0 } ?? (model.problem != nil))
    }

    private var good: Bool { model.phase == .running && model.gun != nil && !noPicture }
    private var icon: String { good ? "checkmark.circle.fill" : model.phase == .stopped ? "power.circle" : "circle.dotted" }
    private var tint: Color { good ? .green : model.problem != nil ? .orange : .secondary }

    private var headline: String {
        switch model.phase {
        case .connecting: return "Connecting…"
        case .stopped: return "Stopped"
        case .starting: return "Starting…"
        case .restarting: return "Applying your changes…"
        case .calibrating: return "Calibrating"
        case .running:
            if noPicture { return "No picture from the gun yet" }
            return model.gun == nil ? "Waiting for the gun" : "Ready to play"
        }
    }

    private var detail: String {
        switch model.phase {
        case .stopped: return "Start the driver to use the gun."
        case .calibrating: return "Shoot the targets on the screen. Escape stops."
        case .running where noPicture:
            return (model.problem.map { "\($0). " } ?? "")
                + "If this stays, check that CoreTrigger may use the camera."
        case .running where model.gun == nil: return "Plug it in and it is picked up by itself."
        case .running: return "The gun is connected and moves the pointer."
        default: return "This takes a few seconds."
        }
    }
}

// MARK: Display

struct Screen: Identifiable {
    /// What the config calls it (src/screens.rs).
    let id: String
    let label: String
    let frame: CGRect
}

enum Displays {
    static func all() -> [Screen] {
        var seen: [String: Int] = [:]
        return NSScreen.screens.map { s in
            let n = seen[s.localizedName, default: 0] + 1
            seen[s.localizedName] = n
            let name = n == 1 ? s.localizedName : "\(s.localizedName) (\(n))"
            let number = s.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? CGDirectDisplayID
            let mine = number.map { CGDisplayIsBuiltin($0) != 0 } ?? false
            return Screen(id: mine ? "built-in" : name, label: mine ? "Mac’s built-in display" : name, frame: s.frame)
        }
    }

    static func current(_ wanted: String?) -> Screen? {
        let all = all()
        let w = wanted?.trimmingCharacters(in: .whitespaces).lowercased()
        return all.first { $0.id.lowercased() == w }
            ?? (w == "external" ? all.first { $0.id != "built-in" } : nil) ?? all.first
    }
}

struct DisplayPage: View {
    @EnvironmentObject var model: Model
    @State private var screens = Displays.all()

    var body: some View {
        Form {
            Section {
                arrangement.frame(height: 210).padding(.vertical, 6)
            } header: {
                Text("Play on")
            } footer: {
                Text("Click a display. The border, the calibration targets and the pointer all move there.")
            }
            Section {
                Picker("Border", selection: Binding(
                    get: { model.display["border_style"] as? String ?? "coded" },
                    set: { model.saveDisplay("border_style", $0) })) {
                        Text("Thin line").tag("plain")
                        Text("Patterned").tag("coded")
                }
                .pickerStyle(.segmented)
                SavedSlider(title: "Thickness", value: model.display["border_thickness"] as? Double ?? 3,
                            range: 0.5...5, step: 0.25, text: { String(format: "%.2g%% of the screen", $0) },
                            save: { model.saveDisplay("border_thickness", $0) })
            } header: {
                Text("Border")
            } footer: {
                Text("The gun finds the screen by its border. A thin line covers the least of the game, but all four "
                    + "sides have to be in the camera’s view. The patterned one also works when only part of it is, "
                    + "such as up close to a big screen.")
            }
        }
        .formStyle(.grouped)
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification)) { _ in
            screens = Displays.all()
        }
    }

    private var arrangement: some View {
        GeometryReader { geo in
            let all = screens.map(\.frame).reduce(CGRect.null) { $0.union($1) }
            let k = min((geo.size.width - 20) / max(all.width, 1), (geo.size.height - 10) / max(all.height, 1))
            let chosen = Displays.current(model.global["screen"] as? String)?.id
            ForEach(screens) { s in
                let on = s.id == chosen
                Button { if !on { model.saveScreen(s.id) } } label: {
                    RoundedRectangle(cornerRadius: 8)
                        .fill(on ? Color.accentColor.opacity(0.25) : Color.secondary.opacity(0.12))
                        .overlay(RoundedRectangle(cornerRadius: 8)
                            .strokeBorder(on ? Color.accentColor : .secondary.opacity(0.5), lineWidth: on ? 3 : 1))
                        .overlay {
                            VStack(spacing: 4) {
                                if on { Image(systemName: "scope").font(.title2) }
                                Text(s.label).font(.callout.weight(on ? .semibold : .regular))
                                Text("\(Int(s.frame.width)) × \(Int(s.frame.height))")
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                            .multilineTextAlignment(.center).minimumScaleFactor(0.6).padding(6)
                        }
                }
                .buttonStyle(.plain)
                .accessibilityLabel(s.label)
                .accessibilityAddTraits(on ? .isSelected : [])
                .frame(width: max(s.frame.width * k - 6, 10), height: max(s.frame.height * k - 6, 10))
                // AppKit measures from the bottom.
                .position(x: geo.size.width / 2 + (s.frame.midX - all.midX) * k,
                          y: geo.size.height / 2 - (s.frame.midY - all.midY) * k)
            }
        }
    }
}

/// A slider that saves when it is let go, not all the way along.
struct SavedSlider: View {
    let title: String
    let value: Double
    let range: ClosedRange<Double>
    let step: Double
    let text: (Double) -> String
    let save: (Double) -> Void
    @State private var dragged: Double?

    var body: some View {
        LabeledContent(title) {
            HStack {
                Slider(value: Binding(get: { dragged ?? min(max(value, range.lowerBound), range.upperBound) },
                                      set: { dragged = (($0 / step).rounded() * step * 1000).rounded() / 1000 }),
                       in: range) { editing in
                    if !editing, let d = dragged {
                        if d != value { save(d) }
                        dragged = nil
                    }
                }
                .frame(minWidth: 180)
                .accessibilityLabel(title)
                Text(text(dragged ?? value)).foregroundStyle(.secondary).monospacedDigit()
                    .frame(width: 130, alignment: .trailing)
            }
        }
    }
}

// MARK: Aim

struct AimPage: View {
    @EnvironmentObject var model: Model

    var body: some View {
        if model.phase == .calibrating {
            VStack(spacing: 12) {
                Image(systemName: "scope").font(.largeTitle)
                Text("Shoot the targets").font(.title3)
                Text("Three shots at each of the nine targets on \(place). Escape stops without saving.")
                    .foregroundStyle(.secondary).multilineTextAlignment(.center)
            }
            .padding(40).frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if model.gun == nil {
            NoGun()
        } else {
            page
        }
    }

    private var place: String {
        guard let d = Displays.current(model.global["screen"] as? String) else { return "the screen" }
        return d.id == "built-in" ? "the \(d.label)" : d.label
    }

    private var page: some View {
        Form {
            Section {
                HStack(alignment: .top, spacing: 16) {
                    camera
                    VStack(alignment: .leading, spacing: 8) {
                        Label(advice.title, systemImage: advice.good ? "checkmark.circle.fill" : "arrow.up.and.down.and.arrow.left.and.right")
                            .font(.headline).foregroundStyle(advice.good ? .green : .primary)
                        Text(advice.text).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                        if let a = model.gun?.aim, advice.good {
                            Text("Aiming \(Int(a.x.rounded()))% across, \(Int(a.y.rounded()))% down")
                                .font(.callout).monospacedDigit().foregroundStyle(.secondary)
                        }
                    }
                }
                .padding(.vertical, 4)
                Picker("Camera is fitted", selection: Binding(
                    get: { model.display["flip"] as? String ?? "auto" }, set: { model.saveCameraFlip($0) })) {
                        Text("Automatic").tag("auto")
                        Text("The right way up").tag("none")
                        Text("Upside down").tag("both")
                }
            } header: { Text("What the gun sees") } footer: {
                Text("If the picture is upside down, choose the other way here, then calibrate.")
            }

            Section {
                HStack {
                    VStack(alignment: .leading, spacing: 3) {
                        Text("Calibrate").font(.headline)
                        Text("Shoot nine targets, three times each, from where you play.").foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button("Start Calibration") { model.calibrate() }
                        .buttonStyle(.borderedProminent)
                        .disabled(model.phase != .running)
                }
                if let c = model.calibration { result(c) }
                if let e = model.calibrationError {
                    Label("Calibration stopped: \(e)", systemImage: "exclamationmark.triangle").foregroundStyle(.orange)
                }
            } footer: { Text("The targets cover \(place) until you finish or press Escape.") }

            Section {
                // The driver's number is how much of each new reading it believes: 1 is no smoothing.
                SavedSlider(title: "Steadiness", value: 1 - (model.display["hover_smoothing"] as? Double ?? 0.5),
                            range: 0...0.8, step: 0.05,
                            text: { $0 == 0 ? "Off" : $0 < 0.3 ? "Quick" : $0 < 0.6 ? "Balanced" : "Very steady" },
                            save: { model.saveDisplay("hover_smoothing", ((1 - $0) * 100).rounded() / 100) })
                Toggle("Predict fast moves", isOn: Binding(
                    get: { model.display["aim_lead"] as? Double ?? 1 > 0 },
                    set: { model.saveDisplay("aim_lead", $0 ? 1.0 : 0.0) }))
            } footer: {
                Text("Steadier hides hand shake but follows fast moves a little later. Predicting sends the aim "
                    + "slightly ahead while the gun is moving, to make up for the camera’s delay.")
            }
        }
        .formStyle(.grouped)
        .onAppear { model.wantsPicture = true }
        .onDisappear { model.wantsPicture = false }
    }

    @ViewBuilder private func result(_ c: CalibrationResult) -> some View {
        if c.shots == 0 {
            Text("Stopped before any target was shot. Nothing was changed.").foregroundStyle(.secondary)
        } else {
            LabeledContent("Last calibration", value: "\(c.reached) of \(c.targets) targets, \(c.shots) shots")
            LabeledContent("Average miss, before", value: String(format: "%.1f%% of the screen", c.mean))
            if c.reached < c.targets {
                Text("Stopped before the last target, so nothing was changed.").foregroundStyle(.secondary)
            } else if c.saved {
                LabeledContent("Average miss, now (estimate)", value: String(format: "%.1f%% of the screen", c.expected))
            } else {
                Label("The shots did not agree well enough, so nothing was changed. Try again, steady on each target.",
                      systemImage: "exclamationmark.triangle").foregroundStyle(.orange)
            }
        }
    }

    private var camera: some View {
        ZStack {
            Color.black
            if let p = model.picture {
                Image(decorative: p.image, scale: 1).resizable()
                Canvas { g, size in
                    let at = { (p: CGPoint) in CGPoint(x: p.x * size.width, y: p.y * size.height) }
                    if !p.outline.isEmpty {
                        var line = Path()
                        line.addLines(p.outline.map(at))
                        line.closeSubpath()
                        g.stroke(line, with: .color(.green), lineWidth: 2)
                    }
                    let c = at(p.aim)
                    var cross = Path()
                    cross.move(to: CGPoint(x: c.x - 9, y: c.y)); cross.addLine(to: CGPoint(x: c.x + 9, y: c.y))
                    cross.move(to: CGPoint(x: c.x, y: c.y - 9)); cross.addLine(to: CGPoint(x: c.x, y: c.y + 9))
                    g.stroke(cross, with: .color(.red), lineWidth: 2)
                }
            } else {
                ProgressView().controlSize(.small)
            }
        }
        .frame(width: 320, height: 240)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .accessibilityLabel("The gun’s camera picture")
    }

    private var advice: (title: String, text: String, good: Bool) {
        guard let p = model.picture else { return ("Waiting for the camera", "The picture appears in a moment.", false) }
        let xs = p.outline.map(\.x), ys = p.outline.map(\.y)
        guard let l = xs.min(), let r = xs.max(), let t = ys.min(), let b = ys.max() else {
            return ("No border in view", "Point the gun at \(place). If you already are, step back until all of the "
                + "screen fits in the picture.", false)
        }
        let whole = model.display["border_style"] as? String == "plain"
        let gap = min(l, t, 1 - r, 1 - b)
        if whole && gap < 0.03 {
            return ("A little too close", "The border reaches the edge of the picture, so it is lost when you aim at a "
                + "corner. Step back a little.", false)
        }
        if max(r - l, b - t) < 0.35 {
            return ("A little far away", "The screen is small in the picture. Closer in, the aim is finer.", false)
        }
        return ("Good distance", "The green line is the border as the gun sees it; the red cross is where the gun points.", true)
    }
}

// MARK: Buttons

struct ButtonsPage: View {
    @EnvironmentObject var model: Model
    @State private var split = false
    @State private var confirming = false

    var body: some View {
        Group { if model.gun == nil { NoGun() } else { page } }
            .onAppear { model.wantsButtons = true }
            .onDisappear { model.wantsButtons = false }
    }

    private func action(_ b: GunButton, _ slot: String) -> String {
        model.gun.flatMap { at($0.settings, ["buttons", b.id, slot]) as? String } ?? "none"
    }

    private var differs: Bool { gunButtons.contains { action($0, "onscreen") != action($0, "offscreen") } }

    private var page: some View {
        Form {
            if model.global["cursor"] as? String == "driver" {
                Section {
                    Label("The driver moves the pointer in this setup, so the trigger, pump and front buttons are "
                        + "always mouse clicks.", systemImage: "info.circle").foregroundStyle(.secondary)
                }
            }
            Section {
                ForEach(gunButtons) { b in row(b) }
            } header: {
                HStack {
                    Text("Press a button on the gun to find it here")
                    Spacer()
                    if split || differs {
                        Text("On the screen").frame(width: 170, alignment: .trailing)
                        Text("Off the screen").frame(width: 170, alignment: .trailing)
                    }
                }
            }
            Section {
                Toggle("Separate actions when the gun points off the screen", isOn: Binding(
                    get: { split || differs },
                    set: { on in
                        split = on
                        // One action again: the on-screen one.
                        if !on {
                            let odd = gunButtons.filter { action($0, "onscreen") != action($0, "offscreen") }
                            model.saveGun(odd.map { (["buttons", $0.id, "offscreen"], action($0, "onscreen")) })
                        }
                    }))
                Toggle("Shooting off the screen reloads", isOn: Binding(
                    get: { model.gun?.settings["offscreen_reload"] as? Bool ?? false },
                    set: { model.saveGun([(["offscreen_reload"], $0)]) }))
                Button("Restore Default Buttons…") { confirming = true }
                    .confirmationDialog("Put every button back to its default action?", isPresented: $confirming) {
                        Button("Restore Defaults") {
                            split = false
                            model.saveGun(gunButtons.flatMap { b in
                                ["onscreen", "offscreen"].map { (["buttons", b.id, $0], defaultActions[b.id] ?? "none") }
                            })
                        }
                    }
            } footer: {
                Text("Emulators usually want 1 for Start and 5 for Coin. The gun stays live while this window is "
                    + "open, so its buttons also do what they are set to.")
            }
        }
        .formStyle(.grouped)
        .disabled(model.gun?.known == false)
    }

    private func row(_ b: GunButton) -> some View {
        let lit = model.gun?.pressed.contains(b.bit) ?? false
        return HStack {
            Circle().fill(lit ? Color.green : .secondary.opacity(0.25)).frame(width: 10, height: 10)
                .accessibilityLabel(lit ? "Pressed" : "Not pressed")
            Text(b.label).fontWeight(lit ? .semibold : .regular)
            Spacer()
            ActionMenu(label: b.label, action: action(b, "onscreen")) { a in
                let slots = split || differs ? ["onscreen"] : ["onscreen", "offscreen"]
                model.saveGun(slots.map { (["buttons", b.id, $0], a) })
            }
            if split || differs {
                ActionMenu(label: "\(b.label), off the screen", action: action(b, "offscreen")) {
                    model.saveGun([(["buttons", b.id, "offscreen"], $0)])
                }
            }
        }
        .listRowBackground(lit ? Color.green.opacity(0.15) : nil)
    }
}

struct ActionMenu: View {
    let label: String
    let action: String
    let choose: (String) -> Void
    @State private var listening = false

    var body: some View {
        Menu(actionLabel(action)) {
            Button("Press a Key…") { listening = true }
            Divider()
            items(mouseActions)
            Divider()
            items(keyActions)
            Menu("Numbers") { items(numberActions) }
            Menu("Letters") { items(letterActions) }
            Menu("F keys") { items(functionActions) }
            Divider()
            items(gunActions)
            Divider()
            items(["none"])
        }
        .fixedSize()
        .frame(width: 170, alignment: .trailing)
        .accessibilityLabel(label)
        .accessibilityValue(actionLabel(action))
        .popover(isPresented: $listening) {
            KeyCatcher { listening = false; choose($0) }
        }
    }

    private func items(_ list: [String]) -> some View {
        ForEach(list, id: \.self) { a in
            Button { choose(a) } label: {
                if a == action { Label(actionLabel(a), systemImage: "checkmark") } else { Text(actionLabel(a)) }
            }
        }
    }
}

/// Takes the next key pressed.
struct KeyCatcher: View {
    let got: (String) -> Void
    @State private var monitor: Any?
    @State private var refused = false

    var body: some View {
        VStack(spacing: 6) {
            Image(systemName: "keyboard").font(.title)
            Text("Press the key you want").font(.headline)
            Text(refused ? "The gun cannot send that one. Try another." : "On your keyboard. Click elsewhere to cancel.")
                .font(.callout).foregroundStyle(.secondary)
        }
        .padding(18)
        .onAppear {
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in
                // Leave shortcuts such as Command-Q alone.
                if e.modifierFlags.contains(.command) { return e }
                if let a = actionFor(e) { got(a) } else { refused = true }
                return nil
            }
        }
        .onDisappear {
            if let monitor { NSEvent.removeMonitor(monitor) }
        }
    }
}

// MARK: Recoil

struct RecoilPage: View {
    @EnvironmentObject var model: Model

    var body: some View {
        if model.gun == nil { NoGun() } else { page }
    }

    private func value<T>(_ key: String, _ fallback: T) -> T {
        model.gun.flatMap { at($0.settings, ["recoil", key]) as? T } ?? fallback
    }

    private func save(_ key: String, _ v: Any) { model.saveGun([(["recoil", key], v)]) }

    private var page: some View {
        let on = value("enabled", false)
        return Form {
            Section {
                Toggle("Recoil", isOn: Binding(get: { on }, set: { save("enabled", $0) }))
                Group {
                    SavedSlider(title: "Strength", value: Double(value("strength", 100)), range: 0...100, step: 5,
                                text: { "\(Int($0))%" }, save: { save("strength", Int($0)) })
                    Picker("While the trigger is held", selection: Binding(
                        get: { value("mode", "single") }, set: { save("mode", $0) })) {
                            Text("Kick once").tag("single")
                            Text("Keep kicking").tag("repeat")
                    }
                    Toggle("Kick when shooting off the screen", isOn: Binding(
                        get: { value("on_trigger_offscreen", false) }, set: { save("on_trigger_offscreen", $0) }))
                }
                .disabled(!on)
            } footer: {
                Text("Pull the trigger to feel it. Recoil needs a gun that has it built in and its own power supply "
                    + "plugged in.")
            }
        }
        .formStyle(.grouped)
        .disabled(model.gun?.known == false)
    }
}
