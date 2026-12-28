# CrossBind

> 完整在线文档（安装方式、配置说明、注意事项与各版本协议字段处理明细）基于 MkDocs Material，源码位于 `mkdocs.yml` 与 `docs/`（推送后通过 GitHub Pages 自动构建发布，本地可运行 `mkdocs serve` 预览）。

CrossBind 是一个 Rust 编写的基岩版协议转换器，提供独立的转换库和 [Pier](https://github.com/Redstone-Circuit-Communication/Pier/releases/tag/v26.60.2) 模组入口。Rust 转换库只处理游戏包；可选传输桥只接受 RakNet 客户端，后端固定为 NetherNet。游戏包仍按两个方向转换。

**当前状态：** 12 个协议之间都有双向路径。0.2.3 在带附加包的 2225 隔离服上验证了 2193、2225 和 2259 的原生 NetherNet 进服与三人互见，另在无自定义资源包的隔离服验证了 12/12 个 RakNet 客户端协议到 2225 NetherNet 的同端口桥接。此前相邻版本探针旧端进新服 10/11、新端进旧服 11/11，924 → 944 登录被拒绝。详见[互通报告](INTEROP.md)。测试使用真实 BDS 和 Go 协议探针，不能据此认定 Windows 原版客户端能完整游玩。

## 1.26.60 原生 NetherNet 直连

**CrossBind 1.0.0** 在 BDS 1.26.60.6（2225）、Pier 26.60.2 / ABI 3、LeviLamina 26.60.12 或 26.60.14 上，采用纯 Rust 实现（通过 Pier `native_detour`，无需 C++ `crossbind-net.dll`），支持跨版本客户端直连。同版 2225 不改写，其他协议仍按 BDS 原有方式处理。原生直连和下面的离线 RakNet 网关是两个独立功能。

1. 停服并备份旧目录。把 `crossbind-nethernet-1.0.0-windows-x64.zip` 或完整服务端包的内容解压到 `mods/crossbind/`，确保 `manifest.json` 和 `crossbind.dll` 同层，并在 Pier 的 `config.json` 中开启 `"native_detour": true`。Docker + Wine 仍用 Windows x64 模组，装在容器挂载的 BDS 目录里。客户端无需安装 Mod。
2. 保留服务器原有的 `online-mode`、`server-port` 和 `server-udp-ports`，无需补写缺失的 `transport`。不要为此关闭认证、启动网关或设置 `CROSSBIND_LOCAL_BRIDGE`。这里不额外绑定端口，NetherNet 的信令与数据端口号可以相同。
3. 重启后应看到 `native negotiation + inbound rewrite active (pure-Rust via Pier native_detour)`。`local transport bridge off` 属于另一个功能，不是错误。若显示 `native negotiation off`，按同一行原因检查 DLL、BDS 与加载器版本，或检查是否禁用了转换。
4. 连接时依次查找 `RequestNetworkSettings version translated`、`Login version translated` 和 `StartGame translated`。服务端的 `outbound ItemRegistry` 和 `outbound AvailableActorIdentifiers` 表示正在发包，不代表对方收到了。`received RequestChunkRadius` 和 `received SetLocalPlayerAsInitialized` 才是客户端发回的请求和初始化确认。若只有启动日志，不能确定请求到达了这个实例，也不能排除客户端在连接前做了版本检查。

原生协商与入站包改写现已完全内置于纯 Rust 的 `crossbind.dll` 中（通过 Pier `native_detour` 实现），无需额外编译或部署 `crossbind-net.dll`。它不代替原生认证，不改写身份数据，不建立第二条连接。网络设置回包和后续游戏包仍由 Pier ABI 3 交给 Rust 转换。仅测试过主客户端，不支持分屏。详见[直连对照](INTEROP.md#原生-nethernet-直连)：在线模式只测到网络设置，离线模式测到多人进世界。未完成原版客户端、完整在线登录或 Docker + Wine 实测。

**附加包排错：** `CROSSBIND_DIAG=1` 下查看 `item registry` 和 `actor registry` 的 `add-ons kept`。若同版有自定义物品或实体，跨版不应全部消失。注册表保留不等于内容兼容：另查包的 `min_engine_version`、自定义组件与客户端内容日志。不要仅为跨版降低原包的最低版本。

## Linux Docker + Wine 离线 RakNet 网关

1.26.60 离线测试服（2225）可以保留原生 NetherNet，另用 [Linux amd64 网关](deploy/gateway/README.md) 接收 RakNet。它与 `minecraft-creative` 共用网络空间并只读挂载同一份 `server.properties`，不要在 Wine 内开启旧单人桥。`local transport bridge off` 是预期日志。原生同版玩家仍由 BDS 接收。

两类玩家填同一个 `server-port`。若 `server-udp-ports` 的本地或公开范围也包含该号，网关拒绝启动，需先为 NetherNet 数据保留不冲突的 UDP 端点。只允许显式指定的可信 IPv4 私网，后端使用 `CB…` 离线别名，不保留原玩家身份，不支持公网、在线服、分屏或资源包。此网关本身不处理 NetherNet 客户端的登录。

[多人实测](INTEROP.md#多人网关) 在 Windows 隔离服完成：6 组各两个 RakNet 协议探针加一个原生 NetherNet 探针，18 次连接均通过，三方都能识别另外两个玩家的运行时 ID。交叉编译了 Linux 版本；不是 Docker + Wine 或原版客户端实测。

## 日志与配置

首次启动时，CrossBind 会在 `mods/crossbind/config.json` 自动生成默认配置：

```json
{
  "logging": {
    "enabled": true,
    "dir": "logs/crossbind",
    "cleanup_interval_hours": 2
  }
}
```

- `logging.enabled`：是否记录本地排障日志，默认 `true`（可改为 `false` 关闭）。
- `logging.dir`：日志输出目录，相对路径基于 BDS 根目录解析，默认写入 `logs/crossbind/crossbind-<UTC时间>.log`。
- `logging.cleanup_interval_hours`：日志轮转与历史清理间隔（小时），默认每 `2` 小时清理一次过期日志；填 `0` 关闭自动清理。
- 反馈跨版本断连或协议异常时，请直接上传 `logs/crossbind/` 中对应的最新日志文件。

## 三个包

| 包 | 职责 |
| --- | --- |
| [bedrock-protocol](crates/bedrock-protocol) | 协议号、版本别名、包 ID、编解码、静态物品表、默认方块状态和实体名称。无外部依赖，不做版本转换。 |
| [bedrock-translator](crates/bedrock-translator) | 版本选择、逐跳转换、连接状态和替换策略。`steps/` 注册版本对，`convert/` 实现共享转换。只依赖协议包。 |
| [crossbind-mod](crates/crossbind-mod) | 注册 Pier Mod、判断收发方向、按连接保存状态、替换或丢弃包体。服务端加载时读取传输配置，禁用时回收桥接进程和钩子。 |

## 作为库使用

```rust
use bedrock_translator::{packet_ids::ids, Direction, Outcome, Session};

let mut session = Session::new("1.21.120", 2259).unwrap();
assert_eq!(session.route(Direction::Serverbound).len() - 1, 11);
let body = 859u32.to_be_bytes();
let translated = session.convert(Direction::Serverbound, ids::REQUEST_NETWORK_SETTINGS, &body);
assert_eq!(translated.outcome, Outcome::Rewritten(2259u32.to_be_bytes().to_vec()));
```

`Session::new(客户端版本, 服务端版本)` 接受协议数字、数字字符串、登记的游戏版本或采集过的完整构建号。不会拿最近的版本猜测。`VersionError::Unknown` 表示版本未登记，`NoPath` 表示版本已知但缺少转换路径。同协议直接返回 `Unchanged`。

一条连接复用一个 `Session`，按收到的顺序传入两个方向的包，尤其不要跳过 `ItemRegistry`、`AvailableActorIdentifiers` 和 `CreativeContent`。`Serverbound` 指客户端到服务端，`Clientbound` 指服务端到客户端。输入为包 ID 和不含包头的 payload；`Unchanged` 使用原包，`Rewritten` 使用新包体，`Drop` 不转发。`notices` 提供诊断。`filtered=true` 仅表示由步骤中显式注册的过滤规则丢弃，不包含编解码失败。已注册的转换失败时停止后续转换；没有处理器的包通常原样通过。

## 版本顺序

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

[版本表](crates/bedrock-protocol/src/catalog.rs) 决定相邻顺序。上行从客户端走向服务端，下行反向走；例如 859 到 2259 必须走 11 跳。任一相邻步骤缺失即中断，不走捷径。更老的已登记协议（如 844）仅可识别，没有跨版本路径。

## 物品、实体与世界

- 每一跳用源 ID 查名称，再用目标名称查 ID。服务端端点使用本连接收到的动态注册表。两端协议均不低于 2168 且存在附加物品时，中间版本和客户端使用该连接逐跳生成的目录，优先保留附加物品 ID 和组件 NBT，冲突的原版物品分配空闲 ID。配方、物品栏和反向请求共用此映射。其余路径仍按静态原版目录转换。
- 目标没有的普通物品改为 `minecraft:dirt`，清理原物品附加值和用户数据，写入泥土默认方块状态，保留数量和栈网络 ID。处理物品栏、装备、掉落物、交易及 `PlayerAuthInput` 内嵌交互。放置时分别处理手持物和被点击的方块。
- 两端协议均不低于 2168 时，保留本连接实体表中登记的自定义实体。目标没有的实体在 `AddActor` 中改为 `minecraft:bat`，保留实体实例 ID。源实体存在、目标实体缺失的生成蛋改成蝙蝠生成蛋。创造栏使用服务器实际下发的索引；替代项改取对应的泥土或蝙蝠蛋。未收到有效目录或没有可用替代索引时拒绝请求。
- 配方输入、输出及药水条目按版本表改写，无法表示的配方会被过滤。旧版熔炉条目在 975 起没有原位置。`UpdateBlock` 能转换已采集的默认状态；没有证据的非默认状态不猜测。
- 跨过 2193 ↔ 2225 或 2225 ↔ 2259 时不沿用源服的方块状态校验值。同协议直连不修改。仅对已完成原生跨版协商的连接，过滤 `ResourcePackStack` 之后、`StartGame` 与物品表之前的 `InventorySlot` 和 `InventoryTransaction` 下行增量，等待后续完整背包同步。
- 这里只改写通信内容。不会给 BDS 注入新物品、改写存档或直接修改玩家权威背包。服务端仍可拒绝交易。区块外层、子区块高度图能解码，不代表内部所有方块调色板、实体行为、资源包和非默认世界设置都兼容。

## Mod 构建与配置

Windows x64、Rust stable、MSVC、Python 3.11+。服务端打包还需要 Xmake、clang-cl（本地使用 LLVM 21.1.8）编译 `crossbind-net.dll`，以及 Go 1.25.5+ 构建 [本机传输桥](tools/transport)；已打包版本不需要安装 Go。只支持 **Pier 26.60.2 / ABI 3**（`pier-rs` 和 `pier-sys-rs` 3.0.0，`pier_main_v3`，布局 `0x6EDEE61B`）。宿主基线为 BDS 1.26.60.6 + LeviLamina 26.60.12，或客户端 1.26.60.05 + LeviLamina 26.60.7。Endstone 不是 Pier 加载器，协议覆盖也不等于支持把 DLL 装在每一版游戏中。

```powershell
cargo build --release -p crossbind-mod -j 2
python -X utf8 tools/stage.py server
cargo build --release -p crossbind-mod --features client -j 2
python -X utf8 tools/stage.py client
```

每次构建后立即打包。脚本检查入口、ABI、布局指纹及平台标志，并生成 `target/crossbind-dist/crossbind-{server,client}-windows-x64.zip`。服务端同时生成不含离线桥 EXE 的 `crossbind-nethernet-<版本>-windows-x64.zip`。两端均将对应 Pier 放在 `mods/Pier/`，解压对应 CrossBind 到 `mods/crossbind/`，清理旧安装以免重复加载。只在一端运行转换。

**1.26.60 服务端（2225）不需要补写 `transport` 或设置实验开关。** 默认注册已测到 2259 的 11 条跨版本转换路线。`available translation routes` 表示游戏包转换器就绪，不代表原生握手能接受异版客户端。请单独核对 `native negotiation active` 和实际客户端协议。旧包的 `no active cross-version route` 警告来自旧的路线限制，修改 `transport` 不会解除该限制。

在启动宿主的进程环境中设置：

| 变量 | 含义 |
| --- | --- |
| `CROSSBIND_EXPERIMENTAL` | 不设置：2225 服务端注册到 2259，其他宿主和客户端仅到 2169。`0`：强制限制到 2169，2225 不启用转换。`1`：允许全部已实现路线，客户端跨 2193 及以上仍需此选项。离线 `Session` 不受影响。 |
| `CROSSBIND_SERVER_VERSION=1.26.70` | 仅客户端构建需要，指定远端游戏版本或协议；不设置或不识别时不启用转换。服务端构建从宿主读取本机协议。 |
| `CROSSBIND_NATIVE_NEGOTIATION=0` | 关闭原生版本协商，恢复 BDS 原版行为。默认在上述宿主启用；修改后需完整重启。 |
| `CROSSBIND_LOCAL_BRIDGE=1` | 仅服务端，启用本机同端口桥接。端口只取自 `server.properties`，不设置此开关则不启动辅助进程。 |
| `CROSSBIND_DIAG=1` | 开启注册表等诊断。 |
| `CROSSBIND_TRACE=1` | 在 Pier 模组日志中记录包方向、ID、包名、长度、转发/改写/丢弃。不打印包体或断开文本；其他 BDS 日志仍需脱敏。 |
| `CROSSBIND_TRACE_LIMIT=10000` | 逐包记录上限，整个进程的连接共用。默认 200000，设为 0 会回退到默认值；关闭请取消 `CROSSBIND_TRACE`。 |

Windows CMD 可在停服后运行 `crossbind-debug.cmd "BDS 目录"`，或将[调试脚本](tools/crossbind-debug.cmd)复制到 `bedrock_server_mod.exe` 旁运行。服务端压缩包内也附有该脚本。只影响本次启动，不修改 `server.properties`。手动设置请用 `set "CROSSBIND_TRACE=1"`，等号前不要加空格。启动后 `SetScore/SetScoreboardIdentity` 表示诊断已开，连接时找 `[crossbind] trace` 和 `id=11`。原生协商会单独记录 `RequestNetworkSettings` 和 `Login`，不一定输出 `trace 0`。不要同时启动同一目录的两个服务端。

## RakNet 与 NetherNet

以下只讨论 **RakNet → NetherNet** 单人回环桥，不是原生 NetherNet 直连的配置。0.2.3 起没有反向传输桥。

**两种传输填写同一个地址和端口。** 服务端 Mod 在 `on_load` 读取 BDS 可执行文件同目录下的 `server.properties`，以 `transport` 选择后端，`server-port` 同时作为原生入口和桥接入口的端口号。Mod 不改写配置。修改端口或传输后重启服务器，使 BDS 和 Mod 使用同一份配置。客户端构建不读该文件，也不包含辅助程序。

```ini
server-port=19132
transport=nethernet
```

| `transport` | BDS 原生入口 | 同端口本机桥接入口 | 已测试的前端游戏协议 |
| --- | --- | --- | --- |
| `nethernet` | NetherNet（TCP 信令） | RakNet（UDP） | 表中 859 至 2259 的 12 个协议 |
| `raknet` | 交由原生 BDS 处理 | 不启动 | 不适用 |

以这份配置为例，两类探针都填 `127.0.0.1:19132`。把 `server-port` 改为 `32225` 后，两类探针都改填 `127.0.0.1:32225`。同端口指**用户填写的入口端口号相同**，不是让两个程序同时读取同一个 UDP 套接字。NetherNet 的 WebRTC 数据连接仍需协商 UDP 端点，不能由此推断只需要一条防火墙规则。`server-portv6`、`server-udp-ports` 不会替代 `server-port` 作为桥接入口。桥接只监听 IPv4 回环地址，要求 BDS 原生入口也可从 `127.0.0.1` 访问。如果对应的 TCP 或 UDP 监听已被占用，Mod 报错并停用桥接，不会换端口或强占原监听。

缺少 `transport` 时，1.26.50（2193）之前按 RakNet 推断，从 1.26.50 起按 NetherNet 推断。例如 1.26.60 只写 `server-port=32225`，应看到 `transport=nethernet (inferred; key absent), server-port=32225`。**例外**：当宿主明确报告 1.26.51.1 且协议为 2193 时，实测缺键会回退到 RakNet。这个构建要使用 NetherNet，需保留模板的 `transport=nethernet`。不把这个现象推广到整个 2193 协议。

有效的显式配置标记为 `configured`。1.26.60.6 若显式选择 RakNet，CrossBind 不在该后端建立传输桥；协议大于 2225 时按 NetherNet 处理遗留的 `transport=raknet`，日志标记 `required`。

缺少 `server-port` 时取 19132。无法读取文件、重复的关键项、空的 `transport=` 或非法值不等于缺少配置键，会禁用桥接并保留原生传输。`online-mode` 未声明时按开启处理。

**跨传输回环桥仅限已有的隔离离线测试服。** 后端必须是协议 2225 的 NetherNet 且原配置为 `online-mode=false`。不要为了测试关闭正式服认证。只在同一台受信任的电脑上测试，确保 BDS 自身的监听也已隔离。服务端包中的 `crossbind-transport.exe` 与 `crossbind.dll` 放在同一目录，在启动测试服的 PowerShell 中设置：

```powershell
$env:CROSSBIND_LOCAL_BRIDGE = '1'
.\bedrock_server_mod.exe
```

核对日志里的传输类型和端口。仅当看到 `local test bridge ready` 才表示桥接已启动，箭头两侧的端口必须一致。旧变量 `CROSSBIND_LOCAL_BRIDGE_PORT` 已废弃，既不能覆盖端口，也不能单独启动桥接。升级时请同时替换 `crossbind.dll` 和 `crossbind-transport.exe`。清除 `CROSSBIND_LOCAL_BRIDGE` 后重启即可停用。

两种传输不能直接互发。辅助进程分别完成两端握手，复用 BDS 的开局数据，Rust `Session` 按方向逐跳转换游戏包。后端使用独立的固定测试身份 `CBLab`，不转交客户端登录凭据。仅支持一个本机测试连接，不支持在线身份透传、分屏、多人、自定义资源包或公网接入。单靠 Pier 26.60.2 的游戏包钩子不能接管最初的协议协商。原生 NetherNet 直连需要上面的 `crossbind-net.dll`，不需要这个辅助进程。

## 构建 Linux amd64 网关

Windows 主机安装 Zig、`cargo-zigbuild` 以及 Rust 的 `x86_64-unknown-linux-gnu` 目标后执行。网关包独立于 Windows Mod 压缩包，内含 Dockerfile、Compose 覆盖文件、说明和校验值。

```powershell
cargo zigbuild -p crossbind-mod --features gateway --bin crossbind-gateway --target x86_64-unknown-linux-gnu.2.31 --release -j 2
python -X utf8 tools/stage_gateway.py --build-transport
```

## 测试与数据复验

```powershell
cargo fmt --all -- --check
cargo test --workspace --features gateway -j 2
cargo test -p crossbind-mod --features client -j 2
go -C tools/transport test -mod=readonly ./...
go -C tools/transport vet -mod=readonly ./...
cargo clippy --workspace --features gateway --all-targets -j 2 -- -D warnings
cargo clippy -p crossbind-mod --features client --all-targets -j 2 -- -D warnings
```

日常构建和测试只需仓库中的 [静态表](crates/bedrock-protocol/data/captured)。旧 `item_registry_v*.tsv` 不参与构建。以下命令仅供持有本地采集档案、Python 3.11+ 和各版本 Go 模块缓存的开发环境使用：

```powershell
python -X utf8 tools/export_protocol.py
$paths = 859,860,898,924,944,975,1001,2168,2169,2193,2225 | ForEach-Object { "$_=target/capture-lab/go$_" }
python -X utf8 tools/replay/verify.py @paths '2259=target/capture-lab/probe'
```

导出工具核对 `bds server/analysis/data/sessions.tsv` 中的包文件 SHA-256、正常退出、丢弃计数和表行数，要求同协议重复采集的表一致。回放工具另读 `history.tsv`，按 SHA-256 选样本；先为上行会话加载目标服务器的目录，再用相应版本的 [gophertunnel](https://github.com/Sandertv/gophertunnel) 解码转换结果，要求包体恰好读完。参数中的目录指向已经准备好 `go.mod` 和 `go.sum` 的本地模块；解码器会核对协议号。

本轮 13 个会话加 2 个历史会话，筛得 20 类包共 80,321 个样本，每个样本回放到其他 11 个协议，共 883,531 次转换。该数字不是独立采集包数。大部分版本只有进服基线；丰富交互主要来自 2193 和历史会话。原始会话包含本地身份信息，不随仓库分发。参考实现：[VersionGate](https://github.com/xiaolojk/VersionGate)、[endweave](https://github.com/EndstoneMC/endweave)。

## 许可

Apache-2.0，见 [LICENSE](LICENSE)。
