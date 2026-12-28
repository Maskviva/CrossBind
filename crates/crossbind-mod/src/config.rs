//! CrossBind 模组配置文件读写模块（零外部依赖，纯 `std` 实现）。
//!
//! 配置文件默认位于 `<BDS根目录>/mods/crossbind/config.json`，首次启动时若不存在会自动生成。
//! 当用户修改配置出现格式错误或缺失字段时，回退到安全的默认值，避免阻塞开服。

use std::fs;
use std::path::{Path, PathBuf};

/// 默认日志目录（相对于 BDS 根目录）。
pub const DEFAULT_LOG_DIR: &str = "logs/crossbind";
/// 默认日志轮转与历史清理间隔（小时）。
pub const DEFAULT_CLEANUP_INTERVAL_HOURS: u64 = 2;

/// CrossBind 模组顶层配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModConfig {
    /// 文件日志与自动清理配置。
    pub logging: LoggingConfig,
}

/// 文件日志配置项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggingConfig {
    /// 是否启用本地文件日志（默认开启，便于用户上传排障）。
    pub enabled: bool,
    /// 日志输出目录；相对路径基于 BDS 根目录解析，默认 `logs/crossbind`。
    pub dir: String,
    /// 日志自动清理与轮转间隔（小时）；默认 `2`，填 `0` 关闭自动清理。
    pub cleanup_interval_hours: u64,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dir: DEFAULT_LOG_DIR.to_string(),
            cleanup_interval_hours: DEFAULT_CLEANUP_INTERVAL_HOURS,
        }
    }
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            logging: LoggingConfig::default(),
        }
    }
}

impl ModConfig {
    /// 将配置序列化为带缩进的标准 JSON 文本。
    pub fn to_json(&self) -> String {
        let escaped_dir = escape_json_string(&self.logging.dir);
        format!(
            concat!(
                "{{\n",
                "  \"logging\": {{\n",
                "    \"enabled\": {},\n",
                "    \"dir\": \"{}\",\n",
                "    \"cleanup_interval_hours\": {}\n",
                "  }}\n",
                "}}\n"
            ),
            self.logging.enabled, escaped_dir, self.logging.cleanup_interval_hours
        )
    }

    /// 根据 BDS 根目录解析实际日志目录路径。
    pub fn resolve_log_dir(&self, bds_root: &Path) -> PathBuf {
        let raw = self.logging.dir.trim();
        let dir = if raw.is_empty() {
            Path::new(DEFAULT_LOG_DIR)
        } else {
            Path::new(raw)
        };
        if dir.is_absolute() {
            dir.to_path_buf()
        } else {
            bds_root.join(dir)
        }
    }

    /// 读取指定路径的配置文件；若文件不存在则自动写入默认配置。
    ///
    /// 返回 `(最终生效配置, 可选告警信息)`，任何 I/O 或格式异常都不会导致模组加载失败。
    pub fn load_or_create(path: &Path) -> (Self, Option<String>) {
        if !path.exists() {
            let cfg = Self::default();
            if let Some(parent) = path.parent() {
                if let Err(err) = fs::create_dir_all(parent) {
                    return (
                        cfg,
                        Some(format!(
                            "cannot create config directory {}: {err}; using defaults",
                            parent.display()
                        )),
                    );
                }
            }
            if let Err(err) = fs::write(path, cfg.to_json()) {
                return (
                    cfg,
                    Some(format!(
                        "cannot write default config {}: {err}; using defaults",
                        path.display()
                    )),
                );
            }
            return (cfg, None);
        }

        let raw = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(err) => {
                return (
                    Self::default(),
                    Some(format!(
                        "cannot read config {}: {err}; using defaults",
                        path.display()
                    )),
                );
            }
        };

        match Self::parse_json(&raw) {
            Ok(cfg) => (cfg, None),
            Err(err) => (
                Self::default(),
                Some(format!(
                    "invalid config {}: {err}; using defaults",
                    path.display()
                )),
            ),
        }
    }

    /// 解析配置文件 JSON（支持 `logging` 嵌套对象，未知字段安全跳过）。
    pub fn parse_json(input: &str) -> Result<Self, String> {
        let mut p = JsonParser::new(input);
        let mut cfg = Self::default();
        p.skip_ws();
        p.expect_byte(b'{')?;
        p.skip_ws();
        if p.peek() == Some(b'}') {
            p.advance();
            p.skip_ws();
            if !p.is_eof() {
                return Err("trailing characters after JSON object".into());
            }
            return Ok(cfg);
        }
        loop {
            p.skip_ws();
            let key = p.parse_string()?;
            p.skip_ws();
            p.expect_byte(b':')?;
            p.skip_ws();
            match key.as_str() {
                "logging" => parse_logging_object(&mut p, &mut cfg.logging)?,
                // 兼容平铺写法，降低手写配置出错概率
                "enabled" => cfg.logging.enabled = p.parse_bool()?,
                "dir" => cfg.logging.dir = p.parse_string()?,
                "cleanup_interval_hours" => cfg.logging.cleanup_interval_hours = p.parse_u64()?,
                _ => p.skip_value()?,
            }
            p.skip_ws();
            match p.peek() {
                Some(b',') => p.advance(),
                Some(b'}') => {
                    p.advance();
                    break;
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", p.pos)),
            }
        }
        p.skip_ws();
        if !p.is_eof() {
            return Err("trailing characters after JSON object".into());
        }
        Ok(cfg)
    }
}

fn parse_logging_object(p: &mut JsonParser<'_>, out: &mut LoggingConfig) -> Result<(), String> {
    p.expect_byte(b'{')?;
    p.skip_ws();
    if p.peek() == Some(b'}') {
        p.advance();
        return Ok(());
    }
    loop {
        p.skip_ws();
        let key = p.parse_string()?;
        p.skip_ws();
        p.expect_byte(b':')?;
        p.skip_ws();
        match key.as_str() {
            "enabled" => out.enabled = p.parse_bool()?,
            "dir" => out.dir = p.parse_string()?,
            "cleanup_interval_hours" => out.cleanup_interval_hours = p.parse_u64()?,
            _ => p.skip_value()?,
        }
        p.skip_ws();
        match p.peek() {
            Some(b',') => p.advance(),
            Some(b'}') => {
                p.advance();
                return Ok(());
            }
            _ => return Err(format!("expected ',' or '}}' in logging at byte {}", p.pos)),
        }
    }
}

fn escape_json_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// 轻量级标准 JSON 递归下降解析器（仅用于读取模组配置，不引入第三方依赖）。
struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        // 兼容带 UTF-8 BOM 的 Windows 记事本保存文件
        let trimmed = input.strip_prefix('\u{feff}').unwrap_or(input);
        Self {
            bytes: trimmed.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), String> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(format!(
                "expected '{}' at byte {}",
                expected as char, self.pos
            )),
        }
    }

    fn parse_bool(&mut self) -> Result<bool, String> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(true)
        } else if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(false)
        } else {
            Err(format!("expected boolean at byte {}", self.pos))
        }
    }

    fn parse_u64(&mut self) -> Result<u64, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(format!(
                "expected non-negative integer at byte {}",
                self.pos
            ));
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("invalid utf8 number: {e}"))?;
        s.parse::<u64>()
            .map_err(|e| format!("invalid integer '{s}': {e}"))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self
                        .peek()
                        .ok_or_else(|| "unterminated escape sequence".to_string())?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        other => {
                            return Err(format!(
                                "unsupported escape '\\{}' at byte {}",
                                other as char, self.pos
                            ))
                        }
                    }
                }
                _ => {
                    // 按完整 UTF-8 字符解码，支持中文路径
                    let start = self.pos - 1;
                    let rest = std::str::from_utf8(&self.bytes[start..])
                        .map_err(|_| format!("invalid utf8 at byte {start}"))?;
                    let ch = rest.chars().next().unwrap();
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
        Err("unterminated JSON string".into())
    }

    fn skip_value(&mut self) -> Result<(), String> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                self.parse_string()?;
                Ok(())
            }
            Some(b'{') => {
                self.advance();
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.advance();
                    return Ok(());
                }
                loop {
                    self.skip_ws();
                    self.parse_string()?;
                    self.skip_ws();
                    self.expect_byte(b':')?;
                    self.skip_value()?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.advance(),
                        Some(b'}') => {
                            self.advance();
                            return Ok(());
                        }
                        _ => return Err(format!("invalid object at byte {}", self.pos)),
                    }
                }
            }
            Some(b'[') => {
                self.advance();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.advance();
                    return Ok(());
                }
                loop {
                    self.skip_value()?;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.advance(),
                        Some(b']') => {
                            self.advance();
                            return Ok(());
                        }
                        _ => return Err(format!("invalid array at byte {}", self.pos)),
                    }
                }
            }
            Some(b't') => {
                self.parse_bool()?;
                Ok(())
            }
            Some(b'f') => {
                self.parse_bool()?;
                Ok(())
            }
            Some(b'n') => {
                if self.bytes[self.pos..].starts_with(b"null") {
                    self.pos += 4;
                    Ok(())
                } else {
                    Err(format!("invalid token at byte {}", self.pos))
                }
            }
            Some(b'-' | b'0'..=b'9') => {
                if self.peek() == Some(b'-') {
                    self.advance();
                }
                while let Some(b) = self.peek() {
                    if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                        self.advance();
                    } else {
                        break;
                    }
                }
                Ok(())
            }
            _ => Err(format!("unexpected JSON value at byte {}", self.pos)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_round_trips() {
        let cfg = ModConfig::default();
        let json = cfg.to_json();
        let parsed = ModConfig::parse_json(&json).unwrap();
        assert_eq!(parsed, cfg);
        assert!(parsed.logging.enabled);
        assert_eq!(parsed.logging.dir, "logs/crossbind");
        assert_eq!(parsed.logging.cleanup_interval_hours, 2);
    }

    #[test]
    fn parses_custom_values_bom_and_unknown_fields() {
        let raw = "\u{feff}{\n  \"extra\": [1, true, null],\n  \"logging\": {\n    \"enabled\": false,\n    \"dir\": \"logs\\\\custom\\\\cb\",\n    \"cleanup_interval_hours\": 6,\n    \"future_flag\": \"ignored\"\n  }\n}";
        let parsed = ModConfig::parse_json(raw).unwrap();
        assert!(!parsed.logging.enabled);
        assert_eq!(parsed.logging.dir, "logs\\custom\\cb");
        assert_eq!(parsed.logging.cleanup_interval_hours, 6);
    }

    #[test]
    fn load_or_create_writes_default_and_recovers_from_invalid_json() {
        let dir = std::env::temp_dir().join(format!("crossbind_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("mods/crossbind/config.json");

        let (created, warn) = ModConfig::load_or_create(&path);
        assert!(warn.is_none());
        assert_eq!(created, ModConfig::default());
        assert!(path.exists());

        fs::write(&path, "{ broken json").unwrap();
        let (fallback, warn) = ModConfig::load_or_create(&path);
        assert!(warn.is_some());
        assert_eq!(fallback, ModConfig::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
