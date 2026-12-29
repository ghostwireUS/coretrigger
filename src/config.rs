//! Driver configuration: a TOML file with global, per-display and per-gun sections.
//!
//! Display tuning (threshold, exposure, gunsight, trims) is keyed by display, not gun,
//! because that is where it varies. Per-gun settings are what the vendor driver re-sends to
//! the gun at every start: button map, recoil, modes. Everything has a default so the file is
//! optional; `coretrigger config init` writes a commented starting point.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::protocol::{button_map, cmd, Frame};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, ConfigError>;

/// Where the config lives by default.
pub fn default_path() -> PathBuf {
    if let Some(p) = std::env::var_os("CORETRIGGER_CONFIG") {
        return PathBuf::from(p);
    }
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("coretrigger")
        .join("config.toml")
}

/// Where backups and recordings go by default.
pub fn default_data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("CORETRIGGER_DATA") {
        return PathBuf::from(p);
    }
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
        });
    base.unwrap_or_else(|| PathBuf::from(".")).join("coretrigger")
}

/// Where throwaway diagnostic captures go.
pub fn default_cache_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("CORETRIGGER_CACHE") {
        return PathBuf::from(p);
    }
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
    base.unwrap_or_else(|| PathBuf::from(".")).join("coretrigger")
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub global: Global,
    pub display: Display,
    /// Named partial overrides of `display`, selected with `--profile` or `global.profile`.
    pub profiles: BTreeMap<String, DisplayOverrides>,
    /// Settings every gun starts from.
    pub gun: GunConfig,
    /// Per-gun overrides keyed by the gun's unique id (as `coretrigger list` prints it). Any
    /// subset of the `[gun]` keys; merged over `[gun]` when that gun is attached.
    pub guns: BTreeMap<String, toml::Table>,
    /// A setup per game, selected with `global.game`: what differs from the rest of the file
    /// while that game is played.
    pub games: BTreeMap<String, Game>,
}

/// The PlayStation's two light guns.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConsoleGun {
    Guncon,
    Justifier,
}

/// One game's setup, and how the settings window opens the game.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Game {
    /// What the settings window calls it.
    pub name: String,
    /// The app that plays it: a bundle identifier, or the path of an app.
    pub app: String,
    /// The game's own file, for an emulator.
    pub file: Option<String>,
    /// The light gun a PlayStation game takes, where the settings window would guess wrong.
    pub console_gun: Option<ConsoleGun>,
    /// The display to play on, in place of `global.screen`.
    pub screen: Option<String>,
    /// Laid over `[display]` and the display profile.
    pub display: DisplayOverrides,
    /// Any subset of the `[gun]` keys, laid over every gun's settings.
    pub gun: toml::Table,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Global {
    /// Log filter, e.g. "info" or "coretrigger=debug".
    pub log: String,
    /// Display profile to use unless `--profile` says otherwise.
    pub profile: Option<String>,
    /// Reset a gun that does not answer the handshake (bootloader touch, then hub power).
    pub auto_recover: bool,
    /// Pause between the frames of the recoil configuration burst, in ms. The vendor uses
    /// 100; measured: three of the frames answer within 2 ms and are drained, so 5 suffices.
    /// Raise it if a gun answers the startup query with a garbled version.
    pub recoil_gap_ms: u64,
    /// Camera lens radial distortion (division model, radius in half-frame-widths; negative
    /// is barrel). A property of the camera module, so it lives here rather than per display.
    /// The default was fitted on one gun with `coretrigger replay --fit-lens <recorded frames>`;
    /// refit if the edges still bow in `replay --per-frame` output.
    pub lens_k1: f64,
    /// What moves the system cursor on macOS (ignored elsewhere, where it is always the gun).
    pub cursor: CursorDriver,
    /// The display to play on (macOS): "built-in" for the Mac's own, "external" for the first
    /// other one, or a display's name as the menu's Play On list shows it. The primary display
    /// when unset or not attached.
    pub screen: Option<String>,
    /// The game being played: a key of `[games]`. The usual settings when unset or not there.
    pub game: Option<String>,
    /// Gunshot and shatter sounds during calibration.
    pub sounds: bool,
}

/// What moves the system cursor on macOS.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CursorDriver {
    /// The driver posts Core Graphics mouse events from the aim and synthesises the mouse
    /// buttons from the serial button stream (`src/cursor.rs`); the gun's own HID mouse buttons
    /// are masked. Needs the Accessibility / PostEvent grants.
    #[default]
    Driver,
    /// The gun's own absolute HID mouse, as on Linux and Windows: positions are streamed to the
    /// gun and its HID pointer and buttons are the cursor. No permission beyond the camera.
    Gun,
}

impl Default for Global {
    fn default() -> Self {
        Self {
            log: "info".into(),
            profile: None,
            auto_recover: true,
            recoil_gap_ms: 5,
            lens_k1: -0.178,
            cursor: CursorDriver::Driver,
            screen: None,
            game: None,
            sounds: true,
        }
    }
}

/// How the camera frame must be transformed to match screen orientation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Flip {
    /// Go by the camera board: see [`crate::ids::is_upright_camera`].
    Auto,
    None,
    Horizontal,
    Vertical,
    Both,
}

/// Exposure: manual in 100 µs units, or the camera's auto mode.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum Exposure {
    Manual(i32),
    Auto(AutoWord),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AutoWord {
    Auto,
}

/// What the border looks like.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BorderStyle {
    /// A thick frame with tabs along its inner edge, which tracks even when the camera sees only
    /// part of it (sitting close to a large screen). Drawn at `aspect`.
    #[default]
    Coded,
    /// Four straight lines around the whole display, as thin as `border_thickness`. The camera
    /// has to see all of it.
    Plain,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Display {
    /// Luma threshold (0-255) for the border.
    pub threshold: u8,
    /// Minimum border blob width/height in half-resolution pixels.
    pub min_size: u32,
    pub exposure: Exposure,
    pub brightness: Option<i32>,
    pub contrast: Option<i32>,
    pub gain: Option<i32>,
    pub gamma: Option<i32>,
    pub sharpness: Option<i32>,
    /// Frame transform; the Sinden camera board is mounted upside down.
    pub flip: Flip,
    /// Gunsight offset in screen percent, subtracted from Y (vendor default 4.9).
    pub gunsight_y: f64,
    /// Linear aim trims applied after the solve: x' = x * ratio_x + offset_x.
    pub offset_x: f64,
    pub offset_y: f64,
    pub ratio_x: f64,
    pub ratio_y: f64,
    /// Sign applied to the bore offset: -1 for a camera that is upside down, 1 for one that is
    /// not. 0 goes by `flip`.
    pub orientation: f64,
    /// Requested camera frame rate; None leaves the camera default.
    pub fps: Option<u32>,
    /// Aim jump, in percent of screen between consecutive frames, above which a frame whose
    /// solve rests on fewer edges or tabs than the previous one is held for a frame.
    pub jump_limit: f64,
    /// Aim tracker blend weight for a four-edge solve: each frame the aim is predicted
    /// from its velocity and this fraction of the residual is applied (solves from fewer
    /// edges use less), which averages down solve noise and hand tremor without lagging
    /// steady motion; 1 turns it off.
    pub hover_smoothing: f64,
    /// Send where the aim will be this many camera frames from now, going by its speed, to make up
    /// for the time a picture takes to arrive. 0 turns it off; past 1 it overshoots more than it
    /// gains.
    pub aim_lead: f64,
    /// Screen width over height, and the tracked border's thickness as a percentage of the
    /// shorter screen dimension (what the overlay draws): where the border's inner edge and
    /// tab tips lie on screen, which lets a single visible side solve near that side.
    pub aspect: f64,
    pub border_thickness: f64,
    pub border_style: BorderStyle,
    /// Draw the border on screen while `run` is tracking. Turn it off when something else
    /// draws the border (MAME artwork exported with `coretrigger border export`).
    pub overlay: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            threshold: 48,
            min_size: 60,
            exposure: Exposure::Manual(78),
            brightness: None,
            contrast: Some(50),
            gain: None,
            gamma: None,
            sharpness: None,
            flip: Flip::Auto,
            gunsight_y: 4.9,
            offset_x: 0.0,
            offset_y: 0.0,
            ratio_x: 1.0,
            ratio_y: 1.0,
            orientation: 0.0,
            fps: None,
            jump_limit: 5.0,
            hover_smoothing: 0.5,
            aim_lead: 1.0,
            aspect: 16.0 / 9.0,
            border_thickness: 3.0,
            border_style: BorderStyle::Coded,
            overlay: true,
        }
    }
}

/// Every field of [`Display`], optional, for named profiles.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayOverrides {
    pub threshold: Option<u8>,
    pub min_size: Option<u32>,
    pub exposure: Option<Exposure>,
    pub brightness: Option<i32>,
    pub contrast: Option<i32>,
    pub gain: Option<i32>,
    pub gamma: Option<i32>,
    pub sharpness: Option<i32>,
    pub flip: Option<Flip>,
    pub gunsight_y: Option<f64>,
    pub offset_x: Option<f64>,
    pub offset_y: Option<f64>,
    pub ratio_x: Option<f64>,
    pub ratio_y: Option<f64>,
    pub orientation: Option<f64>,
    pub fps: Option<u32>,
    pub jump_limit: Option<f64>,
    pub hover_smoothing: Option<f64>,
    pub aim_lead: Option<f64>,
    pub aspect: Option<f64>,
    pub border_thickness: Option<f64>,
    pub border_style: Option<BorderStyle>,
    pub overlay: Option<bool>,
}

impl Display {
    /// How to turn the picture, and the sign of the bore offset, for a camera that is known to be
    /// the right way up, or not.
    pub fn mounting(&self, upright: bool) -> (Flip, f64) {
        let flip = match self.flip {
            Flip::Auto if upright => Flip::None,
            Flip::Auto => Flip::Both,
            f => f,
        };
        let sign = match flip {
            _ if self.orientation != 0.0 => self.orientation,
            Flip::None => 1.0,
            _ => -1.0,
        };
        (flip, sign)
    }

    pub fn plain_border(&self) -> bool {
        self.border_style == BorderStyle::Plain
    }

    /// The shape to draw the border in: 0 for a plain one, which follows the display's own.
    pub fn overlay_aspect(&self) -> f64 {
        if self.plain_border() {
            0.0
        } else {
            self.aspect
        }
    }

    pub fn with_overrides(&self, o: &DisplayOverrides) -> Self {
        Self {
            threshold: o.threshold.unwrap_or(self.threshold),
            min_size: o.min_size.unwrap_or(self.min_size),
            exposure: o.exposure.unwrap_or(self.exposure),
            brightness: o.brightness.or(self.brightness),
            contrast: o.contrast.or(self.contrast),
            gain: o.gain.or(self.gain),
            gamma: o.gamma.or(self.gamma),
            sharpness: o.sharpness.or(self.sharpness),
            flip: o.flip.unwrap_or(self.flip),
            gunsight_y: o.gunsight_y.unwrap_or(self.gunsight_y),
            offset_x: o.offset_x.unwrap_or(self.offset_x),
            offset_y: o.offset_y.unwrap_or(self.offset_y),
            ratio_x: o.ratio_x.unwrap_or(self.ratio_x),
            ratio_y: o.ratio_y.unwrap_or(self.ratio_y),
            orientation: o.orientation.unwrap_or(self.orientation),
            fps: o.fps.or(self.fps),
            jump_limit: o.jump_limit.unwrap_or(self.jump_limit),
            hover_smoothing: o.hover_smoothing.unwrap_or(self.hover_smoothing),
            aim_lead: o.aim_lead.unwrap_or(self.aim_lead),
            aspect: o.aspect.unwrap_or(self.aspect),
            border_thickness: o.border_thickness.unwrap_or(self.border_thickness),
            border_style: o.border_style.unwrap_or(self.border_style),
            overlay: o.overlay.unwrap_or(self.overlay),
        }
    }

    /// Apply trims and the gunsight offset to a raw solve.
    ///
    /// Deliberately **not** clamped to the screen: a reading of 104% is information, and
    /// clamping it to 100% silently understates the error during calibration. The wire
    /// encoding clamps when the position is actually sent to the gun.
    pub fn finish_aim(&self, x: f64, y: f64) -> (f64, f64) {
        (
            x * self.ratio_x + self.offset_x,
            y * self.ratio_y + self.offset_y - self.gunsight_y,
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct GunConfig {
    /// Label used in logs and status lines. Defaults to the gun's unique id.
    pub name: String,
    /// Bore offset `[x, y]` in percent of the camera frame. Unset reads the value stored in
    /// the gun's EEPROM, which is where `coretrigger calibrate` saves it.
    pub calibration: Option<[f64; 2]>,
    /// Report positions as joystick axes (firmware 1.9+ with the joystick device enabled).
    pub joystick: bool,
    /// Pointing off-screen acts as reload.
    pub offscreen_reload: bool,
    /// Let the gun's own button combo enter the vendor's calibration mode. Off by default:
    /// it overwrites the EEPROM offsets that `coretrigger calibrate` measured.
    pub calibration_mode: bool,
    /// Whether D-pad up toggles recoil on the gun.
    pub recoil_toggle: bool,
    /// The gun has a recoil unit. Only decides whether the settings window offers the recoil
    /// settings; `recoil.enabled` is what turns it on.
    pub has_recoil: bool,
    pub buttons: Buttons,
    pub recoil: Recoil,
}

impl Default for GunConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            calibration: None,
            joystick: false,
            offscreen_reload: false,
            calibration_mode: false,
            recoil_toggle: true,
            has_recoil: false,
            buttons: Buttons::default(),
            recoil: Recoil::default(),
        }
    }
}

/// A button action, written as a string in the config:
/// `none`, `mouse_left`, `mouse_middle`, `mouse_right`, `pause`, `turbo`, `turbo_reload`,
/// `border_toggle`, `key:<char>` (letters, digits, space, `+ , - .`), `key:return|escape|tab|
/// up|down|left|right|f1..f12`, or `joy:<1-20>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action(pub String);

impl Action {
    pub fn new(s: &str) -> Self {
        Self(s.to_owned())
    }

    /// The byte the gun expects (Arduino keycodes plus the vendor's private range).
    pub fn wire_value(&self) -> Result<u8> {
        let raw = self.0.trim();
        let s = raw.to_ascii_lowercase();
        let named = |n: &str| -> Option<u8> {
            Some(match n {
                "none" => 0,
                "mouse_left" => 255,
                "mouse_middle" => 254,
                "mouse_right" => 253,
                "pause" => 252,
                "turbo" => 251,
                "turbo_reload" => 250,
                "border_toggle" => 249,
                _ => return None,
            })
        };
        if let Some(v) = named(&s) {
            return Ok(v);
        }
        if let Some(k) = s.strip_prefix("key:") {
            let v = match k {
                "return" | "enter" => 176,
                "escape" | "esc" => 177,
                "tab" => 179,
                "space" => 32,
                "right" => 215,
                "left" => 216,
                "down" => 217,
                "up" => 218,
                _ if k.len() == 1 => {
                    // Single characters keep their case: the gun has separate codes for A-Z and a-z.
                    let c = raw.as_bytes()[raw.len() - 1];
                    if c.is_ascii_alphanumeric() || b"+,-. ".contains(&c) {
                        c
                    } else {
                        return Err(ConfigError::Invalid(format!("unsupported key {k:?}")));
                    }
                }
                _ if k.starts_with('f') => {
                    let n: u8 = k[1..]
                        .parse()
                        .map_err(|_| ConfigError::Invalid(format!("bad function key {k:?}")))?;
                    if !(1..=12).contains(&n) {
                        return Err(ConfigError::Invalid(format!(
                            "function key out of range: {k}"
                        )));
                    }
                    193 + n
                }
                _ => return Err(ConfigError::Invalid(format!("unknown key {k:?}"))),
            };
            return Ok(v);
        }
        if let Some(j) = s.strip_prefix("joy:") {
            let n: u8 = j
                .parse()
                .map_err(|_| ConfigError::Invalid(format!("bad joystick button {j:?}")))?;
            if !(1..=20).contains(&n) {
                return Err(ConfigError::Invalid(format!(
                    "joystick button out of range: {n}"
                )));
            }
            return Ok(n);
        }
        Err(ConfigError::Invalid(format!("unknown action {:?}", self.0)))
    }
}

impl Serialize for Action {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Action {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let a = Action(s);
        a.wire_value().map_err(serde::de::Error::custom)?;
        Ok(a)
    }
}

/// One physical input's assignments.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Slot {
    pub onscreen: Action,
    pub offscreen: Action,
    /// Modifier index sent alongside (0 = none; the firmware's own small table).
    pub modifier: u8,
    pub offscreen_modifier: u8,
}

impl Slot {
    fn new(on: &str, off: &str) -> Self {
        Self {
            onscreen: Action::new(on),
            offscreen: Action::new(off),
            modifier: 0,
            offscreen_modifier: 0,
        }
    }
}

impl Default for Slot {
    fn default() -> Self {
        Self::new("none", "none")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Buttons {
    pub trigger: Slot,
    pub front_left: Slot,
    pub rear_left: Slot,
    pub front_right: Slot,
    pub rear_right: Slot,
    pub up: Slot,
    pub down: Slot,
    pub left: Slot,
    pub right: Slot,
    pub pump: Slot,
    /// Pedal accessory (slot 140, on-screen only).
    pub pedal: Action,
}

impl Default for Buttons {
    /// The vendor's shipped player-1 defaults (MAME: 1 = start, 5 = coin).
    fn default() -> Self {
        Self {
            trigger: Slot::new("mouse_left", "mouse_left"),
            front_left: Slot::new("mouse_right", "mouse_right"),
            rear_left: Slot::new("key:1", "key:1"),
            front_right: Slot::new("mouse_middle", "mouse_middle"),
            rear_right: Slot::new("key:5", "key:5"),
            up: Slot::new("key:up", "key:up"),
            down: Slot::new("key:down", "key:down"),
            left: Slot::new("key:left", "key:left"),
            right: Slot::new("key:right", "key:right"),
            pump: Slot::new("mouse_right", "mouse_right"),
            pedal: Action::new("none"),
        }
    }
}

impl Buttons {
    /// The 40 command-60 frames the gun expects, in slot order.
    pub fn frames(&self) -> Result<Vec<Frame>> {
        let slots = [
            &self.trigger,
            &self.front_left,
            &self.rear_left,
            &self.front_right,
            &self.rear_right,
            &self.up,
            &self.down,
            &self.left,
            &self.right,
            &self.pump,
        ];
        let mut out = Vec::with_capacity(41);
        for (i, s) in slots.iter().enumerate() {
            let i = u8::try_from(i).unwrap_or(0);
            out.push(button_map(100 + i, s.onscreen.wire_value()?));
        }
        for (i, s) in slots.iter().enumerate() {
            let i = u8::try_from(i).unwrap_or(0);
            out.push(button_map(110 + i, s.offscreen.wire_value()?));
        }
        for (i, s) in slots.iter().enumerate() {
            let i = u8::try_from(i).unwrap_or(0);
            out.push(button_map(120 + i, s.modifier));
        }
        for (i, s) in slots.iter().enumerate() {
            let i = u8::try_from(i).unwrap_or(0);
            out.push(button_map(130 + i, s.offscreen_modifier));
        }
        out.push(button_map(140, self.pedal.wire_value()?));
        Ok(out)
    }

    /// Blank the HID actions the macOS driver synthesises itself through Core Graphics, so the
    /// gun's own HID mouse does not fire them too. The gun's mouse reports carry a stale
    /// position (the driver stops streaming it one), so on macOS every HID mouse press snaps
    /// the cursor to a corner; the physical button still arrives over the serial event stream,
    /// which is what the driver synthesises from. This covers the default mouse buttons —
    /// trigger (left), pump and front-left (right) and front-right (middle); keys and the d-pad still go
    /// through the gun's HID, which macOS honours. A gun that remaps one of these four to a key
    /// would want this to follow the config rather than the default map, which it does not yet.
    #[cfg(target_os = "macos")]
    pub fn mask_synthesised(&mut self) {
        for slot in [
            &mut self.trigger,
            &mut self.pump,
            &mut self.front_left,
            &mut self.front_right,
        ] {
            slot.onscreen = Action::new("none");
            slot.offscreen = Action::new("none");
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RecoilMode {
    /// One pulse per trigger pull.
    Single,
    /// Keep pulsing while the trigger is held.
    Repeat,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Recoil {
    /// Master enable. Off means the gun never fires the solenoid on its own.
    pub enabled: bool,
    /// Solenoid strength as a percentage, 0-100, sent to the gun as 0-250 (see
    /// [`Recoil::wire_level`]). Command 172 is what actually controls the kick.
    pub strength: u8,
    pub mode: RecoilMode,
    pub on_trigger: bool,
    pub on_trigger_offscreen: bool,
    pub on_pump_on: bool,
    pub on_pump_off: bool,
    pub on_front_left: bool,
    pub on_rear_left: bool,
    pub on_front_right: bool,
    pub on_rear_right: bool,
    /// Automatic (repeat) mode parameters, 0-200 each; delays are firmware ticks.
    pub auto_strength: u8,
    pub auto_start_delay: u8,
    pub auto_pulse_delay: u8,
}

impl Default for Recoil {
    fn default() -> Self {
        Self {
            enabled: false,
            strength: 100,
            mode: RecoilMode::Single,
            on_trigger: true,
            on_trigger_offscreen: false,
            on_pump_on: false,
            on_pump_off: false,
            on_front_left: false,
            on_rear_left: false,
            on_front_right: false,
            on_rear_right: false,
            auto_strength: 40,
            auto_start_delay: 0,
            auto_pulse_delay: 13,
        }
    }
}

impl Recoil {
    /// The solenoid drive level on the wire, 0..=250.
    ///
    /// Both strength commands take this scale. The Windows app's slider is 0..=25 and it
    /// sends `value * 10` to **both** 167 and 172 (its default 10 gives 100). The Linux
    /// driver instead sends a raw 0..=100 to 167, always near the bottom of the range, and
    /// only `* 2.5` to 172 — which is why 167 appears to do nothing there. Measured on
    /// firmware 2.1 with a microphone: 0 gives no kick, 60 a weak one, 125 and 250 full ones,
    /// and 172 latches (zero it and nothing else revives recoil until it is set again).
    pub fn wire_level(&self) -> u8 {
        // `strength` is a percentage; 100% -> 250.
        u8::try_from(u16::from(self.strength.min(100)) * 5 / 2).unwrap_or(250)
    }

    /// The vendor's configuration burst, in its order. Send with a pause between frames.
    pub fn frames(&self) -> Vec<Frame> {
        let b = |v: bool| u8::from(v);
        let auto = (
            self.auto_strength.min(200),
            self.auto_start_delay.min(200),
            self.auto_pulse_delay.min(200),
        );
        let level = self.wire_level();
        let ext = level;
        vec![
            Frame::new(cmd::RECOIL_AUTO_PARAMS, [auto.0, auto.1, auto.0, auto.2]),
            Frame::flag(cmd::RECOIL_ENABLE, true),
            Frame::new(cmd::RECOIL_STRENGTH, [level, 0, 0, 0]),
            Frame::flag(
                cmd::RECOIL_TRIGGER_MODE,
                matches!(self.mode, RecoilMode::Repeat),
            ),
            Frame::new(
                cmd::RECOIL_EVENTS,
                [
                    b(self.on_trigger),
                    b(self.on_trigger_offscreen),
                    b(self.on_pump_on),
                    b(self.on_pump_off),
                ],
            ),
            Frame::new(
                cmd::RECOIL_BUTTONS,
                [
                    b(self.on_front_left),
                    b(self.on_rear_left),
                    b(self.on_front_right),
                    b(self.on_rear_right),
                ],
            ),
            Frame::new(cmd::RECOIL_TIMING, [4, 4, 4, 0]),
            Frame::flag(cmd::RECOIL_ENABLE, self.enabled),
            Frame::new(cmd::RECOIL_STRENGTH_EXT, [ext, 0, 0, 0]),
        ]
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let cfg: Self = toml::from_str(&text).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        })?;
        // Per-gun tables are raw TOML until merged, so check them now rather than when the
        // gun is plugged in.
        for id in cfg.guns.keys() {
            cfg.gun_for(Some(id)).map_err(|e| {
                ConfigError::Invalid(format!("{}: [guns.\"{id}\"]: {e}", path.display()))
            })?;
        }
        cfg.check_games()
            .map_err(|e| ConfigError::Invalid(format!("{}: {e}", path.display())))?;
        Ok(cfg)
    }

    /// Every game's gun settings are raw TOML until merged, so check them all, not only the one
    /// in use.
    fn check_games(&self) -> Result<()> {
        for (id, game) in &self.games {
            self.merged_gun(None, Some(game))
                .map_err(|e| ConfigError::Invalid(format!("[games.\"{id}\".gun]: {e}")))?;
        }
        Ok(())
    }

    /// The setup of the game being played, if one is selected.
    pub fn game(&self) -> Option<&Game> {
        self.games.get(self.global.game.as_deref()?)
    }

    /// The display to play on: the game's, else `global.screen`.
    pub fn screen(&self) -> Option<&str> {
        self.game()
            .and_then(|g| g.screen.as_deref())
            .or(self.global.screen.as_deref())
    }

    /// Load `path` if it exists, otherwise defaults.
    pub fn load_or_default(path: &Path) -> Result<Self> {
        if path.exists() {
            Self::load(path)
        } else {
            Ok(Self::default())
        }
    }

    /// The whole configuration, every key spelled out.
    pub fn to_toml_full(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// Only what differs from the defaults, which is what a config file should contain.
    pub fn to_toml(&self) -> String {
        let Ok(mut me) = toml::Table::try_from(self) else {
            return String::new();
        };
        let def = toml::Table::try_from(Self::default()).unwrap_or_default();
        prune_defaults(&mut me, &def);
        // Per-gun tables are deltas already; keep them whole so an explicit default (say
        // `recoil.enabled = false` on one gun) survives a rewrite.
        if let Ok(guns) = toml::Value::try_from(&self.guns) {
            if !self.guns.is_empty() {
                me.insert("guns".into(), guns);
            }
        }
        toml::to_string_pretty(&me).unwrap_or_default()
    }

    /// The effective display settings: the profile named, else `global.profile`, else
    /// `[display]`, with the game's own laid over them.
    pub fn display_for(&self, profile: Option<&str>) -> Result<Display> {
        let base = match profile.or(self.global.profile.as_deref()) {
            None => Ok(self.display.clone()),
            Some(name) => self
                .profiles
                .get(name)
                .map(|o| self.display.with_overrides(o))
                .ok_or_else(|| ConfigError::Invalid(format!("no display profile named {name:?}"))),
        }?;
        Ok(match self.game() {
            Some(g) => base.with_overrides(&g.display),
            None => base,
        })
    }

    /// The settings for one gun: `[gun]` with that gun's `[guns.<id>]` table merged over it,
    /// then the game's. A gun with no id, or no table, gets `[gun]`; the name defaults to the id.
    pub fn gun_for(&self, id: Option<&str>) -> Result<GunConfig> {
        self.merged_gun(id, self.game())
    }

    fn merged_gun(&self, id: Option<&str>, game: Option<&Game>) -> Result<GunConfig> {
        let mut base =
            toml::Table::try_from(&self.gun).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        if let Some(over) = id.and_then(|i| self.guns.get(i)) {
            merge_tables(&mut base, over);
        }
        if let Some(game) = game {
            merge_tables(&mut base, &game.gun);
        }
        let mut gc: GunConfig = base
            .try_into()
            .map_err(|e: toml::de::Error| ConfigError::Invalid(e.message().to_owned()))?;
        if gc.name.is_empty() {
            gc.name = id.unwrap_or("gun").to_owned();
        }
        Ok(gc)
    }

    /// Recoil configuration frames are sent with this pause between them.
    pub fn recoil_gap(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.global.recoil_gap_ms)
    }
}

/// Copy `over` into `base`, recursing into tables so `recoil.strength = 60` leaves the rest
/// of `[recoil]` alone.
fn merge_tables(base: &mut toml::Table, over: &toml::Table) {
    for (k, v) in over {
        match (base.get_mut(k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge_tables(b, o),
            _ => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

/// One setting to save: where it is in the file, and its new value; without one, it is removed
/// (a whole section, if that is what the path names).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub path: Vec<String>,
    pub value: Option<toml::Value>,
}

impl Change {
    pub fn new(path: &[&str], value: impl Into<toml::Value>) -> Self {
        Self {
            path: path.iter().map(|&s| s.to_owned()).collect(),
            value: Some(value.into()),
        }
    }
}

/// `text` with `changes` made, everything else (comments included) left as it was.
fn with_values(text: &str, changes: &[Change]) -> anyhow::Result<String> {
    use anyhow::Context as _;
    let mut doc: toml_edit::DocumentMut = text.parse()?;
    for change in changes {
        let (key, parents) = change.path.split_last().context("a setting needs a name")?;
        let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
        let Some(new) = &change.value else {
            // Nothing is made on the way to something that is not there.
            let holder = parents.iter().try_fold(table, |t, name| {
                t.get_mut(name).and_then(toml_edit::Item::as_table_like_mut)
            });
            if let Some(t) = holder {
                t.remove(key);
            }
            continue;
        };
        for name in parents {
            table = table
                .entry(name)
                .or_insert_with(|| {
                    let mut t = toml_edit::Table::new();
                    // No header of its own unless something is set directly in it.
                    t.set_implicit(true);
                    toml_edit::Item::Table(t)
                })
                .as_table_like_mut()
                .with_context(|| format!("{name} is not a section"))?;
        }
        let mut value: toml_edit::Value = new.to_string().parse()?;
        // A note beside a setting is about the setting; beside a measurement, the old number.
        if let Some(old) = table.get(key).and_then(toml_edit::Item::as_value) {
            if key != "calibration" {
                *value.decor_mut() = old.decor().clone();
            }
        }
        table.insert(key, toml_edit::Item::Value(value));
    }
    let out = doc.to_string();
    // Never write a file the next start could not read.
    let cfg: Config = toml::from_str(&out)?;
    for id in cfg.guns.keys() {
        cfg.gun_for(Some(id))?;
    }
    cfg.check_games()?;
    Ok(out)
}

/// What a new user on a Mac starts with: the thin border, and the gun's own mouse as the pointer,
/// which needs no permission beyond the camera.
#[cfg(target_os = "macos")]
const STARTER: &str = "\
# Settings for the Sinden Lightgun. The settings window changes these; you do not need to.

[global]
cursor = \"gun\"

[display]
border_style = \"plain\"
border_thickness = 1.0
hover_smoothing = 0.9
gunsight_y = 4.39
";

/// Take over the settings of Sindenrs, as this app was called before. That file is left where it is.
#[cfg(target_os = "macos")]
pub fn adopt_old(path: &Path) -> std::io::Result<bool> {
    let old = path.parent().and_then(Path::parent).map(|d| d.join("sindenrs/config.toml"));
    let Some(old) = old.filter(|o| o.is_file() && !path.exists()) else {
        return Ok(false);
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::copy(old, path).map(|_| true)
}

/// Give a new user a configuration file to start from. Leaves one that is there alone.
#[cfg(target_os = "macos")]
pub fn write_starter(path: &Path) -> std::io::Result<bool> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::File::options().write(true).create_new(true).open(path) {
        Ok(mut f) => f.write_all(STARTER.as_bytes()).map(|()| true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

/// Save the display to play on into the configuration file, creating it if need be: for the
/// game being played, if there is one, as everywhere in the settings window.
pub fn save_screen(path: &std::path::Path, screen: &str) -> anyhow::Result<()> {
    let cfg = Config::load_or_default(path)?;
    let change = match (cfg.game(), &cfg.global.game) {
        (Some(_), Some(id)) => Change::new(&["games", id, "screen"], screen),
        _ => Change::new(&["global", "screen"], screen),
    };
    save_values(path, &[change])
}

/// Make `changes` in the configuration file, creating it if need be.
pub fn save_values(path: &std::path::Path, changes: &[Change]) -> anyhow::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let out = with_values(&text, changes)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Write beside it and rename, so an interrupted save cannot leave half a file.
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Remove every key of `t` whose value equals the default's; drop tables left empty.
fn prune_defaults(t: &mut toml::Table, def: &toml::Table) {
    t.retain(|k, v| match (v, def.get(k)) {
        (toml::Value::Table(sub), Some(toml::Value::Table(d))) => {
            prune_defaults(sub, d);
            !sub.is_empty()
        }
        (v, Some(d)) => v != d,
        (_, None) => true,
    });
}

/// The header `config init` writes above the detected guns.
pub fn example_header() -> &'static str {
    "# coretrigger configuration. Every key is optional; `coretrigger config show --defaults` lists\n\
     # them all with their defaults, and `coretrigger config show` prints what is in effect.\n\
     #\n\
     # [global]    log, profile, auto_recover, recoil_gap_ms, lens_k1, cursor (macOS: driver|gun),\n\
     #             screen (macOS: \"built-in\", \"external\" or a display's name), sounds,\n\
     #             game (which of [games] is being played)\n\
     # [display]   camera and tracking tuning for the screen in front of you: threshold,\n\
     #             exposure, contrast, border_thickness, aspect, overlay, offset/ratio trims\n\
     # [profiles.<name>]  any subset of [display]; pick one with --profile or global.profile\n\
     # [gun]       what every gun gets: buttons, recoil, joystick, offscreen_reload\n\
     # [guns.\"<id>\"]  per-gun overrides (any [gun] key), keyed by the id `coretrigger list` prints\n\
     # [games.<id>]  a setup per game: name, app, file, console_gun, screen, and any [display] and [gun] keys\n\
     #             under display and gun; the settings window makes these\n\
     #\n\
     # Button actions: none, mouse_left|middle|right, pause, turbo, turbo_reload, border_toggle,\n\
     #   key:<char>, key:return|escape|tab|space|up|down|left|right|f1..f12, joy:<1-20>.\n\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_is_turned_by_its_board_unless_told() {
        let mut d = Display::default();
        assert_eq!(d.mounting(false), (Flip::Both, -1.0));
        assert_eq!(d.mounting(true), (Flip::None, 1.0));
        d.flip = Flip::None;
        assert_eq!(d.mounting(false), (Flip::None, 1.0));
        d.flip = Flip::Both;
        assert_eq!(d.mounting(true), (Flip::Both, -1.0));
        d.orientation = 1.0;
        assert_eq!(d.mounting(true), (Flip::Both, 1.0));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn settings_from_the_old_name_are_taken_over_once() {
        let dir = std::env::temp_dir().join(format!("coretrigger-old-{}", std::process::id()));
        let path = dir.join("coretrigger/config.toml");
        assert!(!adopt_old(&path).expect("nothing to take"));
        std::fs::create_dir_all(dir.join("sindenrs")).expect("dir");
        std::fs::write(dir.join("sindenrs/config.toml"), "[global]\nsounds = false\n").expect("write");
        assert!(adopt_old(&path).expect("take"));
        assert!(!Config::load(&path).expect("read").global.sounds);
        std::fs::write(&path, "").expect("write");
        assert!(!adopt_old(&path).expect("leave alone"));
        assert!(Config::load(&path).expect("read").global.sounds);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_new_user_gets_a_file_and_an_old_one_keeps_theirs() {
        let dir = std::env::temp_dir().join(format!("coretrigger-starter-{}", std::process::id()));
        let path = dir.join("deep/config.toml");
        assert!(write_starter(&path).expect("write"));
        let c = Config::load(&path).expect("it reads back");
        assert!(c.display.plain_border());
        assert_eq!(c.global.cursor, CursorDriver::Gun);
        std::fs::write(&path, "[global]\nsounds = false\n").expect("write");
        assert!(!write_starter(&path).expect("leave alone"));
        assert!(!Config::load(&path).expect("read").global.sounds);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_calibration_drops_the_note_about_the_old_one() {
        let before = "[guns.\"1\"]\nname = \"p\"  # me\ncalibration = [1.0, 2.0] # 27 shots\n";
        let cal = toml::Value::Array(vec![1.5.into(), (-0.5).into()]);
        let changes = [
            Change::new(&["guns", "1", "calibration"], cal),
            Change::new(&["guns", "1", "buttons", "up", "onscreen"], "key:w"),
            Change::new(&["guns", "2", "name"], "q"),
        ];
        let after = with_values(before, &changes).expect("edit");
        assert!(after.contains("# me") && !after.contains("27 shots"), "{after}");
        let c: Config = toml::from_str(&after).expect("parse");
        let g = c.gun_for(Some("1")).expect("gun");
        assert_eq!(g.calibration, Some([1.5, -0.5]));
        assert_eq!(g.buttons.up.onscreen, Action::new("key:w"));
        assert_eq!(g.buttons.up.offscreen, Action::new("key:up"), "the rest keeps its default");
        assert_eq!(c.gun_for(Some("2")).expect("gun").name, "q");
    }

    #[test]
    fn a_game_lays_its_settings_over_the_usual_ones() {
        let text = r#"
[global]
screen = "built-in"
[display]
border_thickness = 1.0
[guns."1"]
calibration = [1.0, 2.0]
buttons.pump.onscreen = "key:r"
[games.area]
name = "Area 51"
app = "x"
screen = "LG"
display.hover_smoothing = 0.7
gun.buttons.pump.onscreen = "key:z"
"#;
        let usual: Config = toml::from_str(text).expect("parse");
        assert_eq!((usual.screen(), usual.game()), (Some("built-in"), None));
        let on = with_values(text, &[Change::new(&["global", "game"], "area")]).expect("select");
        let c: Config = toml::from_str(&on).expect("parse");
        assert_eq!(c.screen(), Some("LG"));
        let d = c.display_for(None).expect("display");
        assert_eq!((d.hover_smoothing, d.border_thickness), (0.7, 1.0));
        let g = c.gun_for(Some("1")).expect("gun");
        assert_eq!(g.buttons.pump.onscreen, Action::new("key:z"));
        assert_eq!(g.calibration, Some([1.0, 2.0]), "calibration is the gun's, not the game's");
        // Removing the game falls back to the usual settings, still selected or not.
        let gone = Change { path: vec!["games".into(), "area".into()], value: None };
        let c: Config = toml::from_str(&with_values(&on, &[gone]).expect("remove")).expect("parse");
        assert_eq!((c.screen(), c.game(), c.games.len()), (Some("built-in"), None, 0));
        assert_eq!(c.gun_for(Some("1")).expect("gun").buttons.pump.onscreen, Action::new("key:r"));
        // Not there to begin with: nothing to do, nothing made.
        let none = Change { path: vec!["a".into(), "b".into()], value: None };
        assert_eq!(with_values("# x\n", &[none]).expect("no-op"), "# x\n");
        let bad = Change::new(&["games", "area", "gun", "buttons", "up", "onscreen"], "bogus");
        assert!(with_values(text, &[bad]).is_err(), "checked though not selected");
    }

    #[test]
    fn saving_the_screen_keeps_the_rest_of_the_file() {
        let with_screen =
            |text: &str, s: &str| with_values(text, &[Change::new(&["global", "screen"], s)]);
        let before = "# mine\n[global]\ncursor = \"gun\" # why\n\n[display]\nflip = \"none\"\n";
        let after = with_screen(before, "LG \"27\"").expect("edit");
        assert!(after.contains("# mine") && after.contains("# why"), "{after}");
        let c: Config = toml::from_str(&after).expect("parse");
        assert_eq!(c.global.screen.as_deref(), Some("LG \"27\""));
        assert_eq!(c.global.cursor, CursorDriver::Gun);
        assert_eq!(c.display.flip, Flip::None);
        let fresh: Config = toml::from_str(&with_screen("", "A").expect("edit")).expect("parse");
        assert_eq!(fresh.global.screen.as_deref(), Some("A"));
        assert!(with_screen("not toml [", "A").is_err());
    }

    #[test]
    fn defaults_round_trip() {
        let c = Config::default();
        assert_eq!(c.to_toml(), "", "defaults write an empty file");
        let back: Config = toml::from_str(&c.to_toml_full()).expect("parse");
        assert_eq!(back, c);
        let ex: Config = toml::from_str(example_header()).expect("header parses");
        assert_eq!(ex, c);
    }

    #[test]
    fn minimal_file_keeps_only_changes() {
        let text = r#"
[global]
recoil_gap_ms = 20
[gun]
recoil.enabled = true
[guns."123"]
name = "player1"
calibration = [-1.9, 0.1]
recoil.strength = 60
"#;
        let c: Config = toml::from_str(text).expect("parse");
        let out = c.to_toml();
        assert!(out.contains("recoil_gap_ms = 20"), "{out}");
        assert!(!out.contains("threshold"), "{out}");
        assert!(!out.contains("[display]"), "{out}");
        let back: Config = toml::from_str(&out).expect("reparse");
        assert_eq!(back, c);
        let g = c.gun_for(Some("123")).expect("merge");
        assert_eq!(g.name, "player1");
        assert_eq!(g.calibration, Some([-1.9, 0.1]));
        assert!(g.recoil.enabled, "baseline survives the merge");
        assert_eq!(g.recoil.strength, 60);
        let other = c.gun_for(Some("999")).expect("baseline");
        assert_eq!(other.name, "999");
        assert!(other.recoil.enabled);
        assert_eq!(other.recoil.strength, 100);
        assert_eq!(c.gun_for(None).expect("no id").name, "gun");
    }

    #[test]
    fn unknown_per_gun_key_is_rejected_at_load() {
        let c: Config = toml::from_str("[guns.\"1\"]\nrecoil.strenght = 3\n").expect("parse");
        assert!(c.gun_for(Some("1")).is_err());
    }

    #[test]
    fn action_values_match_vendor_table() {
        for (s, v) in [
            ("mouse_left", 255),
            ("mouse_right", 253),
            ("key:1", 49),
            ("key:5", 53),
            ("key:a", 97),
            ("key:A", 65),
            ("key:up", 218),
            ("key:right", 215),
            ("key:f1", 194),
            ("key:f12", 205),
            ("key:return", 176),
            ("key:space", 32),
            ("joy:20", 20),
            ("border_toggle", 249),
            ("none", 0),
        ] {
            assert_eq!(Action::new(s).wire_value().unwrap_or(0xEE), v, "{s}");
        }
        assert!(Action::new("key:f13").wire_value().is_err());
        assert!(Action::new("joy:21").wire_value().is_err());
        assert!(Action::new("bogus").wire_value().is_err());
        assert!(toml::from_str::<Slot>("onscreen = \"bogus\"").is_err());
    }

    #[test]
    fn button_frames_layout() {
        let f = Buttons::default().frames().expect("frames");
        assert_eq!(f.len(), 41);
        assert_eq!(f[0].as_bytes(), &[0xAA, 60, 0, 100, 0, 255, 0xBB]); // trigger -> mouse left
        assert_eq!(f[2].as_bytes(), &[0xAA, 60, 0, 102, 0, 49, 0xBB]); // rear left -> '1'
        assert_eq!(f[10].as_bytes()[3], 110); // first offscreen slot
        assert_eq!(f[20].as_bytes()[3], 120); // first modifier
        assert_eq!(f[40].as_bytes()[3], 140); // pedal
    }

    #[test]
    fn recoil_burst_matches_vendor_order() {
        let r = Recoil {
            enabled: true,
            strength: 80,
            ..Default::default()
        };
        let f = r.frames();
        let cmds: Vec<u8> = f.iter().map(Frame::command).collect();
        assert_eq!(cmds, vec![162, 161, 167, 163, 164, 165, 171, 161, 172]);
        // Both strength commands carry the same 0..=250 level, as the Windows app does.
        assert_eq!(f[2].as_bytes()[2], 200);
        assert_eq!(f[8].as_bytes()[2], 200);
        assert_eq!(
            Recoil {
                strength: 100,
                ..Default::default()
            }
            .wire_level(),
            250
        );
        assert_eq!(
            Recoil {
                strength: 0,
                ..Default::default()
            }
            .wire_level(),
            0
        );
        assert_eq!(
            Recoil {
                strength: 40,
                ..Default::default()
            }
            .wire_level(),
            100
        );
        assert_eq!(f[7].as_bytes()[2], 1);
        let off = Recoil::default().frames();
        assert_eq!(off[7].as_bytes()[2], 0);
    }

    #[test]
    fn profiles_and_global_profile() {
        let text = r#"
[global]
profile = "crt"
[display]
threshold = 40
[profiles.crt]
exposure = 120
gunsight_y = 3.0
"#;
        let c: Config = toml::from_str(text).expect("parse");
        let crt = c.display_for(Some("crt")).expect("profile");
        assert_eq!(crt.threshold, 40);
        assert_eq!(crt.exposure, Exposure::Manual(120));
        assert!((crt.gunsight_y - 3.0).abs() < 1e-9);
        assert!(c.display_for(Some("nope")).is_err());
        // global.profile applies when the command line names none.
        assert_eq!(
            c.display_for(None).expect("global profile").exposure,
            Exposure::Manual(120)
        );
        let (x, y) = Display {
            offset_x: 1.0,
            ratio_y: 0.5,
            ..Default::default()
        }
        .finish_aim(50.0, 50.0);
        assert!((x - 51.0).abs() < 1e-9 && (y - 20.1).abs() < 1e-9);
    }
}
