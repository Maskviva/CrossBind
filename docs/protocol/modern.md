# 1.26.40 ~ 1.26.70 协议字段处理明细

## v2225 ↔ v2259（1.26.60 ↔ 1.26.70）

| 数据包 (ID) | 方向 | 字段级处理明细 |
| --- | --- | --- |
| `Text` (9) | 双向 | 文本包分类格式在 `Categorized` 与 `Queued` 之间双向互转。 |
| `NetworkSettings` (143) | 下行 | `2259` 末尾新增 1 字节 SCTP 配置文件字段（`10 B ↔ 11 B`）。 |
| `StartGame` (11) | 下行 | `JoinInfo` 开启时，`2259` 新增 `Optional<bool>` 托管聊天标志；跨版清除源服方块状态校验值。 |
| `PlaySound` (86) | 下行 | `2259` 末尾新增字段 9 `Attach Options`（`Optional<SoundAttachOptions>`，含 `Entity To Attach To ID: ActorRuntimeID`）；`2225 → 2259` 补写 `false`，反向完整剥离。 |
| `Transfer` (85) | 下行 | `2259` 末尾新增字段 4 `Server Transfer Settings`（`Optional<TransferPlayerUIOptions>`，含 7 个可选 UI 字段）；`2225 → 2259` 补写 `false`，反向完整剥离。 |
| `CommandBlockUpdate` (78) | 上行 | `2259` 末尾新增字段 8 `Last Output Is Raw Message`（`bool`），完整区分 `BlockCommandData` 与 `EntityCommandTarget` 两个分支。 |
| `StructureBlockUpdate` (90) | 双向 | `2259` 末尾新增字段 4 `KeepStructureVoid`（`bool`），按完整 `StructureEditorData` 校验后双向补写/剥离。 |
| `AddPlayer` / `AddActor` (12 / 13) | 下行 | 由共享 `passenger` 转换器在骑乘方块时增删 `2259` 新增的 `BlockType (u64) + PackUUID (16B)`。 |

## v2193 ↔ v2225（1.26.50/51 ↔ 1.26.60）

| 数据包 (ID) | 方向 | 字段级处理明细 |
| --- | --- | --- |
| `Animate` (44) | 双向 | `2225` 增删挥手手部字节（`hand` byte），兼容无 `swing_source` 情形。 |
| `PlayerList` (63) / `PlayerSkin` (93) | 双向 | 调整皮肤条目中 `PlayFabId` 的字段位置，不伪造缺失 ID。 |
| `StartGame` (11) | 下行 | 处理 `2225` 新增的 `migration` 字节并将方块状态校验值归零。 |
| `DimensionData` (180) | 下行 | 转换 `2193` 与 `2225` 之间的维度定义差异。 |
| `LevelChunk / FullChunkData` (58) | 下行 | 增删区块负载末尾的 `biome_flag` 标志位。 |
| `ClientboundMatchmakingState` | 双向 | `2193` 无此包，跨边界按方向安全取消。 |
| `AddPlayer` / `AddActor` (12 / 13) | 下行 | 由共享 `passenger` 转换器在 `2225` 边界增删 `PassengerOfBlock` 存在位与姿态块。 |

## v2169 ↔ v2193（1.26.45 ↔ 1.26.50/51）

| 数据包 (ID) | 方向 | 字段级处理明细 |
| --- | --- | --- |
| `BiomeDefinitionList` (122) | 下行 | 向 `2169` 降级时过滤 1.26.50 新增的 `dappled_forest`（ID 195），保留字符串表完整性，避免 `InitialConnection-90` 断连。 |
| `BossEvent` (74) | 双向 | `2193` 移除了顶层 `Player ID (varint64)` 字段，双向补写 `0` 或剥离。 |
| `PlaySound` (86) | 下行 | `2193` 在 `Server Sound Handle` 前插入 `Bypass Listener Range Check (bool)`，并在末尾新增 `Playback Position Seconds (Optional<f32>)` 与 `Start Delay Seconds (Optional<f32>)`。 |
| `MoveActorDelta` (111) | 下行 | `2193` 末尾新增 `Ticks (varuint64)` 插值步数。 |
| `CameraPresets` (198) | 下行 | 按预设条目调整初始旋转角度字段。 |
| `SubChunk` (174) | 下行 | 适配 `2193` 起的子区块高度图行序格式。 |
| `DimensionData` (180) | 下行 | 转换维度数据定义。 |
| `ItemStackResponse` (148) | 下行 | 转换响应中可选字段的位置偏移。 |
| `SetPlayerFurnaceOptions` | 双向 | `2169` 不存在该包，跨边界按方向取消。 |

## v2168 ↔ v2169（1.26.40 ↔ 1.26.45）

两版本间无破坏性线格式差异，仅做版本号桥接与共享注册表透传。
