#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Tasker: a small local task manager (Windows / Linux).
//!
//! Command line:
//!   tasker                 start (or show the running instance)
//!   tasker --minimized     start hidden in the tray (autostart uses this)
//!   tasker --add "text"    add a task (quick-add syntax) to the running instance
//!   tasker --show          show the running instance's window
//!   tasker --version
//! Developer flags: --screenshot <file.png> [--view today|upcoming|background|onhold|done|settings|reminder|editor]
//!   [--lang en|ru|sr|sr-cyrl|zh] [--demo] [--size 1920x1080] [--zoom 1.5], --write-icons <dir>,
//!   --diag <file> (packaging facts: MSIX package, startup task)

mod fmt;
mod fonts;
mod hub;
mod i18n;
mod icon;
mod ipc;
mod notify;
mod paths;
mod platform;
mod scheduler;
mod textmenu;
mod ui;

use chrono::Local;
use tasker_core::parse::Keywords;
use tasker_core::repo::NewTask;
use tasker_core::Repo;

use crate::i18n::{I18n, SOURCES};

/// Process start, for the "first frame after N ms" measurement.
pub static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Quick-add from the command line: keywords of every UI language are accepted.
pub fn add_from_text(repo: &mut Repo<Local>, text: &str) -> Result<i64, String> {
    let mut kw = Keywords::english();
    for (lang, _, _) in SOURCES {
        kw = kw.merged(&I18n::new(lang).keywords());
    }
    let p = tasker_core::parse::parse(text, &kw, repo.now(), &Local).map_err(|e| e.to_string())?;
    repo.create(NewTask { title: p.title, priority: p.priority, due_at: p.due_at, ..Default::default() })
        .map(|t| t.id)
        .map_err(|e| e.to_string())
}

struct Args {
    minimized: bool,
    add: Option<String>,
    show: bool,
    screenshot: Option<std::path::PathBuf>,
    view: Option<ui::View>,
    lang: Option<String>,
    demo: bool,
    reminder_shot: bool,
    select_first: bool,
    /// Window inner size in pixels (store screenshots: 1920x1080).
    size: Option<[f32; 2]>,
    /// UI zoom on top of the display scale (store screenshots: 1.5 = 1280x720 points in 1920x1080 px).
    zoom: Option<f32>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        minimized: false,
        add: None,
        show: false,
        screenshot: None,
        view: None,
        lang: None,
        demo: false,
        reminder_shot: false,
        select_first: false,
        size: None,
        zoom: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--minimized" | "--hidden" => a.minimized = true,
            "--show" => a.show = true,
            "--add" => a.add = Some(it.next().ok_or("--add needs a text")?),
            "--screenshot" => a.screenshot = Some(it.next().ok_or("--screenshot needs a path")?.into()),
            "--lang" => a.lang = Some(it.next().ok_or("--lang needs a value")?),
            "--demo" => a.demo = true,
            "--size" => {
                let v = it.next().ok_or("--size needs WxH")?;
                let (w, h) = v.split_once('x').ok_or("--size needs WxH")?;
                a.size = Some([w.parse().map_err(|_| "bad --size")?, h.parse().map_err(|_| "bad --size")?]);
            }
            "--zoom" => a.zoom = Some(it.next().ok_or("--zoom needs a factor")?.parse().map_err(|_| "bad --zoom")?),
            "--diag" => {
                let file = it.next().ok_or("--diag needs a file")?;
                let text = format!("{}data={}\n", platform::diag(), paths::Paths::detect().data.display());
                std::fs::write(&file, text).map_err(|e| e.to_string())?;
                std::process::exit(0);
            }
            "--view" => {
                let v = it.next();
                if v.as_deref() == Some("reminder") {
                    a.reminder_shot = true;
                    continue;
                }
                if v.as_deref() == Some("editor") {
                    a.select_first = true;
                    continue;
                }
                a.view = Some(match v.as_deref() {
                    Some("today") => ui::View::Today,
                    Some("upcoming") => ui::View::Upcoming,
                    Some("background") => ui::View::Background,
                    Some("onhold") => ui::View::OnHold,
                    Some("done") => ui::View::Done,
                    Some("settings") => ui::View::Settings,
                    other => return Err(format!("unknown view {other:?}")),
                })
            }
            "--version" | "-V" => {
                println!("tasker {}\nCopyright (C) 2026 nikvladimirovic\nLicense GPL-3.0-or-later <https://www.gnu.org/licenses/gpl-3.0.html>\nThis is free software: you are free to change and redistribute it. There is NO WARRANTY.", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--write-icons" => {
                let dir = std::path::PathBuf::from(it.next().ok_or("--write-icons needs a dir")?);
                write_icons(&dir).map_err(|e| e.to_string())?;
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("tasker [--minimized] [--add \"text\"] [--show] [--version]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(a)
}

fn write_icons(dir: &std::path::Path) -> std::io::Result<()> {
    for s in [16u32, 32, 48, 64, 128, 256] {
        let d = dir.join(format!("hicolor/{s}x{s}/apps"));
        std::fs::create_dir_all(&d)?;
        std::fs::write(d.join("tasker.png"), icon::png(s, &icon::rgba(s, false)))?;
    }
    std::fs::write(dir.join("tasker.ico"), icon::ico(&[16, 24, 32, 48, 64, 256]))?;
    Ok(())
}

fn init_logging(paths: &paths::Paths) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("tasker")
        .filename_suffix("log")
        .max_log_files(7)
        .build(&paths.logs)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt().with_writer(writer).with_ansi(false).with_max_level(tracing::Level::INFO).init();
    Some(guard)
}

/// Seed a few tasks for screenshots/demos (only into an empty DB).
fn seed_demo(paths: &paths::Paths, lang: i18n::Lang) {
    let Ok(mut repo) = Repo::open(&paths.db, Local) else { return };
    if !repo.list().map(|l| l.is_empty()).unwrap_or(false) {
        return;
    }
    let now = repo.now();
    let titles: &[&str] = match lang {
        i18n::Lang::Ru => &[
            "Оплатить интернет",
            "Позвонить Марко",
            "Отчёт за ноябрь",
            "Купить подарок маме",
            "Прочитать «Дюну»",
            "Записаться к стоматологу",
        ],
        i18n::Lang::SrLatn => {
            &["Platiti internet", "Pozvati Marka", "Izveštaj za novembar", "Kupiti poklon mami", "Pročitati „Dinu”", "Zakazati zubara"]
        }
        i18n::Lang::SrCyrl => {
            &["Платити интернет", "Позвати Марка", "Извештај за новембар", "Купити поклон мами", "Прочитати „Дину”", "Заказати зубара"]
        }
        i18n::Lang::Zh => &["支付网费", "给马可打电话", "十一月报告", "给妈妈买礼物", "读《沙丘》", "预约牙医"],
        i18n::Lang::En => {
            &["Pay the internet bill", "Call Marko", "November report", "Buy a present for mum", "Read \"Dune\"", "Book the dentist"]
        }
    };
    use tasker_core::{Priority, Status};
    let mk = |repo: &mut Repo<Local>, i: usize, due: Option<i64>, p: Option<Priority>, rrule: Option<String>| {
        repo.create(NewTask { title: titles[i].into(), due_at: due, priority: p, rrule, ..Default::default() }).map(|t| t.id).unwrap_or(0)
    };
    let today_eve = now - now % 3600 + 3 * 3600;
    let overdue = now - 2 * 3600;
    let rule = tasker_core::rrule::Rule::monthly(1, None, overdue, &Local).to_string();
    mk(&mut repo, 0, Some(overdue), Some(Priority::High), Some(rule));
    let call = mk(&mut repo, 1, Some(today_eve), Some(Priority::Medium), None);
    let _ = repo.set_status(call, Status::InProgress);
    mk(&mut repo, 2, Some(now + 3 * 86_400), Some(Priority::Medium), None);
    mk(&mut repo, 3, Some(now + 6 * 86_400), None, None);
    mk(&mut repo, 4, None, Some(Priority::Low), None);
    let w = mk(&mut repo, 5, None, None, None);
    let _ = repo.set_status(w, Status::Waiting);
}

fn main() {
    let _ = STARTED.set(std::time::Instant::now());
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("tasker: {e}");
            std::process::exit(2);
        }
    };
    let paths = paths::Paths::detect();
    if let Err(e) = paths.ensure() {
        eprintln!("tasker: cannot create {}: {e}", paths.data.display());
    }
    let _log = init_logging(&paths);
    // panic = "abort" in release: log the panic before the process dies.
    let panic_file = paths.logs.join("panic.log");
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        // written synchronously: the async log writer may not flush before abort
        let _ = std::fs::write(&panic_file, format!("{info}\n{bt}"));
        tracing::error!("panic: {info}\n{bt}");
        eprintln!("tasker panic: {info}");
    }));
    tracing::info!("Tasker {} starting, data in {}", env!("CARGO_PKG_VERSION"), paths.data.display());

    let (hub, rx) = hub::Hub::new();
    let db = paths.db.clone();
    let ipc_hub = hub.clone();
    let bind = ipc::bind(move |cmd| match cmd {
        ipc::Command::Show => {
            ipc_hub.send(hub::Msg::Show);
            "ok".into()
        }
        ipc::Command::Add(text) => match Repo::open(&db, Local).map_err(|e| e.to_string()).and_then(|mut r| add_from_text(&mut r, &text)) {
            Ok(id) => {
                ipc_hub.send(hub::Msg::DataChanged);
                let _ = id;
                "ok".into()
            }
            Err(e) => format!("err {e}"),
        },
    });
    match bind {
        Ok(ipc::Bind::Secondary) => {
            let cmd = match &args.add {
                Some(t) => ipc::Command::Add(t.clone()),
                None => ipc::Command::Show,
            };
            match ipc::send(&cmd) {
                Ok(r) if r == "ok" => std::process::exit(0),
                Ok(r) => {
                    eprintln!("tasker: {}", r.trim_start_matches("err "));
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("tasker: the running instance did not answer: {e}");
                    std::process::exit(1);
                }
            }
        }
        Ok(ipc::Bind::Primary) => paths::adopt_installer_data(&paths),
        Err(e) => tracing::warn!("single-instance socket unavailable: {e}"),
    }
    if args.show && args.add.is_none() && args.screenshot.is_none() {
        // nothing was running: just start normally
    }

    if let Some(lang) = &args.lang {
        if let Ok(mut r) = Repo::open(&paths.db, Local) {
            let (l, cyr) = match lang.as_str() {
                "sr-cyrl" => ("sr", true),
                other => (other, false),
            };
            let _ = r.set_setting("lang", l);
            let _ = r.set_setting("sr_cyrillic", if cyr { "1" } else { "0" });
            let _ = r.set_setting("autostart", "0");
            r.use_config(Default::default());
        }
    }
    if args.demo || args.screenshot.is_some() {
        let lang = Repo::open(&paths.db, Local).ok().map(|r| ui::Prefs::load(&r).lang()).unwrap_or(i18n::Lang::En);
        seed_demo(&paths, lang);
    }

    let start_hidden = (args.minimized || platform::launched_at_logon()) && args.screenshot.is_none();
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title(platform::app_name())
        .with_app_id("tasker")
        .with_inner_size(args.size.unwrap_or([1000.0, 640.0]))
        .with_min_inner_size([420.0, 200.0])
        .with_visible(!start_hidden)
        .with_icon(eframe::egui::IconData { rgba: icon::rgba(64, false), width: 64, height: 64 });
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let boot = ui::Boot {
        paths,
        hub,
        rx,
        start_hidden,
        cli_add: args.add,
        screenshot: args.screenshot.map(|p| (p, args.view)),
        reminder_shot: args.reminder_shot,
        select_first: args.select_first,
    };
    tracing::info!("starting the window (hidden: {start_hidden})");
    let zoom = args.zoom;
    let result = eframe::run_native(
        "Tasker",
        options,
        Box::new(move |cc| {
            if let Some(z) = zoom {
                cc.egui_ctx.set_zoom_factor(z);
            }
            Ok(Box::new(ui::TaskerApp::new(cc, boot)))
        }),
    );
    tracing::info!("event loop finished: {result:?}");
    if let Err(e) = result {
        tracing::error!("eframe: {e}");
        eprintln!("tasker: {e}");
        startup_error(&e.to_string());
        std::process::exit(1);
    }
}

/// The window could not be created (most often: no OpenGL 2.0 driver on a VM / over RDP / on an old
/// GPU). Without this the app would just vanish; show a native message box instead.
fn startup_error(err: &str) {
    let lang = Repo::open(&paths::Paths::detect().db, Local)
        .ok()
        .map(|r| ui::Prefs::load(&r).lang())
        .unwrap_or_else(|| i18n::Lang::resolve("system", false));
    let i = I18n::new(lang);
    let lower = err.to_lowercase();
    let key = if lower.contains("opengl") || lower.contains("glutin") { "error-no-opengl" } else { "error-window" };
    let text = i.ta(key, &[("msg", err.to_string().into())]);
    if std::env::var_os("TASKER_NO_DIALOG").is_some() {
        eprintln!("{text}");
        return;
    }
    message_box(platform::app_name(), &text);
}

#[cfg(windows)]
fn message_box(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, c) = (w(text), w(title));
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn message_box(title: &str, text: &str) {
    // zenity (GNOME/GTK) or kdialog (KDE); a desktop notification as the last resort
    for (prog, args) in
        [("zenity", vec!["--error", "--title", title, "--text", text]), ("kdialog", vec!["--title", title, "--error", text])]
    {
        if std::process::Command::new(prog).args(&args).status().is_ok_and(|s| s.success()) {
            return;
        }
    }
    let _ = notify_rust::Notification::new().appname("Tasker").summary(title).body(text).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_add_understands_every_language() {
        let mut repo = Repo::open_in_memory(Local).unwrap();
        for text in ["Milk !2 @tomorrow 9:00", "Молоко @завтра 9:00", "Mleko @sutra 9:00", "Млеко @сутра 9:00", "牛奶 @明天 9:00"]
        {
            let id = add_from_text(&mut repo, text).unwrap();
            assert!(repo.get(id).unwrap().due_at.is_some(), "{text}");
        }
        assert!(add_from_text(&mut repo, "@tomorrow").is_err());
    }
}
