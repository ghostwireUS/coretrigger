# Building CoreTrigger

You need an Apple silicon Mac, Python 3, Xcode's command line tools and [Rust](https://rustup.rs). Rust picks
up the right version by itself from `rust-toolchain.toml`.

```bash
xcode-select --install
```

```bash
git clone https://github.com/ghostwireUS/coretrigger.git && cd coretrigger
```

**Build it and put it in Applications** (quit it first if it is running):

```bash
tools/macos/install.sh
```

**Make the DMG**, in `target/macos`:

```bash
tools/macos/package.sh
```

**Check your changes:**

```bash
cargo clippy --locked --all-targets -- -D warnings && cargo test --locked
```

## Signing

Without a certificate the app is signed "ad hoc": it runs, but macOS asks for the camera again after every
build. `tools/macos/make-cert.sh` makes a certificate for your own Mac that stops that. It does not help
other people; that needs a paid Apple Developer account and notarisation.

## How it fits together

- **`src/`**, in Rust: finds the gun, reads its camera, tracks the border, tells the gun where it aims
- **`tools/macos/settings/`**, in SwiftUI: the settings window, a small app inside the main one. It asks the
  driver for everything over a private socket (`src/ui.rs`); only the driver writes the settings file
- **`src/vision/`**: the tracking. `ridge.rs` and `plain.rs` for the thin border, `acquire.rs` for the
  patterned one. See [macbook-tracking.md](macbook-tracking.md)

[CLAUDE.md](../CLAUDE.md) has a longer map of the source, [macos-notes.md](macos-notes.md) the measurements from
the Mac port, and [STATUS.md](STATUS.md) what has and has not been checked.

## Helping

The most useful thing is trying it on a gun or Mac we do not have and
[saying how it went](https://github.com/ghostwireUS/coretrigger/issues). For code, open a pull request; say what
you tested on a real gun and what you did not. Do not add games, BIOS files or Sinden's firmware.
