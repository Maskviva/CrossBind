# `bedrock-codec/src/types/level_settings.rs`

## Overview

`LevelSettings` — the large flat struct at the head of `StartGame`.

Five fields vary by version, and all five are parameterised by type rather
than by a runtime flag so a handler physically cannot decode the wrong shape:

| version | `DefaultSpawn.y` | experiments count | education offer | permissions | game rules |
|---------|------------------|-------------------|-----------------|-------------|------------|
| v860 / v898 | uvarint      | `i32` LE          | varint          | varint      | varint int |
| v924        | uvarint      | `u32` LE          | varint          | varint      | varint int |
| v944 / v975 / v1001 | **varint** | `u32` LE  | varint          | varint      | varint int |
| v2168       | varint       | `u32` LE          | **uvarint**     | **`u8`**    | **`u32` LE int, plus a null variant** |

Everything else is identical across the versions this crate translates,
which is why `StartGame` handlers pass the whole block through in one call
and then patch only the fields that actually moved.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Seed through DisablePlayerInteractions, in wire order.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelSettings {
    pub seed: i64,
    pub spawn_biome_type: i16,
    pub spawn_biome_name: String,
    pub spawn_dimension: i32,
    pub generator: i32,
    pub game_type: i32,
    pub is_hardcore: bool,
    pub game_difficulty: i32,
    pub default_spawn_x: i32,
    pub default_spawn_y: i32,
    pub default_spawn_z: i32,
    pub achievements_disabled: bool,
    pub editor_world_type: i32,
    pub created_in_editor: bool,
    pub exported_from_editor: bool,
    pub day_cycle_stop_time: i32,
    pub education_edition_offer: i32,
    pub education_features_enabled: bool,
    pub education_product_id: String,
    pub rain_level: f32,
    pub lightning_level: f32,
    pub has_confirmed_platform_locked_content: bool,
    pub multiplayer_intended: bool,
    pub lan_broadcasting_intended: bool,
    pub xbox_live_broadcast_setting: i32,
    pub platform_broadcast_setting: i32,
    pub commands_enabled: bool,
    pub texture_packs_required: bool,
    pub game_rules: Vec<GameRule>,
    pub experiments: Vec<Experiment>,
    pub ever_toggled: bool,
    pub has_bonus_chest: bool,
    pub start_with_map: bool,
    pub player_permissions: i32,
    pub server_chunk_tick_range: i32,
    pub has_locked_behavior_pack: bool,
    pub has_locked_resource_pack: bool,
    pub is_from_locked_template: bool,
    pub use_msa_gamertags_only: bool,
    pub created_from_template: bool,
    pub template_with_locked_settings: bool,
    pub only_spawn_v1_villagers: bool,
    pub persona_disabled: bool,
    pub custom_skins_disabled: bool,
    pub emote_chat_muted: bool,
    pub base_game_version: String,
    pub limited_world_width: i32,
    pub limited_world_depth: i32,
    pub nether_type: bool,
    pub edu_shared_uri_button_name: String,
    pub edu_shared_uri_link_uri: String,
    pub override_force_experimental: Option<bool>,
    pub chat_restriction_level: u8,
    pub disable_player_interactions: bool,
}
```

```rust
/// Generic over the version-varying fields.
///
/// `Y` is the codec for `DefaultSpawn.y`, `E` the experiments array, `O` the
/// education-edition offer, `P` the player permissions and `G` the game-rule
/// list. Each is constrained to the value type the struct stores, so
/// instantiating with the wrong codec is a compile error rather than a
/// wire-format bug.
///
/// `O`, `P` and `G` default to their pre-v2168 forms so the existing aliases
/// keep naming two parameters.
pub struct LevelSettingsWith<Y, E, O = VarInt, P = VarInt, G = GameRules>(
    PhantomData<(Y, E, O, P, G)>,
);
```

```rust
/// v860 / v898: uvarint spawn Y, `i32` experiments count.
pub type LevelSettingsV860 = LevelSettingsWith<UVarInt32AsI32, ArrayI32<ExperimentEntry>>;
/// v924: uvarint spawn Y, `u32` experiments count.
pub type LevelSettingsV924 = LevelSettingsWith<UVarInt32AsI32, ArrayU32<ExperimentEntry>>;
/// v944 / v975 / v1001: varint spawn Y, `u32` experiments count.
pub type LevelSettingsV944 = LevelSettingsWith<VarInt, ArrayU32<ExperimentEntry>>;
/// v2168: as v944, but the education offer, player permissions and game-rule
/// int width all changed at once.
pub type LevelSettingsV2168 = LevelSettingsWith<
    VarInt,
    ArrayU32<ExperimentEntry>,
    UVarInt32AsI32,
    ByteAsI32,
    GameRulesV2168,
>;
```

```rust
/// A uvarint read into an `i32` slot, wrapping rather than saturating.
///
/// The struct stores spawn Y as `i32` so that the same value survives a trip
/// through the v944 varint form. Wrapping keeps a below-zero spawn (legal in
/// worlds with an extended height range) intact instead of clamping it to
/// `i32::MAX`.
pub struct UVarInt32AsI32;
```

```rust
/// A single byte read into an `i32` slot.
///
/// v2168 narrowed `PlayerPermissions` from a varint to a byte. The legal range
/// is 0-3 (visitor / member / operator / custom), so the truncation is
/// lossless for every value a server actually sends; a hostile or broken peer
/// sending something larger loses the high bits rather than desynchronising the
/// rest of `StartGame`, which is the failure mode worth having.
pub struct ByteAsI32;
```
