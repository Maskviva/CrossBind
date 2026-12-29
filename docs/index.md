# CrossBind 1.0.1

**CrossBind** 是面向 Minecraft Bedrock Dedicated Server（BDS）的纯 Rust 跨版本协议转换模组与独立转换库。它通过 [Pier](https://github.com/Redstone-Circuit-Communication/Pier)（ABI v3）接入 LeviLamina，并利用 Pier 的 `native_detour` 在 BDS 解码前完成原生 NetherNet 握手协议号改写及入站包重写。

## 核心特性

- **12 个协议双向逐跳转换**：覆盖 `1.21.120`（协议 `859`）至 `1.26.70`（协议 `2259`），共 11 个相邻协议跳。
- **保留 BDS 原生认证与附加包**：在线模式（`online-mode=true`）下仍由 BDS 原生处理 Xbox Live 验证；`>= 2168`（1.26.40+）连接按会话动态投影物品与实体注册表，保留 Addon 自定义物品与实体。
- **开箱即用的排障日志**：首次启动自动生成 `mods/crossbind/config.json`，默认将日志记录在 `bds/logs/crossbind/` 并按配置定时清理。

## 环境概览

| 项目 | 推荐版本                                            |
| --- |-------------------------------------------------|
| 目标服务端 | BDS `1.26.60.6`（协议 `2225`）                      |
| 模组加载器 | LeviLamina `26.60.12` / `26.60.14`              |
| 跨语言宿主 | Pier `26.60.2`（ABI v3，需在配置文件开启 `native_detour`） |
| CrossBind 版本 | `1.0.1`                                         |

## 文档导航

- [安装方式](install.md)：Release 解压安装、Pier 前置配置与源码构建。
- [配置与日志](config.md)：`mods/crossbind/config.json` 配置项、`bds/logs/crossbind/` 自动清理机制与环境变量。
- [注意事项与排障](notes.md)：在线认证、Addon 附加包边界、断连日志上传说明。
- [协议字段处理明细](protocol/overview.md)：跨跳共享转换与各版本逐包字段改动清单。
- [开发文档 (DevDocs)](devdocs/README.md)：编解码器、转换管线、全部版本步骤设计原理解析与新增版本指南。
