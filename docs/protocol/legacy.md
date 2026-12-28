# 1.21.120 ~ 1.26.32 协议字段处理明细

## v1001 ↔ v2168（1.26.30/32 ↔ 1.26.40）

- **实体与元数据**：`SetActorData`、`AddActor`、`AddPlayer`、`AddItemActor` 适配 `ActorDataListV2168`（每个条目新增 1 字节类型字段）；同步转换 `MovePlayer` 与 `MoveActorDelta`。
- **物品与背包**：`ItemStackDescriptor` 空气栈由 1 字节扩展为 6 字节；`InventorySlot` 容器 ID 改为 `UVarInt`；转换 `InventoryContent`、`PlayerEquipment`、`MobArmorEquipment`、`CreativeContent`、`ItemStackResponse`。
- **世界与区块**：`StartGame` 规则整数改为固定宽度并过滤空规则；转换 `FullChunkData`、`SubChunk`、`DimensionData`、`StructureBlockUpdate`（`RedstoneSaveMode` 改为 `u8`）与 `AnvilDamage`。
- **音效与会话**：`PlaySound` 插入 `Loop Count (varint32)`（默认 `0` 单次播放）；`Transfer` 增删 `Optional<gatheringsConfig>`；转换 `ResourcePacksInfo`、`ResourcePackClientResponse`、`PlayerList`、`SetScore`、`SetScoreboardIdentity` 与 `ServerboundDiagnostics`。

## v975 ↔ v1001（1.26.20 ↔ 1.26.30/32）

- `StartGame` 增删 3 个 `v1001` 字段；`FullChunkData` 调整最高子区块上限字段；`BiomeDefinitionList` 检测并拒绝不支持的 `ChunkGeneration` 块。
- `InventoryContent`、`MobArmorEquipment` 适配空槽位编码；`LevelSoundEvent` 双向映射音效枚举 ID；转换 `BossEvent`、`ClientCacheBlobStatus`、`ClientCacheStatus`、`SubChunkRequest` 与 `ServerboundDiagnostics`；过滤 `PartyDestinationCookieResponse`。

## v944 ↔ v975（1.26.10/12 ↔ 1.26.20）

- `PlaySound` 末尾增删 `Server Sound Handle (Optional<u64>)`；`ActorEvent` 与 `LevelSoundEvent` 增删末尾 `Optional<Vec3>` 并映射音效 ID。
- 双向转换 `StartGame`、`PlayerEquipment`、`InventorySlot`、`PlayerEnchantOptions`、`LocatorBar`、`PartyChanged`、`UpdateClientOptions`、`ClientMovementPredictionSync`（移动 3 个浮点字段）；向 `944` 过滤 `v975` 独有包。

## v924 ↔ v944（1.26.0 ↔ 1.26.10/12）

- `SetSpawnPosition` 双向转换 Y 坐标有符号/无符号编码；`TileEvent` 重映射音符盒乐器偏移；转换 `StartGame` 与 `VoxelShapes`；向 `924` 过滤 `SyncWorldClocks` 与 `LocatorBar`。

## v859 ↔ v860 ↔ v898 ↔ v924（1.21.120 ~ 1.26.0）

- **v898 ↔ v924**：`Text` 在 `Named` 与 `Categorized` 格式间互转；转换 `StartGame` 与 `CameraAimAssistPresets`。
- **v860 ↔ v898**：`Text` 在 `Plain` 与 `Named` 格式间互转；`AvailableCommands` 变长索引与权限标签转换；`MobEffect` 增删 `ambient`；`Animate` 增删浮点字段；`ResourcePackStack` 增删行为包列表；`Interact` 增删打开背包坐标；`LegacyTelemetryEvent` 调整类型宽度；转换 `StartGame` 与 `CameraAimAssistPresets`。
- **v859 ↔ v860**：协议号桥接与共享注册表转换。
