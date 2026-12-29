//! What the settings window talks to.
//!
//! The window is a separate app (`tools/macos/settings`) inside `CoreTrigger.app`. It never touches
//! the gun, the camera or the configuration file itself: it asks the running driver over a Unix
//! socket in the user's private temporary directory. One request per connection: the client
//! writes a command line, for `set` followed by a TOML body, and closes its writing half; the
//! reply is one line of JSON, for `frame` followed by the picture's bytes.

use std::io::{Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use toml::{Table, Value};

use crate::config::{save_values, Change, Config};
use crate::control::{CalSummary, Control, GunEntry, GunList, Request};
use crate::overlay::Scene;
use crate::preview::Live;
use crate::vision::lens::Lens;

/// How long after a button is let go it still shows, so a quick press is not missed.
const PRESS_LINGER: Duration = Duration::from_millis(250);
/// How long one `frame` request keeps camera pictures coming.
const WATCH_FOR: Duration = Duration::from_secs(2);
/// Longest request accepted, in bytes.
const MAX_REQUEST: u64 = 64 * 1024;

pub fn socket_path() -> PathBuf {
    std::env::temp_dir().join("coretrigger-ui.sock")
}

/// The parts of one `run` session the window can see and steer.
#[derive(Clone)]
pub struct Session {
    pub stop: Arc<AtomicBool>,
    pub scene: Arc<Mutex<Scene>>,
    pub live: Arc<Mutex<Live>>,
    pub guns: Arc<Mutex<GunList>>,
    pub lens_k1: f64,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    calibrating: bool,
    calibration: Option<CalSummary>,
    calibration_error: Option<String>,
    listening: bool,
}

pub struct Hub {
    config: PathBuf,
    control: Arc<Control>,
    inner: Mutex<Inner>,
}

impl Hub {
    pub fn new(config: PathBuf, control: Arc<Control>) -> Arc<Self> {
        Arc::new(Self {
            config,
            control,
            inner: Mutex::default(),
        })
    }

    fn with<T: Default>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        self.inner.lock().map(|mut i| f(&mut i)).unwrap_or_default()
    }

    /// A session began. The first one opens the socket: only then is this process known to be
    /// the one driver running.
    pub fn begin(self: &Arc<Self>, session: Session) {
        let first = self.with(|i| {
            i.session = Some(session);
            i.calibrating = false;
            !std::mem::replace(&mut i.listening, true)
        });
        if first {
            if let Err(e) = self.listen() {
                tracing::warn!("the settings window cannot connect: {e}");
            }
        }
    }

    pub fn end(&self) {
        self.with(|i| i.session = None);
    }

    pub fn calibrating(&self) {
        self.with(|i| {
            i.calibrating = true;
            i.calibration = None;
            i.calibration_error = None;
        });
    }

    pub fn calibrated(&self, result: Result<CalSummary, String>) {
        self.with(|i| {
            i.calibrating = false;
            match result {
                Ok(s) => i.calibration = Some(s),
                Err(e) => i.calibration_error = Some(e),
            }
        });
    }

    fn listen(self: &Arc<Self>) -> std::io::Result<()> {
        use std::os::unix::fs::PermissionsExt as _;
        let path = socket_path();
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        let hub = self.clone();
        std::thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if let Err(e) = hub.serve(stream) {
                        tracing::debug!("settings request: {e}");
                    }
                }
            })?;
        Ok(())
    }

    fn serve(&self, mut stream: UnixStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(1)))?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        let mut text = String::new();
        (&stream).take(MAX_REQUEST).read_to_string(&mut text)?;
        let (command, body) = text.split_once('\n').unwrap_or((&text, ""));
        let (reply, bytes) = self.answer(command.trim(), body);
        stream.write_all(json(&Value::Table(reply)).as_bytes())?;
        stream.write_all(b"\n")?;
        stream.write_all(&bytes)
    }

    fn answer(&self, command: &str, body: &str) -> (Table, Vec<u8>) {
        if command == "state" {
            return (self.state(), Vec::new());
        }
        let Some(session) = self.with(|i| i.session.clone()) else {
            // Between sessions, or calibrating: worth asking again shortly.
            let mut t = failure("the driver is busy");
            t.insert("busy".into(), true.into());
            return (t, Vec::new());
        };
        let restart = |request| {
            self.control.set(request);
            session.stop.store(true, Ordering::Relaxed);
        };
        let done = match command {
            "frame" => return picture(&session),
            "set" => changes(body)
                .and_then(|c| save_values(&self.config, &c).map_err(|e| format!("{e:#}")))
                .map(|()| restart(Request::Reload)),
            "calibrate" => {
                restart(Request::Calibrate);
                Ok(())
            }
            "border on" | "border off" => {
                if let Ok(mut s) = session.scene.lock() {
                    s.hidden = command == "border off";
                }
                Ok(())
            }
            "quit" => {
                restart(Request::None);
                Ok(())
            }
            other => Err(format!("unknown request {other:?}")),
        };
        let reply = match done {
            Ok(()) => Table::from_iter([("ok".to_owned(), Value::from(true))]),
            Err(e) => failure(&e),
        };
        (reply, Vec::new())
    }

    fn state(&self) -> Table {
        let (session, calibrating, summary, error) = self
            .inner
            .lock()
            .map(|i| {
                (
                    i.session.clone(),
                    i.calibrating,
                    i.calibration.clone(),
                    i.calibration_error.clone(),
                )
            })
            .unwrap_or_default();
        let mut t = Table::new();
        let phase = match (&session, calibrating) {
            (_, true) => "calibrating",
            (Some(_), _) => "running",
            _ => "restarting",
        };
        t.insert("phase".into(), phase.into());
        if let Some(s) = summary {
            let mut c = Table::new();
            for (k, v) in [("shots", s.shots), ("reached", s.reached), ("targets", s.targets)] {
                c.insert(k.into(), Value::Integer(i64::try_from(v).unwrap_or(0)));
            }
            c.insert("mean".into(), s.mean.into());
            c.insert("expected".into(), s.expected.into());
            c.insert("saved".into(), s.saved.into());
            t.insert("calibration".into(), c.into());
        }
        if let Some(e) = error {
            t.insert("calibration_error".into(), e.into());
        }
        let config = match Config::load_or_default(&self.config) {
            Ok(c) => c,
            Err(e) => {
                t.insert("config_error".into(), e.to_string().into());
                Config::default()
            }
        };
        let mut settings = Table::new();
        if let Ok(mut g) = Table::try_from(&config.global) {
            // The one in effect, which may be the game's.
            if let Some(s) = config.screen() {
                g.insert("screen".into(), s.into());
            }
            settings.insert("global".into(), g.into());
        }
        if let Some(d) = config.display_for(None).ok().and_then(|d| Table::try_from(d).ok()) {
            settings.insert("display".into(), d.into());
        }
        if let Some(g) = config.gun_for(None).ok().and_then(|g| Table::try_from(g).ok()) {
            settings.insert("gun".into(), g.into());
        }
        t.insert("settings".into(), settings.into());
        if let Ok(g) = Table::try_from(&config.games) {
            t.insert("games".into(), g.into());
        }
        let mut guns = Vec::new();
        if let Some(s) = &session {
            let hidden = s.scene.lock().is_ok_and(|s| s.hidden);
            t.insert("border".into(), (!hidden).into());
            let list = s.guns.lock().map(|g| g.clone()).unwrap_or_default();
            if let Some(p) = list.problem {
                t.insert("problem".into(), p.into());
            }
            guns.extend(list.guns.iter().map(|g| gun(g, &config, &s.live)));
        }
        t.insert("guns".into(), Value::Array(guns));
        t
    }
}

fn gun(entry: &GunEntry, config: &Config, live: &Mutex<Live>) -> Value {
    let status = entry.status.lock().map(|s| s.clone()).unwrap_or_default();
    let mut g = Table::new();
    if let Some(id) = &entry.id {
        g.insert("id".into(), id.as_str().into());
    }
    g.insert("name".into(), status.name.as_str().into());
    let count = |n: u64| Value::Integer(i64::try_from(n).unwrap_or(i64::MAX));
    g.insert("frames".into(), count(status.frames));
    g.insert("found".into(), count(status.found));
    g.insert("fps".into(), status.fps.into());
    // How old a picture is when it gets here, and how long it then takes, on average.
    let ms = |d: Duration| Value::from((d.as_secs_f64() * 1e5).round() / 100.0);
    g.insert("age_ms".into(), ms(status.age_mean));
    g.insert("proc_ms".into(), ms(status.proc_mean));
    g.insert("write_ms".into(), ms(status.write_mean));
    let aim = live.lock().ok().and_then(|l| l.guns.get(&status.name).and_then(|g| g.aim));
    if let Some([x, y]) = aim {
        g.insert("aim".into(), Value::Array(vec![x.into(), y.into()]));
    }
    let pressed = status
        .pressed
        .iter()
        .enumerate()
        .filter(|(_, t)| t.is_some_and(|t| t.elapsed() < PRESS_LINGER))
        .map(|(i, _)| Value::Integer(i64::try_from(i).unwrap_or(-1)))
        .collect();
    g.insert("pressed".into(), Value::Array(pressed));
    if let Some(c) = config
        .gun_for(entry.id.as_deref())
        .ok()
        .and_then(|c| Table::try_from(c).ok())
    {
        g.insert("settings".into(), c.into());
    }
    g.into()
}

/// The first gun's camera view at half size, and the border's outline on it as fractions of the
/// picture. Asking also keeps pictures coming for a moment, so the first request finds none.
fn picture(session: &Session) -> (Table, Vec<u8>) {
    let view = session.live.lock().ok().and_then(|mut l| {
        l.watched = Some(Instant::now() + WATCH_FOR);
        l.guns.values().find_map(|g| g.view.clone())
    });
    let Some(v) = view else {
        return (failure("no picture yet"), Vec::new());
    };
    #[allow(clippy::cast_precision_loss)]
    let (fw, fh) = (v.w as f64 * 2.0, v.h as f64 * 2.0);
    let point = |p: [f64; 2]| Value::Array(vec![(p[0] / fw).into(), (p[1] / fh).into()]);
    let mut t = Table::new();
    t.insert("w".into(), Value::Integer(i64::try_from(v.w).unwrap_or(0)));
    t.insert("h".into(), Value::Integer(i64::try_from(v.h).unwrap_or(0)));
    t.insert("aim".into(), point(v.aim_pixel));
    if let Some(q) = v.corners {
        // Corners come without the lens's bend, the picture with it: put it back.
        let lens = Lens::centred(session.lens_k1, v.w * 2, v.h * 2);
        let mut outline = Vec::new();
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            for k in 0..8 {
                let f = f64::from(k) / 8.0;
                outline.push(point(lens.distort([
                    a[0] + (b[0] - a[0]) * f,
                    a[1] + (b[1] - a[1]) * f,
                ])));
            }
        }
        t.insert("outline".into(), Value::Array(outline));
    }
    (t, v.luma)
}

fn failure(why: &str) -> Table {
    Table::from_iter([("error".to_owned(), Value::from(why))])
}

fn changes(body: &str) -> Result<Vec<Change>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        change: Vec<Change>,
    }
    toml::from_str::<Body>(body)
        .map(|b| b.change)
        .map_err(|e| e.message().to_owned())
}

/// TOML values as JSON, which has all the same shapes bar dates (sent as text).
fn json(v: &Value) -> String {
    let text = |s: &str| {
        let mut o = String::with_capacity(s.len() + 2);
        o.push('"');
        for c in s.chars() {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                c if u32::from(c) < 0x20 => o.push_str(&format!("\\u{:04x}", u32::from(c))),
                c => o.push(c),
            }
        }
        o.push('"');
        o
    };
    match v {
        Value::String(s) => text(s),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) if f.is_finite() => f.to_string(),
        Value::Float(_) => "null".into(),
        Value::Boolean(b) => b.to_string(),
        Value::Datetime(d) => text(&d.to_string()),
        Value::Array(a) => format!("[{}]", a.iter().map(json).collect::<Vec<_>>().join(",")),
        Value::Table(t) => format!(
            "{{{}}}",
            t.iter()
                .map(|(k, v)| format!("{}:{}", text(k), json(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

/// Open the settings window: the app beside this one in the bundle. `false` if there is none
/// (the driver was not started from `CoreTrigger.app`).
pub fn open_window() -> bool {
    let app = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.parent()?.join("Helpers/CoreTrigger Settings.app")))
        .filter(|p| p.exists());
    let Some(app) = app else {
        return false;
    };
    std::process::Command::new("open")
        .arg(app)
        .spawn()
        .inspect_err(|e| tracing::warn!("could not open the settings window: {e}"))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Status;

    fn hub(name: &str) -> (Arc<Hub>, Session, PathBuf) {
        let dir = std::env::temp_dir().join(format!("coretrigger-ui-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[guns.\"7\"]\nname = \"p1\" # me\n").expect("write");
        let hub = Hub::new(path, Arc::new(Control::new()));
        let status = Status {
            name: "p1".into(),
            ..Default::default()
        };
        let session = Session {
            stop: Arc::default(),
            scene: Arc::default(),
            live: Arc::default(),
            guns: Arc::new(Mutex::new(GunList {
                guns: vec![GunEntry {
                    id: Some("7".into()),
                    status: Arc::new(Mutex::new(status)),
                }],
                problem: None,
            })),
            lens_k1: 0.0,
        };
        (hub, session, dir)
    }

    #[test]
    fn a_change_is_saved_and_restarts_the_session() {
        let (hub, session, dir) = hub("set");
        let body = "[[change]]\npath = [\"guns\", \"7\", \"buttons\", \"trigger\", \"onscreen\"]\nvalue = \"key:a\"\n";
        let (r, _) = hub.answer("set", body);
        assert!(r.contains_key("busy"), "no session yet: {r:?}");
        hub.with(|i| i.session = Some(session.clone()));
        let (r, _) = hub.answer("set", body);
        assert_eq!(r.get("ok"), Some(&Value::from(true)), "{r:?}");
        assert!(session.stop.load(Ordering::Relaxed));
        assert_eq!(hub.control.take(), Request::Reload);
        let state = json(&hub.state().into());
        assert!(state.contains(r#""onscreen":"key:a""#), "{state}");
        assert!(state.contains(r#""phase":"running""#), "{state}");
        let text = std::fs::read_to_string(&hub.config).expect("read");
        assert!(text.contains("# mine") && text.contains("# me"), "{text}");
        std::fs::remove_dir_all(dir).expect("tidy");
    }

    #[test]
    fn a_game_made_in_the_window_takes_effect_and_goes_away() {
        let (hub, session, dir) = hub("game");
        hub.with(|i| i.session = Some(session));
        let set = |body: &str| {
            let (r, _) = hub.answer("set", body);
            assert_eq!(r.get("ok"), Some(&Value::from(true)), "{r:?}");
            json(&hub.state().into())
        };
        let change = |path: &str, value: &str| format!("[[change]]\npath = {path}\n{value}\n");
        let state = set(&[
            change(r#"["games", "area-51", "name"]"#, r#"value = "Area 51""#),
            change(r#"["games", "area-51", "app"]"#, r#"value = "x""#),
            change(r#"["games", "area-51", "screen"]"#, r#"value = "LG""#),
            change(r#"["games", "area-51", "gun", "buttons", "pump", "onscreen"]"#, r#"value = "key:r""#),
            change(r#"["global", "game"]"#, r#"value = "area-51""#),
        ].concat());
        assert!(state.contains(r#""screen":"LG""#), "{state}");
        assert_eq!(state.matches(r#""onscreen":"key:r""#).count(), 3, "game, [gun], gun: {state}");
        let state = set(&[
            change(r#"["global", "game"]"#, ""),
            change(r#"["games", "area-51"]"#, ""),
        ].concat());
        assert!(!state.contains("LG") && !state.contains(r#""key:r""#), "{state}");
        std::fs::remove_dir_all(dir).expect("tidy");
    }

    #[test]
    fn a_bad_change_is_refused_and_the_file_left_alone() {
        let (hub, session, dir) = hub("bad");
        hub.with(|i| i.session = Some(session.clone()));
        let before = std::fs::read_to_string(&hub.config).expect("read");
        for (path, value) in [
            ("[\"guns\", \"7\", \"buttons\", \"trigger\", \"onscreen\"]", "\"bogus\""),
            ("[\"display\", \"no_such_key\"]", "1"),
            ("[\"display\", \"border_thickness\"]", "\"wide\""),
        ] {
            let (r, _) = hub.answer("set", &format!("[[change]]\npath = {path}\nvalue = {value}\n"));
            assert!(r.contains_key("error"), "{path}: {r:?}");
        }
        assert!(!session.stop.load(Ordering::Relaxed), "nothing to restart for");
        assert_eq!(std::fs::read_to_string(&hub.config).expect("read"), before);
        std::fs::remove_dir_all(dir).expect("tidy");
    }

    #[test]
    fn json_escapes_text() {
        let v = Value::from("a \"b\" \\ \n ⌘");
        assert_eq!(json(&v), "\"a \\\"b\\\" \\\\ \\u000a ⌘\"");
        assert_eq!(json(&Value::from(f64::NAN)), "null");
    }
}
