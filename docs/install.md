# 安装方式

## 前置依赖

在安装 CrossBind `1.0.2` 前，请确保服务端已正确安装以下组件：

- lip 前往[levimc文档](https://levimc.org/zh-Hans/tutorials/server/first-server/)安装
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

## 方式一：用 lip 安装（推荐）

在服务器的根目录下执行

```powershell
lip install github.com/Maskviva/CrossBind@v1.0.2
```

如果需要安装其他请版本使用

```powershell
lip install github.com/Maskviva/CrossBind@<版本号>
```

## 方式二：从 Release 安装

1. 停服并备份旧版 `mods/crossbind/` 目录。
2. 从 GitHub Releases 下载 `crossbind-server-windows-x64.zip`，将压缩包中的 `crossbind` 文件夹解压至 `mods/`。
3. 确认 `mods/crossbind/` 内 `manifest.json` 的版本一致。
4. 启动服务端，控制台出现以下两行即表示生效：

```text
[crossbind] CrossBind v1.0.2 starting (config: ...\mods\crossbind\config.json)
[crossbind] native negotiation + inbound rewrite active (pure-Rust via Pier native_detour): NetherNet ... -> 2225; BDS handles authentication
```

## 方式三：从源码构建安装

CrossBind `1.0.2` 为纯 Rust 实现，仅需标准 MSVC Rust 工具链（`x86_64-pc-windows-msvc`），不需要 Xmake 或 LLVM：

先从 github 上克隆项目到本地

```powershell
git clone https://github.com/Maskviva/CrossBind
```

然后运行

```powershell
cargo build --release
```

编译完成后，将 `target/release/crossbind.dll` 与仓库根目录的 `manifest.json` 一同复制到 `mods/crossbind/` 即可。

## 常见问题

1. 找不到 `mods/Pier/config.json` 文件 - 在首次安装 Pier 时需要先开一次服 Pier 会自动生成配置文件
2. 有玩家闪退 - 通常是漏了翻译是数据包导致的，这个时候可以将服务器的 `logs/crossbind`
   下的文件打包并在 https://github.com/Maskviva/CrossBind/issues 中开启issues提交资源包和闪退前的操作
3. 客户端进不去 - 在测试 crossbind 时只重点测试了 1.26.70-1.26.40 的版本，理论可以覆盖 1.26.70-1.21.120
   的版本，出了这个区间需要进行额外的适配
4. 方块/实体找不到 - 在 crossbind 翻译数据包的时如果发现客户端和服务端的方块表或者实体表不匹配会替换为泥土和蝙蝠
5. 物品/方块看不见 - 这类情况大概率是 addon 定义的物品和方块，这个时候需要addon对有问题的版本进行适配