//! `halcyon-taskbar` — Rust host. Windows keeps the taskbar overlay. macOS and
//! Linux run their own dock or panel window. `--render` paints one frame on
//! every OS. It does not replace `AudioTaskbar.exe`.
#![cfg_attr(windows, windows_subsystem = "windows")]

use halcyon::config::AppConfig;
use halcyon::i18n;
use halcyon::render::{self, Diorama};
use halcyon::scene::{self, ComposeInput};
use halcyon::seasons::{self, SeasonCycler};
use halcyon::time::CivilTime;
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("{} {}", i18n::APP_NAME, halcyon::VERSION);
        return ExitCode::SUCCESS;
    }
    if let Some(path) = flag_value(&args, "--render") {
        if let Err(err) = render_preview(&args, &path) {
            eprintln!("{err}");
            return ExitCode::from(1);
        }
        println!("wrote {path}");
        return ExitCode::SUCCESS;
    }
    #[cfg(windows)]
    {
        if args.iter().any(|a| a == "--self-check") {
            return if headless_ok() { ExitCode::SUCCESS } else { ExitCode::from(2) };
        }
        match halcyon::winhost::run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                halcyon::host_log::line(&format!("exit: {err}"));
                eprintln!("{err}");
                ExitCode::from(1)
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if !headless_ok() {
            return ExitCode::from(2);
        }
        return match halcyon::host_linux::run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::from(1)
            }
        };
    }
    #[cfg(target_os = "macos")]
    {
        if !headless_ok() {
            return ExitCode::from(2);
        }
        return match halcyon::host_macos::run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::from(1)
            }
        };
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = args;
        if headless_ok() {
            println!(
                "{name} {ver} (Rust port). No desktop host is built for this OS. Use --render out.bmp to paint one frame.",
                name = i18n::APP_NAME,
                ver = halcyon::VERSION
            );
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        }
    }
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn render_preview(args: &[String], path: &str) -> Result<(), String> {
    let mut cfg = AppConfig::fresh();
    if let Some(preview) = flag_value(args, "--preview") {
        cfg.apply_weather_override_selection(&preview);
    }
    if let Some(region) = flag_value(args, "--region") {
        cfg.region_mode = region;
        cfg.normalize();
    }
    if let Some(season) = flag_value(args, "--season") {
        cfg.season = season;
        cfg.normalize();
    }
    let hour = flag_value(args, "--hour").and_then(|s| s.parse::<f32>().ok());
    // Moon phase follows the machine date, the same `DateTime.Now` the C# preview uses.
    // `--hour` only replaces the clock hour.
    let now = CivilTime::from_unix_seconds(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0),
    );
    let local = CivilTime::new(now.year, now.month, now.day, hour.unwrap_or(now.hour as f32) as u32, 0, 0);
    let mut cycler = SeasonCycler::new();
    let season = cycler.current(local, &cfg.season, cfg.season_cycle_minutes, seasons::FALLBACK_LATITUDE);
    let preview = cfg.weather_preview.clone();
    let mut mood = scene::compose(ComposeInput {
        cfg: &cfg,
        local,
        hour_override: hour,
        live: None,
        season,
        weather_preview: &preview,
    });
    if let Some(from_preview) = flag_value(args, "--blend-from") {
        let t = flag_value(args, "--blend").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.5).clamp(0.0, 1.0);
        let from = scene::compose(ComposeInput {
            cfg: &cfg,
            local,
            hour_override: hour,
            live: None,
            season,
            weather_preview: &from_preview,
        });
        mood = scene::blend_mood(&from, &mood, t);
    }
    let region = halcyon::regions::resolve(&cfg.region_mode, &cfg.weather_city, None, 0.0, 0.0, false);
    let mut d = Diorama::new();
    d.full_detail = !args.iter().any(|a| a == "--simple");
    let (w, h) = flag_value(args, "--size")
        .and_then(|s| {
            let (a, b) = s.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((960, 48));
    let bar = halcyon::layout::Rect::new(0, 0, w as i32, h as i32);
    let t0 = flag_value(args, "--t").and_then(|s| s.parse::<f64>().ok()).unwrap_or(12.0);
    let frames = flag_value(args, "--frames").and_then(|s| s.parse::<i32>().ok()).unwrap_or(1).max(1);
    for i in 0..frames {
        d.render(&cfg, &mood, region.id, t0 + i as f64 / 30.0, w, h, &[], bar);
    }
    render::write_bmp(&PathBuf::from(path), d.pixels(), w, h).map_err(|e| e.to_string())
}

fn headless_ok() -> bool {
    let cfg = AppConfig::fresh();
    cfg.fps >= 15 && cfg.language == "vi" && cfg.update_repo.contains("HalcyonTaskbar")
}
