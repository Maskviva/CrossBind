# 支持版本与共享转换

## 支持版本矩阵

CrossBind 采用相邻协议逐跳转换架构（共 12 个协议、11 个相邻跳）。上行（Serverbound）从客户端协议逐跳走向服务端协议，下行（Clientbound）反向执行；任一相邻跳缺失即拒绝路由，不跳步猜测。

| 协议号 | 游戏版本 | 基准采集构建 |
| ---: | --- | --- |
| `859` | 1.21.120 | 1.21.120.4 |
| `860` | 1.21.124 | 1.21.124.2 |
| `898` | 1.21.130 | 1.21.130.4 |
| `924` | 1.26.0 | 1.26.0.2 |
| `944` | 1.26.10 / 1.26.12 | 1.26.12.2 |
| `975` | 1.26.20 | 1.26.20.5 |
| `1001` | 1.26.30 / 1.26.32 | 1.26.32.2 |
| `2168` | 1.26.40 | 1.26.40.8 |
| `2169` | 1.26.45 | 1.26.45.1 |
| `2193` | 1.26.50 / 1.26.51 | 1.26.51.1 |
| `2225` | 1.26.60 | 1.26.60.6 |
| `2259` | 1.26.70 | 1.26.70.3 |

## 跨跳共享转换

以下数据包由 `crates/bedrock-translator/src/steps/shared.rs` 与 `convert/` 统一处理，自动作用于所有相邻版本跳：

| 数据包 | 方向 | 处理的关键字段与逻辑 |
| --- | --- | --- |
| `ItemRegistry` / `CreativeContent` / `CraftingData` | 下行 | 逐跳按名称重映射物品 Runtime ID；`>= 2168` 保留 Addon 自定义物品与组件 NBT；过滤目标版本无法表示的配方。 |
| `InventoryContent` / `InventorySlot` / `InventoryTransaction` / `PlayerEquipment` / `MobArmorEquipment` | 双向 | 物品栈 ID 与方块 Runtime ID 双向重映射，缺失原版物品安全降级为 `minecraft:dirt`；跨越 `2225` 时调整玩家 UI 槽位布局。 |
| `ItemStackRequest` / `PlayerAuthInput` | 上行 | 反向映射槽位物品、手持物、方块交互与合成请求；同步处理 `2193 ↔ 2225` 的 `ResultsDeprecated` 变体偏移。 |
| `AvailableActorIdentifiers` / `AddActor` / `AddPlayer` / `AddItemActor` | 下行 | 动态实体表过滤与自定义实体保留；`AddPlayer` / `AddActor` 在 `2225` 增删 `Passenger` 块，在 `2259` 增删 24 字节 `BlockType (u64) + PackUUID (16B)`。 |
| `UpdateBlock` | 下行 | 按已采集的默认方块状态表重映射方块 Runtime ID。 |

## 分版本明细

- [1.26.40 ~ 1.26.70 协议字段明细](modern.md)
- [1.21.120 ~ 1.26.32 协议字段明细](legacy.md)
