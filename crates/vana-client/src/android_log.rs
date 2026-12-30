//! One logger on Android: logcat and an optional client log file. `env_logger::init` must not run after
//! another logger is already installed.

use android_log_sys::{__android_log_write, LogPriority, c_int};
use anyhow::Context;
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::collections::VecDeque;
use std::ffi::CString;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

struct Tee {
    file: Option<Mutex<std::fs::File>>,
}

/// Thor, and wgpu/naga warnings, for Config → Export diagnostics. Not the whole logcat.
static RING: Mutex<VecDeque<(u64, String)>> = Mutex::new(VecDeque::new());
const RING_CAP: usize = 300;

fn note_ring(record: &Record<'_>, line: &str) {
    let t = record.target();
    let thor = t.contains("thor");
    let gpu = (t.starts_with("wgpu") || t.starts_with("naga")) && record.level() <= Level::Warn;
    if !thor && !gpu {
        return;
    }
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let mut q = RING.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= RING_CAP {
        q.pop_front();
    }
    q.push_back((ms, line.to_string()));
}

/// Newest last, each line `millis\ttext`, for the diagnostics file.
pub fn recent_lines() -> Vec<String> {
    RING.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(ms, line)| format!("{ms}\t{line}")).collect()
}

fn priority(level: Level) -> LogPriority {
    match level {
        Level::Error => LogPriority::ERROR,
        Level::Warn => LogPriority::WARN,
        Level::Info => LogPriority::INFO,
        Level::Debug => LogPriority::DEBUG,
        Level::Trace => LogPriority::VERBOSE,
    }
}

impl Log for Tee {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        let target = metadata.target();
        if (target.starts_with("wgpu") || target.starts_with("naga")) && metadata.level() > Level::Warn {
            return false;
        }
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "[{}] {}:{} {}",
            record.level(),
            record.module_path().unwrap_or("?"),
            record.line().unwrap_or(0),
            record.args()
        );
        note_ring(record, &line);
        if let (Ok(tag), Ok(msg)) = (CString::new("vana_client"), CString::new(line.clone())) {
            // SAFETY: tag and msg are NUL-terminated; no format string.
            unsafe {
                __android_log_write(priority(record.level()) as c_int, tag.as_ptr(), msg.as_ptr());
            }
        }
        if let Some(f) = &self.file {
            let _ = writeln!(f.lock().unwrap(), "{line}");
        }
    }

    fn flush(&self) {
        if let Some(f) = &self.file {
            let _ = f.lock().unwrap().flush();
        }
    }
}

fn open_log(client: bool) -> anyhow::Result<Option<Mutex<std::fs::File>>> {
    if !client {
        return Ok(None);
    }
    let path: PathBuf = crate::config::log_path();
    path.parent().map_or(Ok(()), std::fs::create_dir_all).context("creating the log directory")?;
    let _ = std::fs::rename(&path, path.with_extension("prev.log"));
    Ok(Some(Mutex::new(std::fs::File::create(&path).with_context(|| format!("creating {}", path.display()))?)))
}

/// Installs the process logger before any other logging init (`entry()` only).
pub fn init(client: bool) -> anyhow::Result<()> {
    log::set_boxed_logger(Box::new(Tee { file: open_log(client)? }))
        .map_err(|_| anyhow::anyhow!("logger already set"))?;
    // vana-thor: Info, not upstream's Debug. Debug was ~110 lines/s in play (a per-frame line) and up to 137k/s of
    // naga/wgpu shader logging, all of it paid by logd on the device. FFXI_LOG=debug turns it back on.
    let level = match std::env::var("FFXI_LOG").ok().as_deref() {
        Some("debug") => LevelFilter::Debug,
        Some("trace") => LevelFilter::Trace,
        _ => LevelFilter::Info,
    };
    log::set_max_level(level);
    Ok(())
}
