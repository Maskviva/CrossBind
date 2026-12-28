# crossbind-mod 原生 Detour 与日志配置架构

## 1. 纯 Rust 原生协商与入站改写（`native.rs`）

CrossBind `1.0.0` 移除了旧版 C++ `crossbind-net.dll` 与 Xmake 构建依赖，改为直接通过 Pier ABI v3 的 `levilamina::integrations::native`（需在 `mods/Pier/config.json` 开启 `"native_detour": true`）安装底层钩子。

### 仅需 2 个底层 Hook

1. **`NetworkSystem::onNewIncomingConnection`**（`PRIORITY_HIGH`）：
   - 在调用原函数之前，从 `std::shared_ptr<NetworkPeer>&&` 读取最底层传输层 `NetworkPeer*` 裸指针，并调用 `NetworkIdentifier::getHash` 算出 `conn_id`，写入 `RAW_PEER_TO_CONN` 映射表。
   - 这样可以完全绕开在 Release 构建中被内联的 `BatchedNetworkPeer::BatchedNetworkPeer` 构造函数。
2. **`BatchedNetworkPeer::_receivePacket`**（`PRIORITY_NORMAL`）：
   - 首次收到某 `BatchedNetworkPeer*` 的包时，沿 `NetworkPeer::mPeer`（`std::shared_ptr<NetworkPeer>`，位于对象偏移 `+8` 字节，紧跟 8 字节 vtable 指针）向上遍历最多 8 跳，命中 `RAW_PEER_TO_CONN` 后缓存至 `BATCHED_PEER_TO_CONN`。
   - 对 `RequestNetworkSettings`（193）和 `Login`（1）在 BDS 解码前原地改写大端协议号；对已识别的跨版本连接，直接把后续所有 Serverbound 包交给 `bedrock_translator` 转换：
     - `Outcome::Drop`：直接返回 `DataStatus::NoData`（跳过该包）；
     - `Outcome::Rewritten`：在 `MsvcString` 容量充足时原地覆盖；若新包体更长，则通过动态解析的 `std::string::assign` / `std::string::resize` 安全扩容。
   - 连接关闭时由 Pier `on_connection(ConnectionState::Closed)` 回调调用 `native::forget_connection(conn_id)` 清理两个映射表，防止内存地址复用误关联旧会话。

### MSVC `std::string` ABI 约定

`MsvcString` 按 Windows x64 `/MD` Release（`_ITERATOR_DEBUG_LEVEL == 0`）的 32 字节布局定义：

- 偏移 `0..16`：`union { inline_buf: [u8; 16], heap_ptr: *mut u8 }`（SSO 阈值 `cap <= 15`）
- 偏移 `16..24`：`size: usize`
- 偏移 `24..32`：`cap: usize`

## 2. 零依赖配置与文件日志（`config.rs` / `logfile.rs`）

为保持离线构建与最小依赖，配置解析与文件日志均使用纯 `std` 实现：

- **`config.rs`**：定位 `<BDS根目录>/mods/crossbind/config.json`（以 `std::env::current_exe()` 父目录为 BDS 根目录），首次启动自动写入默认配置（`enabled: true`, `dir: "logs/crossbind"`, `cleanup_interval_hours: 2`）。支持 UTF-8 BOM、未知字段跳过和非法 JSON 安全回退。
- **`logfile.rs`**：写入 `<dir>/crossbind-YYYYMMDD-HHMMSS.log`，通过 `DualLogger` 同步镜像控制台输出、协议诊断与 `native.rs` 钩子日志。
  - 清理与轮转在启动时及写入达到 `cleanup_interval_hours` 时惰性触发，**不创建后台常驻线程**，彻底规避 Pier 关服看门狗超时。
  - `on_disable` 时按逆序释放传输桥 → 原生 detour → Pier 包钩子 → 刷新关闭日志文件。
