# 安装方式

## 前置依赖

在安装 CrossBind `1.0.0` 前，请确保服务端已正确安装以下组件：

- Minecraft Bedrock Dedicated Server `1.26.60.6`（协议 `2225`）
- LeviLamina `26.60.12` 或 `26.60.14`
- Pier `26.60.2`（ABI v3）

!!! warning "关键步骤：必须在 Pier 中开启 `native_detour`"
    打开 `mods/Pier/config.json`，确保配置中包含：

    ```json
    {
      "native_detour": true
    }
    ```

    若未开启，CrossBind 将无法安装底层的 `NetworkSystem::onNewIncomingConnection` 与 `BatchedNetworkPeer::_receivePacket` 钩子，跨版本客户端会在握手阶段被 BDS 直接拒连。

## 方式一：从 Release 安装（推荐）

1. 停服并备份旧版 `mods/crossbind/` 目录。
2. 从 GitHub Releases 下载 `crossbind-nethernet-1.0.0-windows-x64.zip`（或完整服务端包），解压至 `mods/crossbind/`。
3. 确认 `mods/crossbind/` 内 `manifest.json` 与 `crossbind.dll` 位于同一层级。
   - 如果是从旧版本升级，请删除残留的 `crossbind-net.dll`。
4. 启动服务端，控制台出现以下两行即表示生效：

```text
[crossbind] CrossBind v1.0.0 starting (config: ...\mods\crossbind\config.json)
[crossbind] native negotiation + inbound rewrite active (pure-Rust via Pier native_detour): NetherNet ... -> 2225; BDS handles authentication
```

## 方式二：从源码构建

CrossBind `1.0.0` 为纯 Rust 实现，仅需标准 MSVC Rust 工具链（`x86_64-pc-windows-msvc`），不再需要 Xmake 或 LLVM：

```bash
cargo test --workspace
cargo build --release -p crossbind-mod
```

编译完成后，将 `target/release/crossbind.dll` 与仓库根目录的 `manifest.json` 一同复制到 `mods/crossbind/` 即可。

## 本地预览文档

如需在本地实时预览本站 MkDocs 文档：

```bash
pip install mkdocs-material
mkdocs serve
```
