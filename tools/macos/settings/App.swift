// CoreTrigger Settings: the window for setting up the gun. Built by tools/macos/bundle.sh.

import AppKit
import SwiftUI

@main
struct SettingsApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) var delegate
    @StateObject private var model = Model()

    var body: some Scene {
        Window("CoreTrigger", id: "main") {
            Root().environmentObject(model)
                .frame(minWidth: 760, idealWidth: 860, minHeight: 540, idealHeight: 620)
        }
        .windowResizability(.contentMinSize)
        .commands { CommandGroup(replacing: .newItem) {} }
    }
}

final class Delegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_: Notification) { NSApp.activate(ignoringOtherApps: true) }
    func applicationShouldTerminateAfterLastWindowClosed(_: NSApplication) -> Bool { true }
}

enum Page: String, CaseIterable, Identifiable {
    case home = "Home", games = "Games", display = "Display", aim = "Aim", buttons = "Buttons", recoil = "Recoil"
    var id: Self { self }
    var icon: String {
        switch self {
        case .home: return "house"
        case .games: return "gamecontroller"
        case .display: return "display"
        case .aim: return "scope"
        case .buttons: return "button.programmable"
        case .recoil: return "waveform.path"
        }
    }
}

struct Root: View {
    @EnvironmentObject var model: Model
    @State private var page: Page = {
        // `open --args aim` goes straight to a page.
        let asked = CommandLine.arguments.dropFirst().first?.lowercased()
        return Page.allCases.first { $0.rawValue.lowercased() == asked } ?? .home
    }()

    var body: some View {
        NavigationSplitView {
            List(Page.allCases.filter { $0 != .recoil || model.hasRecoil }, selection: Binding(get: { page }, set: { page = $0 ?? page })) { p in
                Label(p.rawValue, systemImage: p.icon).tag(p)
            }
            .navigationSplitViewColumnWidth(min: 150, ideal: 170, max: 220)
        } detail: {
            VStack(spacing: 0) {
                banners
                if [.display, .aim, .buttons, .recoil].contains(page), model.ready { WhoseSettings() }
                content
            }
            .navigationTitle(page.rawValue)
            .onChange(of: model.hasRecoil) { has in
                if !has, page == .recoil, model.gun != nil { page = .home }
            }
            .toolbar {
                ToolbarItem(placement: .status) {
                    if (model.saving && model.phase != .stopped) || model.phase == .restarting {
                        HStack(spacing: 6) {
                            ProgressView().controlSize(.small)
                            Text("Applying…").foregroundStyle(.secondary)
                        }
                    }
                }
                ToolbarItem {
                    if model.guns.count > 1 {
                        Picker("Gun", selection: Binding(get: { model.gun?.id }, set: { model.gunID = $0 })) {
                            ForEach(model.guns) { Text($0.name).tag(Optional($0.id)) }
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder private var banners: some View {
        if let e = model.saveError {
            Banner(text: "That could not be saved: \(e)") { model.saveError = nil }
        }
        if let e = model.configError {
            Banner(text: "The settings file has a mistake in it, so the last good settings are in use. \(e)")
        }
    }

    @ViewBuilder private var content: some View {
        switch page {
        case .home: HomePage(page: $page)
        // Play starts the driver itself, but the list of games comes from it.
        case .games where model.ready || !model.games.isEmpty: GamesPage()
        case _ where !model.ready: NotRunning()
        case .games: GamesPage()
        case .display: DisplayPage()
        case .aim: AimPage()
        case .buttons: ButtonsPage()
        case .recoil: RecoilPage()
        }
    }
}

struct Banner: View {
    let text: String
    var dismiss: (() -> Void)?

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
            Text(text).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            Spacer()
            if let dismiss { Button("Dismiss", action: dismiss) }
        }
        .padding(10)
        .background(.orange.opacity(0.12))
    }
}

struct NotRunning: View {
    @EnvironmentObject var model: Model

    var body: some View {
        VStack(spacing: 12) {
            if model.phase == .stopped {
                Image(systemName: "power").font(.largeTitle).foregroundStyle(.secondary)
                Text("The gun driver is not running").font(.title3)
                Button("Start") { model.start() }.controlSize(.large).keyboardShortcut(.defaultAction)
            } else {
                ProgressView()
                Text("Connecting to the gun driver…").foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

struct NoGun: View {
    @EnvironmentObject var model: Model

    var body: some View {
        VStack(spacing: 10) {
            Image(systemName: "cable.connector").font(.largeTitle).foregroundStyle(.secondary)
            Text(model.problem == nil ? "Plug in the gun" : "The gun is not working").font(.title3)
            Text(model.problem ?? "Its settings appear here once it is connected.")
                .foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(40).frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
