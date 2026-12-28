//! CrossBind Pier 模组入口。
//!
//! 遵循 Pier ABI v3 生命周期规范（`on_load` / `on_enable` / `on_disable`）：
//! - `on_load`：读取 `server.properties` 传输层配置与 `mods/crossbind/config.json`；
//! - `on_enable`：初始化本地文件日志（默认位于 `bds/logs/crossbind`，按配置定期清理）、
//!   注册双向协议包钩子与连接生命周期监听，并在服务端 NetherNet 模式下启用纯 Rust 原生协商；
//! - `on_disable`：按逆序释放传输桥、原生 detour 钩子、Pier 包钩子并刷新关闭日志文件。

#![allow(missing_docs)]
#![cfg(windows)]

use std::path::{Path, PathBuf};
#[cfg(not(feature = "client"))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bedrock_translator::{diag, versions, Direction as Way, Outcome};
use levilamina::prelude::*;

#[cfg(not(feature = "client"))]
mod bridge;
mod config;
#[cfg(not(feature = "client"))]
mod frames;
mod logfile;
#[cfg(not(feature = "client"))]
mod native;
mod peers;
#[cfg(not(feature = "client"))]
mod properties;
mod routes;
#[cfg(not(feature = "client"))]
mod transport;

/// 同时输出到 Pier 控制台日志与本地排障日志文件的轻量封装。
#[derive(Clone)]
struct DualLogger {
    console: Logger,
    file: Arc<logfile::FileLogger>,
}

impl DualLogger {
    fn new(console: Logger, file: Arc<logfile::FileLogger>) -> Self {
        Self { console, file }
    }

    fn info(&self, msg: &str) {
        self.console.info(msg);
        self.file.write("INFO", msg);
    }

    fn warn(&self, msg: &str) {
        self.console.warn(msg);
        self.file.write("WARN", msg);
    }
}

/// 定位 BDS 根目录（以当前可执行文件所在目录为准，失败时回退到当前工作目录）。
fn bds_root_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// CrossBind 模组实例，由 Pier 宿主管理其完整生命周期。
struct Crossbind {
    config_path: PathBuf,
    config: config::ModConfig,
    config_warning: Option<String>,
    file_log: Arc<logfile::FileLogger>,
    #[cfg(not(feature = "client"))]
    native: Option<native::Adapter>,
    #[cfg(not(feature = "client"))]
    native_inbound: Arc<AtomicBool>,
    hooks: Vec<PacketHook>,
    #[cfg(not(feature = "client"))]
    transport: Option<properties::Config>,
    #[cfg(not(feature = "client"))]
    bridge: Option<bridge::Bridge>,
}

/// 将 Pier 方向（入站/出站）映射为协议转换方向（Clientbound / Serverbound）。
fn direction(direction: Direction) -> Way {
    match (direction, cfg!(feature = "client")) {
        (Direction::Outbound, false) | (Direction::Inbound, true) => Way::Clientbound,
        _ => Way::Serverbound,
    }
}

impl LeviMod for Crossbind {
    fn on_load(#[allow(unused)] ctx: &ModContext) -> Result<Self> {
        let root = bds_root_dir();
        let config_path = root.join("mods").join("crossbind").join("config.json");
        let (config, config_warning) = config::ModConfig::load_or_create(&config_path);

        Ok(Self {
            config_path,
            config,
            config_warning,
            file_log: Arc::new(logfile::FileLogger::disabled()),
            #[cfg(not(feature = "client"))]
            native: None,
            #[cfg(not(feature = "client"))]
            native_inbound: Arc::new(AtomicBool::new(false)),
            hooks: Vec::new(),
            #[cfg(not(feature = "client"))]
            transport: transport::load(ctx),
            #[cfg(not(feature = "client"))]
            bridge: None,
        })
    }

    fn on_enable(&mut self, ctx: &ModContext) -> Result<()> {
        let console = ctx.logger();
        let root = bds_root_dir();

        // 根据 config.json 初始化本地日志文件（默认开启，写入 bds/logs/crossbind）
        let (file_log, log_status) = if self.config.logging.enabled {
            let log_dir = self.config.resolve_log_dir(&root);
            match logfile::FileLogger::open(log_dir, self.config.logging.cleanup_interval_hours) {
                Ok((fl, path)) => {
                    let cleanup_desc = if self.config.logging.cleanup_interval_hours == 0 {
                        "disabled".to_string()
                    } else {
                        format!("every {}h", self.config.logging.cleanup_interval_hours)
                    };
                    (
                        Arc::new(fl),
                        format!(
                            "file logging enabled: {} (cleanup: {cleanup_desc})",
                            path.display()
                        ),
                    )
                }
                Err(err) => (
                    Arc::new(logfile::FileLogger::disabled()),
                    format!("file logging unavailable ({err}); console only"),
                ),
            }
        } else {
            (
                Arc::new(logfile::FileLogger::disabled()),
                format!("file logging disabled by {}", self.config_path.display()),
            )
        };
        self.file_log = Arc::clone(&file_log);

        let log = DualLogger::new(console, Arc::clone(&file_log));
        if let Some(warn) = &self.config_warning {
            log.warn(warn);
        }
        log.info(&format!(
            "CrossBind v{} starting (config: {})",
            env!("CARGO_PKG_VERSION"),
            self.config_path.display()
        ));
        log.info(&log_status);

        let local = ctx.host().protocol_version()?;
        let server = if cfg!(feature = "client") {
            let configured = std::env::var("CROSSBIND_SERVER_VERSION").unwrap_or_default();
            let Some(remote) = versions::resolve(&configured) else {
                log.warn("set CROSSBIND_SERVER_VERSION to the remote protocol or game version; translation disabled");
                return Ok(());
            };
            remote
        } else {
            local
        };

        let setting = std::env::var_os("CROSSBIND_EXPERIMENTAL");
        let setting = setting.as_ref().map(|v| v.to_string_lossy());
        let registry = match routes::select(local, server, setting.as_deref()) {
            Ok(registry) => registry,
            Err(reason) => {
                log.warn(&format!("{reason}; preserving native handshake"));
                return Ok(());
            }
        };
        if setting.as_deref() == Some("1") {
            log.warn("experimental routes enabled: login and world data are not fully verified");
        }
        log.info(&bedrock_translator::describe_support(&registry));
        #[cfg(not(feature = "client"))]
        let clients = registry.supported_clients();
        if diag::enabled() {
            log.info(&bedrock_translator::describe_set_score_layout());
        }

        let connections = Arc::new(peers::Peers::new(server, local));
        let registry = Arc::new(registry);
        #[cfg(not(feature = "client"))]
        let native_routes = Arc::clone(&registry);
        #[cfg(not(feature = "client"))]
        let inbound_via_native = Arc::clone(&self.native_inbound);
        let map = Arc::clone(&connections);
        let pkt_log = log.clone();

        // 注册 Pier 双向数据包拦截钩子；当纯 Rust 原生入站改写启用时，Serverbound 包由 native 层直接处理
        let packets = ctx.packets().intercept(Directions::Both, move |packet| {
            let Ok(id) = u16::try_from(packet.packet_id()) else {
                return Verdict::Forward;
            };
            let way = direction(packet.direction());
            #[cfg(not(feature = "client"))]
            if way == Way::Serverbound && inbound_via_native.load(Ordering::Acquire) {
                return Verdict::Forward;
            }
            let state = map.get(packet.conn_id());
            let result = {
                let mut peer = state.lock().unwrap_or_else(|e| e.into_inner());
                #[cfg(feature = "client")]
                let result = bedrock_translator::translate(
                    &registry,
                    &mut peer.state,
                    way,
                    id,
                    packet.body(),
                );
                #[cfg(not(feature = "client"))]
                let result = peer.packet(&registry, way, id, packet.body());
                result
            };
            for notice in &result.notices {
                pkt_log.info(notice);
            }
            match result.outcome {
                Outcome::Unchanged => Verdict::Forward,
                Outcome::Rewritten(bytes) => {
                    if bytes.as_slice() != packet.body() {
                        packet.set_body(&bytes);
                    }
                    Verdict::Forward
                }
                Outcome::Drop => Verdict::Drop,
            }
        })?;

        // 连接关闭时同步清理会话状态与 native 层的 NetworkPeer* 缓存，防止指针复用误判
        let lifecycle_map = Arc::clone(&connections);
        let lifecycle =
            ctx.packets()
                .on_connection(move |conn_id, _, #[allow(unused)] state| {
                    lifecycle_map.clear(conn_id);
                    #[cfg(not(feature = "client"))]
                    if state == ConnectionState::Closed {
                        native::forget_connection(conn_id);
                    }
                })?;
        self.hooks = vec![packets, lifecycle];

        #[cfg(not(feature = "client"))]
        if let Some(config) = &self.transport {
            log.info(&format!(
                "native BDS transport: {} on port {}",
                config.network.name(),
                config.port
            ));
            self.native = native::enable(
                ctx,
                config,
                connections,
                native_routes,
                Arc::clone(&file_log),
            );
            let handles_inbound = self
                .native
                .as_ref()
                .is_some_and(native::Adapter::handles_inbound);
            self.native_inbound
                .store(handles_inbound, Ordering::Release);
            self.bridge = bridge::enable(ctx, config, server, clients);
        }

        log.info("crossbind enabled");
        Ok(())
    }

    fn on_disable(&mut self, ctx: &ModContext) -> Result<()> {
        #[cfg(not(feature = "client"))]
        {
            self.native_inbound.store(false, Ordering::Release);
            drop(self.bridge.take());
            drop(self.native.take());
        }
        self.hooks.clear();
        let msg = "crossbind disabled";
        ctx.logger().info(msg);
        self.file_log.write("INFO", msg);
        self.file_log.close();
        Ok(())
    }
}

levilamina::register_mod!(Crossbind);
