<h1 align="center">crossbind</h1>

<p align="center">
  <b>让协议版本和服务端不一致的基岩版客户端也能进服。</b>
</p>

<p align="center">
  <a href="https://github.com/Maskviva/CrossBind/actions/workflows/build.yml"><img src="https://github.com/Maskviva/CrossBind/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <a href="https://github.com/Maskviva/CrossBind/releases"><img src="https://img.shields.io/github/v/release/Maskviva/CrossBind?color=334155" alt="Release"></a>
  <a href="https://maskviva.github.io/CrossBind/"><img src="https://img.shields.io/badge/docs-MkDocs-0EA5E9" alt="Docs"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Apache-2.0"></a>
  <img src="https://img.shields.io/badge/Pier-26.60.2-62B47A" alt="Pier 26.60.2">
  <img src="https://img.shields.io/badge/LeviLamina-26.60.12-8B5CF6" alt="LeviLamina 26.60.12">
</p>

crossbind 在字节层拦下每一个数据包，按版本差异逐字段改写，然后放行。服务端本身完全不知道客户端是别的版本。思路和 ViaVersion 一样，只是跑在基岩版上。

它是一个纯 Rust 编写的 [Pier](https://github.com/Redstone-Circuit-Communication/Pier) 模组（通过 Pier `native_detour` 直接接管原生版本协商与入站改写，无需额外的 C++ DLL）。完整说明见 [在线文档](https://maskviva.github.io/CrossBind/) 与 [互通报告](INTEROP.md)。

## 安装

用 [lip](https://lip.futrime.com)：

```bash
lip install [github.com/Maskviva/CrossBind](https://github.com/Maskviva/CrossBind)
```

或者从 [Releases](https://github.com/Maskviva/CrossBind/releases) 下载对应平台压缩包，直接解压到 BDS 的 `mods/` 目录（解压后路径为 `mods/crossbind/manifest.json` 与 `mods/crossbind/crossbind.dll`）。

**前置要求：**

1. 已安装 **LeviLamina 26.60.x**（基线 26.60.12 / 客户端 26.60.7）与 **[Pier](https://github.com/Redstone-Circuit-Communication/Pier) 26.60.2（ABI v3）**。没有 Pier，crossbind 不会被加载。
2. 在 Pier 的 `config.json` 中确保开启 `"native_detour": true`，原生跨版本握手才会生效。
3. 保留 `server.properties` 原有的 `online-mode`、`server-port` 和 `server-udp-ports`，无需为了跨版本关闭正版验证，也不要在服务端和客户端两边同时开启转换。

重启后在日志中看到 `native negotiation + inbound rewrite active (pure-Rust via Pier native_detour)` 即表示原生跨版本直连已就绪；`local transport bridge off` 属于离线跨传输桥功能，并非错误。

## 配置与日志

装上即可直接运行，无需手动配置。首次启动时会自动在 `mods/crossbind/config.json` 生成默认配置文件：

```json
{
  "logging": {
    "enabled": true,
    "dir": "logs/crossbind",
    "cleanup_interval_hours": 2
  }
}
```

- `logging.enabled`：是否写入本地排障日志，默认 `true`，设为 `false` 可关闭。
- `logging.dir`：日志目录（相对路径基于 BDS 根目录），默认输出 `logs/crossbind/crossbind-<UTC时间>.log`。
- `logging.cleanup_interval_hours`：日志轮转与过期清理间隔（单位：小时），默认每 `2` 小时清理一次；填 `0` 关闭自动清理。

遇到跨版本断连、物品/实体异常或附加包问题时，请直接打包上传 `logs/crossbind/` 下对应的最新日志文件，方便定位具体数据包和字段。

### 环境变量（排障与高级选项）

| 变量 | 说明 |
| --- | --- |
| `CROSSBIND_DIAG=1` | 开启注册表与协议细节诊断日志（查看附加包 `add-ons kept` 等）。 |
| `CROSSBIND_TRACE=1` | 逐包记录方向、包 ID、包名、长度与处理结果（转发/改写/丢弃），不打印敏感包体。 |
| `CROSSBIND_TRACE_LIMIT=10000` | 逐包日志总条数上限（默认 `200000`）。 |
| `CROSSBIND_NATIVE_NEGOTIATION=0` | 临时关闭原生版本协商，恢复 BDS 原版握手行为（需重启）。 |
| `CROSSBIND_EXPERIMENTAL` | 不设时 2225 服务端默认放开到 2259；`0` 限制到 2169；`1` 放开全部已实现路线（客户端跨 2193+ 需开启）。 |
| `CROSSBIND_SERVER_VERSION=1.26.70` | 仅客户端构建需要，指定远端服务器版本或协议号。 |
| `CROSSBIND_LOCAL_BRIDGE=1` | 仅离线测试服使用，启用本机 RakNet → NetherNet 回环桥（正式服不要开启）。 |

Windows 停服后也可以直接运行压缩包内的 `crossbind-debug.cmd "BDS目录"` 快速拉起带诊断日志的测试实例。

## 覆盖范围

**能互通的版本**，任意两两组合：

| 协议 | 游戏版本 | 采集构建 |
| ---: | --- | --- |
| 859 | 1.21.120 | 1.21.120.4 |
| 860 | 1.21.124 | 1.21.124.2 |
| 898 | 1.21.130 | 1.21.130.4 |
| 924 | 1.26.0 | 1.26.0.2 |
| 944 | 1.26.10 / 1.26.12 | 1.26.12.2 |
| 975 | 1.26.20 | 1.26.20.5 |
| 1001 | 1.26.30 / 1.26.32 | 1.26.32.2 |
| 2168 | 1.26.40 | 1.26.40.8 |
| 2169 | 1.26.45 | 1.26.45.1 |
| 2193 | 1.26.50 / 1.26.51 | 1.26.51.1 |
| 2225 | 1.26.60 | 1.26.60.6 |
| 2259 | 1.26.70 | 1.26.70.3 |

相邻版本各有一个双向翻译步骤，不相邻的走链式串联——例如 v859 连 v2259 会经过 11 跳转换。各版本具体处理的协议字段明细见 [在线文档](https://maskviva.github.io/CrossBind/)。

**认得但翻译不了的版本**：844 / 827 / 819 / 818 / 800 / 786 / 776 / 766 / 748 / 729。它们只在版本表里登记了名字，用来给出清晰的拒绝提示，没有翻译逻辑。

## 兼容性策略与边界

- **附加包（Add-on）保留**：两端协议均不低于 2168 时，会按本连接动态下发的注册表逐跳保留自定义物品 ID、组件 NBT 与自定义实体；但注册表保留不代表旧版客户端支持新版自定义组件或更高的 `min_engine_version`。
- **缺失项降级替代**：目标版本不存在的原版物品替换为 `minecraft:dirt`（保留数量与栈网络 ID），缺失实体在 `AddActor` 中替换为 `minecraft:bat`，对应刷怪蛋替换为蝙蝠刷怪蛋。
- **不改服务端权威行为**：客户端看到的世界仍由服务端版本生成，crossbind 只改写网络包，不修改存档或注入新物品。
- **无法表达的配方会整条丢弃**：例如高版本独有的配方结构在低版本客户端会被过滤，避免客户端合成界面错乱。
- **传输层独立**：原生直连只处理同传输层跨版本（1.26.60 默认 NetherNet）。若离线测试服需要让 RakNet 老客户端接入 2225 NetherNet 服务端，可使用独立的 [Linux 离线 RakNet 网关](deploy/gateway/README.md)。

## 架构

```text
crates/
  bedrock-protocol    线格式编解码、协议版本表、包 ID 表与静态采集数据表（data/captured/*.tsv）
  bedrock-translator  版本图、逐跳翻译步骤（steps/）与通用转换器（convert/）
  crossbind-mod       Pier 模组本体：数据包拦截、native_detour 协商、配置与文件日志、网关入口
```

`bedrock-translator` 里的两个目录分工是硬的：

- **`steps/`** 只放协议转换逻辑。一个目录一个版本对，目录里按数据包分文件，`mod.rs` 只做注册、不含任何转换。
- **`convert/`** 放被 steps 调用的转换工具（物品、实体、方块、配方、乘客等）。它们不注册任何包，也不认识版本图。

数据表不硬编码在逻辑里。`crates/bedrock-protocol/data/captured/*.tsv` 通过 `include_str!` 编入，代码侧只做解析与索引。

### 作为 Rust 库使用

```rust
use bedrock_translator::{packet_ids::ids, Direction, Outcome, Session};

let mut session = Session::new("1.21.120", 2259).unwrap();
assert_eq!(session.route(Direction::Serverbound).len() - 1, 11);
let body = 859u32.to_be_bytes();
let translated = session.convert(Direction::Serverbound, ids::REQUEST_NETWORK_SETTINGS, &body);
assert_eq!(translated.outcome, Outcome::Rewritten(2259u32.to_be_bytes().to_vec()));
```

每条连接复用一个 `Session`，按收发顺序喂入不含包头的 payload 即可；同版本直接返回 `Outcome::Unchanged`。

## 从源码构建与测试

需要 Rust stable 与 MSVC（Windows x64）；执行打包脚本需要 Python 3.11+。

```bash
cargo build --release -p crossbind-mod                    # 服务端
cargo build --release -p crossbind-mod --features client  # 客户端
```

产物为 `target/release/crossbind.dll`，可配合 `python -X utf8 tools/stage.py server`（或 `client`）校验 Pier ABI v3 布局指纹并生成标准 `crossbind/` 结构的发布包。

`client` feature 只置模组 vtable 中 `mod_flags` 的一位，不增删任何 API，装错平台会在 Pier 握手阶段被明确拒绝。

运行测试与静态检查：

```bash
cargo fmt --all -- --check
cargo test --workspace --features gateway
cargo clippy --workspace --features gateway --all-targets -- -D warnings
```

翻译步骤测试是往返式的：构造一个版本的字节，翻过去再翻回来并比对一致性，专门捕捉「单向看起来对、反向缺字段」的问题。

## 文档与参与开发

- **在线文档**：[https://maskviva.github.io/CrossBind/](https://maskviva.github.io/CrossBind/)（基于 MkDocs Material，本地可运行 `pip install mkdocs-material && mkdocs serve` 预览）。
- **开发者文档**：全部源码架构、逐版本协议变更笔记与新增协议指南见 [docs/devdocs/README.md](docs/devdocs/README.md) 和 [docs/devdocs/ADDING-A-VERSION.md](docs/devdocs/ADDING-A-VERSION.md)。

## 许可

Apache-2.0，见 [LICENSE](LICENSE)。