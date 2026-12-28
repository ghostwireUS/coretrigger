// The Games page: a setup per game, laid over the usual one, and opening the game with it.

import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct Game: Identifiable {
    let id: String
    var name: String
    /// A bundle identifier, or an app's path.
    var app: String
    var file: String?
    /// Chosen by hand, if it was.
    var chosenGun: PSGun?

    /// The gun a PlayStation game takes; nil for other consoles.
    var psGun: PSGun? {
        app == DuckStation.id ? chosenGun ?? .guess(name, URL(fileURLWithPath: file ?? "/").lastPathComponent) : nil
    }

    var appURL: URL? { Emulator.url(app) }
    var system: String { Emulator.known.first { $0.id == app }?.system ?? "Mac" }
}

struct Emulator: Identifiable {
    /// Bundle identifier.
    let id: String
    let name: String
    let system: String
    /// How its command line takes a game.
    let arguments: (String) -> [String]

    static let known = [
        Emulator(id: Flycast.id, name: "Flycast", system: "Dreamcast") { [$0] },
        Emulator(id: DuckStation.id, name: "DuckStation", system: "PlayStation") {
            ["-fullscreen", "--", $0]
        },
    ]

    static func url(_ app: String) -> URL? {
        if app.hasPrefix("/") {
            return FileManager.default.fileExists(atPath: app) ? URL(fileURLWithPath: app) : nil
        }
        return NSWorkspace.shared.urlForApplication(withBundleIdentifier: app)
    }

    /// The likely one for a game's file. Both consoles' games come as .cue and .chd, so look at
    /// the folder and the game's name too.
    static func guess(_ file: URL) -> String {
        let path = file.path.lowercased()
        let dreamcast = ["gdi", "cdi"].contains(file.pathExtension.lowercased())
            || path.contains("dreamcast") || Flycast.games.contains(where: path.contains)
        return known[dreamcast ? 0 : 1].id
    }
}

extension Model {
    var games: [Game] {
        gameTables.compactMap { id, v in
            guard let t = v as? Dict else { return nil }
            let name = t["name"] as? String ?? ""
            return Game(id: id, name: name.isEmpty ? id : name, app: t["app"] as? String ?? "",
                        file: t["file"] as? String,
                        chosenGun: (t["console_gun"] as? String).flatMap(PSGun.init))
        }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    /// The game whose setup is in use; nil is the usual setup.
    var game: Game? { (global["game"] as? String).flatMap { id in games.first { $0.id == id } } }

    func use(_ id: String?) {
        guard id != game?.id else { return }
        save([Change(path: ["global", "game"], value: id)])
    }

    func add(name: String, app: String, file: String?) {
        let plain = name.lowercased().map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" }
        let base = String(plain).split(separator: "-").joined(separator: "-")
        var id = base.isEmpty ? "game" : base
        var n = 2
        while gameTables[id] != nil { id = "\(base.isEmpty ? "game" : base)-\(n)"; n += 1 }
        var changes = [Change(path: ["games", id, "name"], value: name), Change(path: ["games", id, "app"], value: app)]
        if let file { changes.append(Change(path: ["games", id, "file"], value: file)) }
        save(changes)
    }

    func remove(_ g: Game) {
        save((game?.id == g.id ? [Change(path: ["global", "game"], value: nil)] : [])
            + [Change(path: ["games", g.id], value: nil)])
    }

    /// Whether the game has settings of its own.
    func customised(_ g: Game) -> Bool {
        guard let t = gameTables[g.id] as? Dict else { return false }
        return t["screen"] != nil || !(t["display"] as? Dict ?? [:]).isEmpty || !(t["gun"] as? Dict ?? [:]).isEmpty
    }

    func setGun(_ gun: PSGun, for g: Game) {
        save([Change(path: ["games", g.id, "console_gun"], value: gun.rawValue)])
    }

    func useUsualSettings(for g: Game) {
        save(["screen", "display", "gun"].map { Change(path: ["games", g.id, $0], value: nil) })
    }

    /// Switch to the game's setup, start the driver if need be, and open the game.
    func play(_ g: Game) {
        playNote = nil
        guard let app = g.appURL else {
            playNote = "The app that plays \(g.name) is not on this Mac any more."
            return
        }
        if let f = g.file, !FileManager.default.fileExists(atPath: f) {
            playNote = "\(g.name) is not where it was: \(f)"
            return
        }
        use(g.id)
        if phase == .stopped { start() }
        let running = Bundle(url: app)?.bundleIdentifier.flatMap {
            NSRunningApplication.runningApplications(withBundleIdentifier: $0).first
        }
        let appName = app.deletingPathExtension().lastPathComponent
        if let running, g.file != nil {
            // It only takes a game when it starts; another start would be a second copy.
            running.activate(options: [.activateAllWindows])
            playNote = "\(appName) was already open. If it is not showing \(g.name), open the game there, "
                + "or quit \(appName) and press Play again."
                + (g.psGun.map { " Quitting also lets Play plug in the \($0.name), which this game takes." } ?? "")
            return
        }
        if running == nil {
            do {
                if let gun = g.psGun { try DuckStation.plugIn(gun) }
                if g.app == Flycast.id { try Flycast.plugIn() }
            } catch {
                playNote = "The light gun could not be plugged into \(appName): \(error.localizedDescription)"
            }
        }
        let how = NSWorkspace.OpenConfiguration()
        let failed: (Error?) -> Void = { error in
            guard let error else { return }
            DispatchQueue.main.async { self.playNote = "\(appName) did not open: \(error.localizedDescription)" }
        }
        if let file = g.file, let e = Emulator.known.first(where: { $0.id == g.app }) {
            how.arguments = e.arguments(file)
            NSWorkspace.shared.openApplication(at: app, configuration: how) { failed($1) }
        } else if let file = g.file {
            NSWorkspace.shared.open([URL(fileURLWithPath: file)], withApplicationAt: app, configuration: how) { failed($1) }
        } else {
            NSWorkspace.shared.openApplication(at: app, configuration: how) { failed($1) }
        }
    }
}

struct GamesPage: View {
    @EnvironmentObject var model: Model
    @State private var adding: NewGame?
    @State private var removing: Game?

    var body: some View {
        Form {
            if let n = model.playNote {
                Section { Label(n, systemImage: "info.circle").fixedSize(horizontal: false, vertical: true) }
            }
            Section {
                row(nil)
                ForEach(model.games) { row($0) }
            } header: {
                HStack {
                    Text("Setup in use")
                    Spacer()
                    Button("Add Game…") { choose() }
                }
            } footer: {
                Text("Choose a game here, and what you change on the Display, Aim and Buttons pages is kept for that "
                    + "game alone. Anything you leave alone follows your usual setup. Calibration is shared by all.")
            }
        }
        .formStyle(.grouped)
        .sheet(item: $adding) { AddGame(new: $0) }
        .confirmationDialog("Remove \(removing?.name ?? "")?", isPresented: Binding(
            get: { removing != nil }, set: { if !$0 { removing = nil } }), presenting: removing) { g in
                Button("Remove") { model.remove(g) }
        } message: { _ in
            Text("Its setup is forgotten. The game itself stays on your Mac.")
        }
    }

    private func row(_ g: Game?) -> some View {
        let on = model.game?.id == g?.id
        return HStack(spacing: 10) {
            Button { model.use(g?.id) } label: {
                HStack(spacing: 10) {
                    Image(systemName: on ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(on ? Color.accentColor : .secondary)
                    icon(g).resizable().frame(width: 32, height: 32)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(g?.name ?? "Usual setup").fontWeight(on ? .semibold : .regular)
                        Text(detail(g)).font(.callout).foregroundStyle(.secondary)
                    }
                    Spacer()
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(g?.name ?? "Usual setup")
            .accessibilityAddTraits(on ? .isSelected : [])
            if let g {
                Button("Play") { model.play(g) }.accessibilityLabel("Play \(g.name)")
                Menu {
                    if let gun = g.psGun {
                        Picker("PlayStation gun", selection: Binding(get: { gun }, set: { model.setGun($0, for: g) })) {
                            ForEach(PSGun.allCases) { Text($0.name).tag($0) }
                        }
                        .pickerStyle(.menu)
                        Divider()
                    }
                    Button("Use My Usual Settings") { model.useUsualSettings(for: g) }
                        .disabled(!model.customised(g))
                    Button("Remove…") { removing = g }
                } label: { Image(systemName: "ellipsis.circle") }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                    .accessibilityLabel("More for \(g.name)")
            }
        }
        .padding(.vertical, 3)
    }

    private func icon(_ g: Game?) -> Image {
        if let url = g?.appURL { return Image(nsImage: NSWorkspace.shared.icon(forFile: url.path)) }
        return Image(systemName: g == nil ? "scope" : "questionmark.app")
    }

    private func detail(_ g: Game?) -> String {
        guard let g else { return "For everything without a setup of its own" }
        return g.system + (g.psGun.map { " · \($0.name)" } ?? "") + (model.customised(g) ? " · has its own settings" : " · same as usual")
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.message = "Choose a game: a disc file (.gdi, .cue, .chd…) or a Mac app"
        panel.prompt = "Choose"
        panel.treatsFilePackagesAsDirectories = false
        let types = ["gdi", "cdi", "cue", "chd", "iso", "pbp", "m3u"].compactMap { UTType(filenameExtension: $0) }
        panel.allowedContentTypes = types + [.application]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        adding = NewGame(url)
    }
}

struct NewGame: Identifiable {
    let id = UUID()
    let url: URL
    var name: String
    var isApp: Bool

    init(_ url: URL) {
        self.url = url
        isApp = url.pathExtension == "app"
        // Without what dump names carry: "(USA) (Rev 1)".
        let bare = url.deletingPathExtension().lastPathComponent
            .replacingOccurrences(of: "\\s*[(\\[][^)\\]]*[)\\]]", with: "", options: .regularExpression)
            .trimmingCharacters(in: .whitespaces)
        // "House of the Dead 2, The" reads better the other way round.
        name = bare.hasSuffix(", The") ? "The " + bare.dropLast(5) : bare
    }
}

struct AddGame: View {
    @EnvironmentObject var model: Model
    @Environment(\.dismiss) private var dismiss
    @State var new: NewGame
    @State private var app: String

    init(new: NewGame) {
        _new = State(initialValue: new)
        _app = State(initialValue: new.isApp ? new.url.path : Emulator.guess(new.url))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Add a game").font(.headline)
            Form {
                TextField("Name", text: $new.name)
                if !new.isApp {
                    Picker("Console", selection: $app) {
                        ForEach(Emulator.known) { Text("\($0.system) (\($0.name))").tag($0.id) }
                    }
                    if Emulator.url(app) == nil {
                        Label("Its emulator is not on this Mac.", systemImage: "exclamationmark.triangle")
                            .foregroundStyle(.orange)
                    }
                }
            }
            HStack {
                Spacer()
                Button("Cancel", role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Add") {
                    model.add(name: new.name.trimmingCharacters(in: .whitespaces), app: app,
                              file: new.isApp ? nil : new.url.path)
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
                .disabled(new.name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(20).frame(width: 420)
    }
}

/// On the pages whose settings can be a game's own: whose they are.
struct WhoseSettings: View {
    @EnvironmentObject var model: Model

    var body: some View {
        if let g = model.game {
            HStack {
                Image(systemName: "gamecontroller.fill").foregroundStyle(Color.accentColor)
                Text("Changes here are for **\(g.name)** only.")
                Spacer()
                Button("Change Usual Setup Instead") { model.use(nil) }
            }
            .padding(10)
            .background(Color.accentColor.opacity(0.12))
        }
    }
}
