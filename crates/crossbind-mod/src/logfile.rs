//! CrossBind 本地文件日志与定时清理模块（零外部依赖，纯 `std` 实现）。
//!
//! - 默认将日志写入 `<BDS根目录>/logs/crossbind/crossbind-<UTC时间戳>.log`；
//! - 按配置的清理间隔（默认 2 小时）在启动时及写入时惰性触发日志轮转与过期文件清理，
//!   不额外创建后台常驻线程，避免关服时触发 Pier 看门狗超时；
//! - 仅清理 `crossbind-*.log` 命名格式的历史文件，绝不误删目录中的其他文件。

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LOG_PREFIX: &str = "crossbind-";
const LOG_SUFFIX: &str = ".log";

/// 线程安全的文件日志写入器。
pub struct FileLogger {
    state: Mutex<Option<ActiveLog>>,
}

struct ActiveLog {
    dir: PathBuf,
    current_path: PathBuf,
    file: File,
    cleanup_interval: Option<Duration>,
    last_sweep: SystemTime,
}

impl FileLogger {
    /// 创建一个禁用的日志写入器（所有写入均为无操作）。
    pub fn disabled() -> Self {
        Self {
            state: Mutex::new(None),
        }
    }

    /// 初始化文件日志：创建目录、清理过期历史日志并打开新的日志文件。
    ///
    /// 返回 `(FileLogger, 当前日志文件路径)`；若目录或文件创建失败则返回错误信息，
    /// 调用方可降级为仅输出控制台日志。
    pub fn open(dir: PathBuf, cleanup_interval_hours: u64) -> Result<(Self, PathBuf), String> {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create log dir {}: {e}", dir.display()))?;

        let now = SystemTime::now();
        let cleanup_interval = if cleanup_interval_hours == 0 {
            None
        } else {
            Some(Duration::from_secs(
                cleanup_interval_hours.saturating_mul(3600),
            ))
        };

        if let Some(max_age) = cleanup_interval {
            let _ = sweep_expired(&dir, None, now, max_age);
        }

        let (current_path, file) = create_log_file(&dir, now)?;
        let active = ActiveLog {
            dir,
            current_path: current_path.clone(),
            file,
            cleanup_interval,
            last_sweep: now,
        };
        Ok((
            Self {
                state: Mutex::new(Some(active)),
            },
            current_path,
        ))
    }

    /// 写入一行带时间戳和日志级别的记录。
    pub fn write(&self, level: &str, message: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(active) = guard.as_mut() else {
            return;
        };
        let now = SystemTime::now();

        // 达到清理间隔时自动轮转新日志文件并清理过期历史文件
        if let Some(interval) = active.cleanup_interval {
            if now.duration_since(active.last_sweep).unwrap_or_default() >= interval {
                active.last_sweep = now;
                if let Ok((next_path, next_file)) = create_log_file(&active.dir, now) {
                    active.current_path = next_path;
                    active.file = next_file;
                }
                let _ = sweep_expired(&active.dir, Some(&active.current_path), now, interval);
            }
        }

        let line = format!("[{}] [{}] {}\n", format_utc_timestamp(now), level, message);
        let _ = active.file.write_all(line.as_bytes());
    }

    /// 立即刷新并关闭当前日志文件（在 `on_disable` 时调用）。
    pub fn close(&self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut active) = guard.take() {
            let _ = active.file.flush();
        }
    }
}

/// 在目标目录下创建不重名的 `crossbind-YYYYMMDD-HHMMSS.log`。
fn create_log_file(dir: &Path, now: SystemTime) -> Result<(PathBuf, File), String> {
    let stamp = format_filename_timestamp(now);
    for seq in 0u32..1000 {
        let name = if seq == 0 {
            format!("{LOG_PREFIX}{stamp}{LOG_SUFFIX}")
        } else {
            format!("{LOG_PREFIX}{stamp}-{seq}{LOG_SUFFIX}")
        };
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(format!("cannot create log file {}: {err}", path.display())),
        }
    }
    Err(format!(
        "exhausted log filename attempts in {}",
        dir.display()
    ))
}

/// 删除目录中早于 `max_age` 的 `crossbind-*.log` 历史文件，保留当前活动文件与无关文件。
fn sweep_expired(
    dir: &Path,
    keep_path: Option<&Path>,
    now: SystemTime,
    max_age: Duration,
) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if keep_path.is_some_and(|keep| keep == path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with(LOG_PREFIX) || !name.ends_with(LOG_SUFFIX) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if now.duration_since(modified).unwrap_or_default() >= max_age
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// 将 `SystemTime` 格式化为 `YYYY-MM-DD HH:MM:SS.mmm UTC`。
fn format_utc_timestamp(t: SystemTime) -> String {
    let dur = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();
    let (y, m, d, hh, mm, ss) = split_utc(total_secs);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}.{millis:03} UTC")
}

/// 将 `SystemTime` 格式化为文件名时间戳 `YYYYMMDD-HHMMSS`。
fn format_filename_timestamp(t: SystemTime) -> String {
    let total_secs = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (y, m, d, hh, mm, ss) = split_utc(total_secs);
    format!("{y:04}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}")
}

/// Howard Hinnant 的无溢出公历日期转换算法（输入 Unix 秒数，输出 UTC 年月日时分秒）。
fn split_utc(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = y + i64::from(m <= 2);
    (year, m, d, hh, mm, ss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_timestamped_lines_and_sweeps_only_expired_crossbind_logs() {
        let dir = std::env::temp_dir().join(format!("crossbind_log_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let keep_unrelated = dir.join("other.txt");
        let old_log = dir.join("crossbind-20200101-000000.log");
        fs::write(&keep_unrelated, "keep").unwrap();
        fs::write(&old_log, "old").unwrap();

        let (logger, active_path) = FileLogger::open(dir.clone(), 2).unwrap();
        logger.write("INFO", "crossbind enabled");
        logger.write("WARN", "sample warning");
        logger.close();

        let content = fs::read_to_string(&active_path).unwrap();
        assert!(content.contains("[INFO] crossbind enabled"));
        assert!(content.contains("[WARN] sample warning"));
        assert!(keep_unrelated.exists());

        // 验证 0 秒阈值下清理逻辑只移除 crossbind-*.log，保留无关文件与当前活动文件
        let removed = sweep_expired(
            &dir,
            Some(&active_path),
            SystemTime::now() + Duration::from_secs(10),
            Duration::from_secs(1),
        );
        assert_eq!(removed, 1);
        assert!(!old_log.exists());
        assert!(active_path.exists());
        assert!(keep_unrelated.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn utc_epoch_formats_correctly() {
        assert_eq!(
            format_utc_timestamp(UNIX_EPOCH),
            "1970-01-01 00:00:00.000 UTC"
        );
        assert_eq!(format_filename_timestamp(UNIX_EPOCH), "19700101-000000");
    }
}
