# 配置与日志说明

## 配置文件位置与默认值

首次启动时，CrossBind 会在 `<BDS根目录>/mods/crossbind/config.json` 自动生成默认配置：

```json
{
  "logging": {
    "enabled": true,
    "dir": "logs/crossbind",
    "cleanup_interval_hours": 2
  }
}
```

| 配置项 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `logging.enabled` | `bool` | `true` | 是否写入本地排障日志文件。默认开启，改为 `false` 可关闭文件记录（控制台日志不受影响）。 |
| `logging.dir` | `string` | `"logs/crossbind"` | 日志输出目录。相对路径基于 BDS 根目录解析（即 `bds/logs/crossbind`），也支持绝对路径。 |
| `logging.cleanup_interval_hours` | `u64` | `2` | 日志轮转与过期清理间隔（单位：小时）。填 `0` 关闭自动清理。 |

## 日志轮转与清理机制

- **文件命名**：`crossbind-YYYYMMDD-HHMMSS.log`（UTC 时间），单行格式为 `[YYYY-MM-DD HH:MM:SS.mmm UTC] [INFO|WARN] <内容>`。
- **记录内容**：同步镜像 Pier 控制台输出、`native_detour` 协商与入站改写日志，以及各类协议诊断（如 `StartGame`、`Disconnect`、`PacketViolationWarning`）。
- **无后台线程设计**：轮转与过期清理在启动时及写入达到间隔时惰性触发，**不额外创建常驻线程**，避免关服时触发 Pier 看门狗超时。
- **安全清理范围**：仅删除早于清理间隔的 `crossbind-*.log` 历史文件，保留当前活动日志与目录中的其他无关文件。
- **容错回退**：若 `config.json` 手动编辑出现语法错误，模组会记录一条告警并自动回退到默认配置，不影响开服。

## 可选环境变量（高级排障）

| 环境变量 | 作用 |
| --- | --- |
| `CROSSBIND_DIAG=1` | 输出物品注册表、实体注册表、生物群系过滤和计分板布局等详细诊断信息。 |
| `CROSSBIND_TRACE=1` | 开启逐包跟踪日志（高负载，仅建议复现特定断连问题时临时开启，可配合 `CROSSBIND_TRACE_LIMIT` 限制输出条数）。 |
| `CROSSBIND_EXPERIMENTAL=1` | 启用未经完整客户端实测的实验性历史协议路由。 |
| `CROSSBIND_NATIVE_NEGOTIATION=0` | 强制关闭纯 Rust 原生协商钩子，交由 BDS 原样处理版本校验。 |
| `CROSSBIND_SERVER_VERSION` | 仅客户端模式（`--features client`）使用，指定远端服务端协议号或游戏版本。 |
