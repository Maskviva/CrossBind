# CrossBind 互通测试

**0.2.3：带附加包的原生 NetherNet 进服 6/6，同端口 RakNet → NetherNet 无包复测 12/12。** 使用 Windows 隔离 BDS 和 Go 协议探针，不是原版游戏客户端实测。历史相邻协议矩阵为 21/22。传输方向仅保留 RakNet → NetherNet，以下反向桥接成绩仅为旧版记录。配置与启动方法见 [README](README.md#raknet-与-nethernet)。

## 原生 NetherNet 直连

### 0.2.3 附加包回归

Windows x64、BDS 1.26.60.6（2225）、LeviLamina 26.60.12、Pier 26.60.2 ABI 3。未声明 `transport`。独立世界使用行为包的数据模块和资源包副本，不加载脚本、业务 Mod 或玩家存档。一个资源包共 8 个分片。对照 `b022-addons04` 和 `b023-addons02` 均用同一套探针。下表按客户端协议列出收到的目录，物品/实体仅计非 `minecraft:` 命名空间。

| 协议 | 0.2.2 自定义物品 / 实体 | 0.2.3 自定义物品 / 实体 | 0.2.3 全部物品 | 自定义方块有对应物品 | 单人 / 并发区块包 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2193 | 0 / 0 | 131 / 37 | 2207 | 9/9 | 207 / 231 |
| 2225（同版） | 131 / 37 | 131 / 37 | 2211 | 9/9 | 233 / 231 |
| 2259 | 0 / 0 | 131 / 37 | 2210 | 9/9 | 211 / 231 |

- 0.2.2 的跨版探针虽能出生，仍因自定义方块缺少对应物品而未通过完整性检查。0.2.3 的 6 次连接均有 118 个带组件数据的附加物品、117 个自定义创造栏条目，物品 ID/名称没有重复，抽查的创造栏和完整背包没有未注册的非零 ID。同版保留方块状态校验值，跨版为 0。
- 6 次均收到 `PlayStatus` 0、3，完成初始化和两次视距往返。三人同时在线重叠 7006 ms，彼此收到其余两人的 `AddPlayer`，宿主收到 3 次初始化。只有同版也存在的未知包 201。未覆盖附加包脚本、实际渲染、最低版本限制或真实账号登录。`StartGame` 前的背包增量过滤另由 Rust 测试覆盖，本次隔离世界没有产生该时序。
- `b023-native01`：无包原生单人和三人并发 6/6，重叠 7002 ms。`b023-settings01`：开启认证时 3/3 收到预期的网络设置，未发送 Login。
- `b023-bridge01`、`b023-legacy01`、`b023-legacy02`：12 个客户端协议分别经同端口回环 RakNet → NetherNet 连接 2225，全部收到 200–223 个区块包、完成初始化和两次视距往返。三批桥接前后 2225 原生连接通过。859、860、898 按预期过滤 337、338 及两次 344，924 过滤两次 344。老版本探针沿用下文的 RakNet 依赖对齐。**本机桥和独立网关仍不支持后端自定义资源包。**
- 重新校验并回放本地 15 个采集会话，20 类包共 80,321 个样本，向其余 11 个版本转换共 883,531 次，目标解码器读完全部包体，未丢包。回放不验证渲染和包之间的引用关系。

在已有隔离实验环境中，准备仅含数据和资源模块的 `target/interop-lab/pier2225/worlds/CrossBindAddonData` 实验世界后，重建探针再运行。此处测试要求同版有非零的附加物品、组件、方块、实体和创造栏条目。附加包和原始会话不随仓库或安装包分发。

```powershell
python -B -X utf8 tools/interop/build.py --gateway 2193 2225 2259
python -B -X utf8 tools/interop/native.py addon-check --addons
python -B -X utf8 tools/interop/native.py vanilla-check
python -B -X utf8 tools/interop/native.py settings-check --online-settings
python -B -X utf8 tools/interop/build.py
python -B -X utf8 tools/interop/build.py --bridge
python -B -X utf8 tools/interop/bridge.py bridge-check default
```

### 0.2.2 原生协商历史对照

CrossBind 0.2.2，Windows x64 BDS 1.26.60.6（2225）+ Pier 26.60.2 ABI 3。测试目标为 **原生 NetherNet → BDS**，同一连接，不使用网关、本机桥、客户端转换或 `live.exe`。配置没有 `transport`，`server-port=32225`、`server-udp-ports=127.0.0.1:32225:32225`。临时停用隔离服的 LeviLamina STUN 补丁，测试后还原，未修改生产环境。

#### 开启认证的版本协商对照

LeviLamina 26.60.14，`online-mode=true`。同一个服务端包，`native14-baseline` 设置 `CROSSBIND_NATIVE_NEGOTIATION=0`，`native14-online` 使用默认配置。每个探针只发送一次 `RequestNetworkSettings`，得到响应就结束，两个批次都没有发送 `Login`。表中长度不含包头。

| 客户端协议 | 关闭适配 | 开启适配 |
| --- | --- | --- |
| 2193（1.26.50 / 1.26.51） | `PlayStatus=1` 客户端过旧 | `NetworkSettings` 10 字节 |
| 2259（1.26.70） | `PlayStatus=2` 服务器过旧 | `NetworkSettings` 11 字节 |
| 2225（1.26.60） | `NetworkSettings` 10 字节 | `NetworkSettings` 10 字节 |

基线通过表示复现了预期拒绝，不是通过登录。`settings` 模式主动中止拨号，结果以 `summary.json` 的 `SentLogin=false` 和期望的状态码或长度为准，不以完整登录判据计分。**没有进行 Xbox 在线账号登录测试。** 如果客户端在发出网络设置请求之前取消加入，组件不会收到该连接的版本号。

#### 隔离离线服进世界

`online-mode=false`。每批先分别连接 2193、2259、2225，再三者同时连接。六次均收到登录成功及出生（`PlayStatus` 0、3），完成初始化、区块接收和两次视距往返。探针上报的改写和丢包计数均为零，只有原生对照已有的未知包 201。三人均解出另外两人的运行时 ID。以下三列数字顺序均为 2193 / 2259 / 2225。

| 批次 | LeviLamina | 单人区块包 | 并发区块包 | 三人重叠在线 |
| --- | --- | --- | --- | ---: |
| `native14-direct` | 26.60.14 | 255 / 255 / 254 | 243 / 243 / 243 | 7007 ms |
| `native12-direct` | 26.60.12 | 255 / 252 / 254 | 254 / 254 / 254 | 7040 ms |

四个批次记录了相同两份 DLL 的 SHA-256。`native-bridge-regression` 另确认 2193、2259 从旧回环 RakNet 桥进入 NetherNet 仍通过；不计入原生结果。未覆盖真实游戏客户端、线上自定义资源包、长期游玩、Docker 或 Wine。

在下文已有实验环境中复现。26.60.14 另需在 `target/interop-lab/ll/26.60.14/` 准备该版服务端的 `LeviLamina.dll`、`manifest.json` 和 `v26.60.6-server.21` 的 `bedrock_runtime_data`。`--gateway` 只用于构建带多人统计的探针，下面的测试不启动网关。

```powershell
python -X utf8 tools/interop/build.py --gateway 2193 2225 2259
python -X utf8 tools/interop/native.py check-before --loader 26.60.14 --baseline --online-settings
python -X utf8 tools/interop/native.py check-online --loader 26.60.14 --online-settings
python -X utf8 tools/interop/native.py check-direct --loader 26.60.14
python -X utf8 tools/interop/native.py check-12
```

## 多人网关

批次 `gateway4`，Windows x64 隔离 BDS 1.26.60.6 + LeviLamina 26.60.12 + Pier 26.60.2 / ABI 3。`online-mode=false`，没有 `transport`，内置单人桥关闭。原生 NetherNet 信令和独立网关 RakNet 入口均为 `127.0.0.1:32225`，另设 `server-udp-ports=32227`。每组同时启动下表两个 RakNet 探针及一个原生 NetherNet 2225 探针，6 组复用同一服务器和网关进程。旧探针仍按后文 `bridge.mod` 对齐 RakNet 库。

| RakNet A | RakNet B | 三人重叠在线（毫秒） | 收到区块包（A / B / 原生） | 三方互见 |
| ---: | ---: | ---: | --- | --- |
| 859 | 2259 | 6483 | 226 / 239 / 239 | 通过 |
| 860 | 2225 | 6506 | 225 / 241 / 241 | 通过 |
| 898 | 2193 | 6511 | 218 / 235 / 235 | 通过 |
| 924 | 2169 | 6458 | 233 / 243 / 239 | 通过 |
| 944 | 2168 | 6532 | 226 / 240 / 239 | 通过 |
| 975 | 1001 | 6520 | 223 / 240 / 235 | 通过 |

18 次连接都完成网络设置、登录、出生、物品表、区块、初始化及两次视距往返。每个探针解出的 `AddPlayer` ID 集合恰好是同组另外两人的运行时 ID。重叠时间取最早确认完成时间减最晚出生时间。仅出现原生基线未知包 201，未出现意外丢包和解码错误。网关拒绝了未声明离线模式、错误后端、空白/公网来源、UDP 配置重叠和重复绑定等配置。BDS 正常退出。只在测试副本中临时禁用 LeviLamina 的 STUN 补丁，测试后还原。

第一次多人测试暴露了单人出生无法覆盖的 `AddPlayer` 乘坐方块字段、低版本缺少的 `LocatorBar` 341、2259 的带参 `Text` 排队标志。修复后重新测试，而非把解码失败计为过滤。测试没有覆盖原版游戏客户端、异版 NetherNet 直连、带资源包的服、公网认证、持续游玩或 Linux Docker + Wine 实际运行。部署细节见 [网关说明](deploy/gateway/README.md)。

复现需先完成后文原探针和 `--bridge` 探针准备，使用新批次名：

```powershell
cargo build -p crossbind-mod --features gateway --release -j 2
python -X utf8 tools/stage.py server
python -X utf8 tools/interop/build.py --gateway 859 860 898 924 944 975 1001 2168 2169 2193 2225 2259
python -X utf8 tools/interop/gateway.py gateway-check
```

## 1.26.60 缺少 `transport` 的回归测试（历史）

批次 `default2`，BDS 1.26.60.6（2225）+ LeviLamina 26.60.12 + Pier 26.60.2 / ABI 3。未设置 `CROSSBIND_EXPERIMENTAL`。在隔离副本中移除 `transport` 整行，保留 `server-port=32225`。启动日志显示 `transport=nethernet (inferred; key absent), server-port=32225`，列出 11 条跨版本转换路线，不再提前退出。没有改写 `server.properties`。

| 配置 | 入口端口 | 原生同版对照（区块包） | 同端口桥接结果 |
| --- | ---: | --- | --- |
| 无 `transport`，无 `CROSSBIND_*` | 32225 | NetherNet 235、239 | 未启动辅助进程 |
| 无 `transport`，只开启本机测试桥 | 32225 | NetherNet 235、235 | RakNet → NetherNet 12/12 |
| 显式 `transport=raknet`，只开启本机测试桥 | 32226 | RakNet 237、239 | NetherNet → RakNet 3/3 |

以上三组均为隔离离线服。15 次桥接与 6 次原生连接都完成了登录、出生、初始化、物品表、区块和两次视距往返，每次各有一个基线未知包 201。三个进程正常退出，临时修改的隔离服 LeviLamina 配置已恢复。与 `shared2` 使用相同的探针和判据，不能把重复测试累加为更多已覆盖协议。

另用 `online-mode=true`、无 `transport` 的回环隔离服启动两次：默认状态不启动桥，显式请求本机桥时也被在线认证保护拦下。两次原生入口和路线均正常初始化，未尝试玩家登录，不能当作在线跨版通过。

### 模板和缺键行为的对照

- `default1` 的 1.26.45.1 缺键时原生 RakNet 探针通过（200 个区块包）。
- `1.26.50` 目录对应的实际构建为 **1.26.51.1**（2193）。模板显式写 NetherNet；移除该行后，独立 BDS 在 29193 上只有 UDP 绑定，没有 TCP 监听。Endstone 隔离副本的 NetherNet 探针未进入网络设置，改用 RakNet 通过（243 个区块包）。显式写回 NetherNet 后，独立 BDS 在同一端口出现 TCP 监听；Endstone 探针能完成网络设置，但登录阶段收到断开原因 40，**未通过**。该对照用于判定传输选择，不计入 2225 的桥接成绩。仅在宿主协议和完整构建号都匹配时应用缺键例外。
- `transport-legacy-2259`：1.26.70.3 的独立 BDS 副本即使保留旧 `transport=raknet`，仍在 127.0.0.1:29259 建立 TCP 信令监听。此项仅检查启动和监听，不计入登录成绩。

## 本机同端口跨传输：Pier 服务端加载 CrossBind（历史）

批次 `shared2`，Windows x64，BDS 1.26.60.6（协议 2225）、LeviLamina 26.60.12、Pier 26.60.2 / ABI 3。每次只设置一个 `server-port`。以 `transport=nethernet` 启动时，两类探针都连接 `127.0.0.1:32225`，且 `server-udp-ports=32225`；改为 `transport=raknet` 并换端口后，两类探针都连接 `127.0.0.1:32226`。后端和前端共用同一个端口号，RakNet 使用 UDP，NetherNet 在 TCP 上进行信令协商，后续 WebRTC 数据端点独立协商。

每组均核对 `configured` 日志、两端地址、协议号、探针实际连接的端口，以及启动前后 `server.properties` 字节一致。方向按客户端到 BDS 记录，每次连接都验证了上下行。跳数只计算游戏协议的相邻转换。

| 前端 → BDS | 共用端口 | 客户端协议 | 对应构建 | 跳数 | 物品表条目 | 区块包 | 宿主过滤的下行包 ID | 结果 |
| --- | ---: | ---: | --- | ---: | ---: | ---: | --- | --- |
| raknet → nethernet | 32225 | 859 | 1.21.120.4 | 10 | 1878 | 237 | 337、338、344 × 2 | 通过 |
| raknet → nethernet | 32225 | 860 | 1.21.124.2 | 9 | 1878 | 237 | 337、338、344 × 2 | 通过 |
| raknet → nethernet | 32225 | 898 | 1.21.130.4 | 8 | 1895 | 237 | 337、338、344 × 2 | 通过 |
| raknet → nethernet | 32225 | 924 | 1.26.0.2 | 7 | 1895 | 235 | 344 × 2 | 通过 |
| raknet → nethernet | 32225 | 944 | 1.26.12.2 | 6 | 1896 | 233 | 无 | 通过 |
| raknet → nethernet | 32225 | 975 | 1.26.20.5 | 5 | 1930 | 235 | 无 | 通过 |
| raknet → nethernet | 32225 | 1001 | 1.26.32.2 | 4 | 1933 | 238 | 无 | 通过 |
| raknet → nethernet | 32225 | 2168 | 1.26.40.8 | 3 | 1976 | 235 | 无 | 通过 |
| raknet → nethernet | 32225 | 2169 | 1.26.45.1 | 2 | 1976 | 235 | 无 | 通过 |
| raknet → nethernet | 32225 | 2193 | 1.26.51.1 | 1 | 2076 | 235 | 无 | 通过 |
| raknet → nethernet | 32225 | 2225 | 1.26.60.6 | 0 | 2080 | 235 | 无 | 通过 |
| raknet → nethernet | 32225 | 2259 | 1.26.70.3 | 1 | 2079 | 235 | 无 | 通过 |
| nethernet → raknet | 32226 | 2193 | 1.26.51.1 | 1 | 2076 | 243 | 无 | 通过 |
| nethernet → raknet | 32226 | 2225 | 1.26.60.6 | 0 | 2080 | 237 | 无 | 通过 |
| nethernet → raknet | 32226 | 2259 | 1.26.70.3 | 1 | 2079 | 235 | 无 | 通过 |

- 每组均完成网络设置、登录、StartGame、出生、初始化，收到非空物品表和区块，并按顺序请求视距 6、7，收到两个精确匹配的响应。宿主每组记录 1 次初始化、3 次视距请求及 3 次响应（含首次协商）。区块数是观测窗口内的 `LevelChunk` 包数，不是唯一坐标数或性能指标。
- 原生同版对照 4/4：在各自所有桥接连接前、后分别验证一次原生入口。NetherNet 收到 235、233 个区块包，RakNet 收到 235、233 个。4 次对照和 15 次桥接各出现 1 个探针未识别的包 **201**，暂不解释其内容。没有新增未知包、意外丢包、解码失败或转发错误。目标版本缺少的 337（VoxelShapes）、338（CameraSpline）、344（SyncWorldClocks）由转换步骤显式过滤。
- 两个隔离服均正常退出，临时修改的隔离服 LeviLamina 配置已按字节还原。这里测试 NetherNet 后端时临时关闭了会触发外部 STUN 超时的 `targeted.netherNetPatch.enable`，不是 Mod 自动改配置。BDS 1.26.60.6 在选择 RakNet 时会提示仅支持 NetherNet；本机探针能连通不代表官方支持或后续版本仍保留 RakNet。
- 端口冲突对照 `shared-conflict`：预占 `127.0.0.1:32226` 的 TCP 监听后启动 RakNet 隔离服。桥接明确报告停用，未改用其他端口；原生 RakNet 仍在同号 UDP 上完成登录、出生、233 个区块包及两次视距往返。
- 早期同端口批次 `shared1` 的 2259 → 2225 在客户端断开时记录了转发异常，保留为未通过。复现记录 `shared-close` 确认正常断开时可能先收到 DTLS `closed` 而非 SCTP 的关闭通知。修正关闭分类后重新跑了整套测试；`failed`、超时、未知错误及带失败原因的组合错误仍判为异常。

### 传输依赖和适用范围

批次 `bridge9` 中，859 至 1001 的 7 个原探针用 `go-raknet v1.14.3-0.20250305181847-6af3e95113d6`，都在首个游戏包前超时。新旧库的连接编号约定不同。桥接复测单独生成 `bridge.mod`，将这 7 个探针的 RakNet 依赖对齐到 `v1.15.2-0.20260705184311-0d1fd09e2cf6`，未更改它们的游戏协议号或替换原探针。新版 NetherNet 探针使用本机回环候选。不能据此推断未经适配的老客户端一定可以建立连接。

本机辅助进程针对协议 2225 的隔离离线服，使用固定测试身份 `CBLab`，不转发客户端凭据。只接受一个本机测试连接，不支持在线身份透传、分屏、多人、自定义资源包或公网。未验证普通玩家完整游戏流程、长期稳定性、所有方块状态或权威背包操作。不要在正式服关闭认证。

## 相邻协议：转换库连接真实 BDS

完整批次 `v4` 先运行全部正向，再运行全部反向。探针通过 `live.exe` 调用同一个 Rust `Session` 处理每条连接的上下行游戏包；这不是把 Pier 装到所有版本上。正向为左侧客户端进右侧服务器，反向相反。除正向 2225 → 2259 使用 NetherNet 外，均使用 RakNet。通过项还要求转换库实际改写至少两个包。

| 协议 | 对应构建 | 正向结果 / 区块包 | 反向结果 / 区块包 |
| --- | --- | --- | --- |
| 859 ↔ 860 | 1.21.120.4 ↔ 1.21.124.2 | 通过 / 207 | 通过 / 207 |
| 860 ↔ 898 | 1.21.124.2 ↔ 1.21.130.4 | 通过 / 221 | 通过 / 205 |
| 898 ↔ 924 | 1.21.130.4 ↔ 1.26.0.2 | 通过 / 211 | 通过 / 219 |
| 924 ↔ 944 | 1.26.0.2 ↔ 1.26.12.2 | **拒绝登录，原因 46** / 0 | 通过 / 209 |
| 944 ↔ 975 | 1.26.12.2 ↔ 1.26.20.5 | 通过 / 221 | 通过 / 225 |
| 975 ↔ 1001 | 1.26.20.5 ↔ 1.26.32.2 | 通过 / 233 | 通过 / 211 |
| 1001 ↔ 2168 | 1.26.32.2 ↔ 1.26.40.8 | 通过 / 233 | 通过 / 233 |
| 2168 ↔ 2169 | 1.26.40.8 ↔ 1.26.45.1 | 通过 / 233 | 通过 / 233 |
| 2169 ↔ 2193 | 1.26.45.1 ↔ 1.26.51.1 | 通过 / 235 | 通过 / 233 |
| 2193 ↔ 2225 | 1.26.51.1 ↔ 1.26.60.6 | 通过 / 309 | 通过 / 233 |
| 2225 ↔ 2259 | 1.26.60.6 ↔ 1.26.70.3 | 通过 / 309 | 通过 / 309 |

- 正向 10/11、反向 11/11。924 → 944 已完成网络设置，随后收到 `Disconnect` 原因 46（`NotAuthenticated`），没有出生或区块。未绕过认证。924 → 2225 使用独立后端测试身份，不是这一失败的修复。
- 对照 12/12：每个 BDS 的同版探针均通过。按「协议：区块包数」记录：859：200，860：219，898：209，924：207，944：229，975：221，1001：233，2168：233，2169：233，2193：233，2225：309，2259：309。完整批次的 24 个服务器进程均正常退出，包括两次 Pier 额外对照。
- 显式过滤规则调整后，批次 `v5` 按相同方向顺序复测：898 → 924 通过（224，过滤 337 一次）；924 → 944 仍为原因 46（0）；944 → 924 通过（229）；924 → 898 通过（200）。两次同版对照均通过，4 个进程正常退出。`v4` 唯一的库侧丢弃也是 898 → 924 的 337。

### Pier 原生端口对照（不计入上述分数）

`v4` 的两次 Pier 同协议 2225 原生直连均通过（238、239 个区块包，各含一个未知包 201）。2193 → 2225 返回 `client outdated`，2259 → 2225 返回 `server outdated`。该批次没有 `crossbind-net.dll`。单靠该版 Pier 原生包钩子无法在玩家创建前接管首次网络协商。0.2.2 的原生 NetherNet 测试结果单独列在上方。客户端 DLL 仅完成构建和 ABI 校验。

## 在已有隔离实验环境中复测

需本地各版本 BDS、采集环境的 Go 模块缓存和 Endstone 环境、实验服访问限制插件、Pier 与 LeviLamina 宿主，以及已按 README 构建的服务端包。实验工具依赖 `bds server/` 和 `target/` 下的本机文件，安装包不附带这些环境。脚本只在实验服副本写入测试配置。每批使用新名称，保持测试端口空闲，按顺序运行：

```powershell
cargo build -p bedrock-translator --example live --release -j 2
python -B -X utf8 tools/interop/build.py
python -B -X utf8 tools/interop/build.py --bridge
python -B -X utf8 tools/interop/run.py adjacent-check forward,reverse
python -B -X utf8 tools/interop/bridge.py missing-key-check native-default,default
python -B -X utf8 tools/interop/bridge.py transport-check nethernet
```

`run.py` 的筛选参数是服务器协议，`bridge.py` 的筛选参数是客户端协议，传输名称指 BDS 后端。隔离服不继承 `CROSSBIND_*`。`native-default` 和 `default` 均移除 2225 副本中的 `transport` 行并检查推断日志、端口及 11 条路线；前者不启动桥接且不接受客户端筛选，后者只设置 `CROSSBIND_LOCAL_BRIDGE=1`。`nethernet` 则测试显式配置。

新批次在 `target/interop-lab/<批次>/<方向或后端>/` 保存结果。返回码 0 为通过，1 为连接或转发检查未通过，2 为环境、缺测或进程异常。相邻测试还包括两次原生 Pier 跨版本直连，失败不会被忽略。只分享汇总数据，不发布原始会话和宿主日志。
