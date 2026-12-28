# `bedrock-codec/src/types/enums.rs`

## Overview

Protocol enum values that translation logic actually branches on.

Deliberately not exhaustive. Every constant here exists because some handler
or ID-shift needs it; a full mirror of every BDS enum would be thousands of
lines that drift out of date silently. Names come verbatim from
EndstoneMC/protocol-docs so they can be cross-checked.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// `SynchedActorData` value type tags, as they appear on the wire.
pub mod data_item_type {
    pub const BYTE: u32 = 0;
    pub const SHORT: u32 = 1;
    pub const INT: u32 = 2;
    pub const FLOAT: u32 = 3;
    pub const STRING: u32 = 4;
    pub const COMPOUND_TAG: u32 = 5;
    pub const POS: u32 = 6;
    pub const INT64: u32 = 7;
    pub const VEC3: u32 = 8;
}
```

```rust
/// `ActorDataIDs` keys referenced by remapping rules.
pub mod actor_data_ids {
    /// Holds a `LevelSoundEvent` id, so it shifts with the sound table.
    pub const HEARTBEAT_SOUND_EVENT: u32 = 126;
    /// Added in v924; v898 and older have no slot for these.
    pub const AIM_ASSIST_PRIORITY_PRESET_ID: u32 = 136;
    pub const AIM_ASSIST_PRIORITY_CATEGORY_ID: u32 = 137;
    pub const AIM_ASSIST_PRIORITY_ACTOR_ID: u32 = 138;
}
```

```rust
/// `LevelSoundEvent::Undefined` per version — the sentinel that new sounds get
/// inserted in front of, which is why every version has a different value.
///
/// It doubles as the safe fallback when downgrading a sound the target version
/// has never heard of.
pub mod level_sound_event {
    pub const UNDEFINED_V860: u32 = 566;
    pub const UNDEFINED_V898: u32 = 578;
    pub const UNDEFINED_V924: u32 = 597;
    pub const UNDEFINED_V944: u32 = 599;
}
```

```rust
pub mod actor_event {
    /// Inserted in v898, displacing everything above it.
    pub const KINETIC_DAMAGE_DEALT: u32 = 80;
}
```

```rust
pub mod note_block_instrument {
    /// v944 inserted four trumpet variants here.
    pub const TRUMPET: u32 = 16;
}
```

```rust
/// `InteractPacket::Action`.
pub mod interact_action {
    pub const INVALID: u8 = 0;
    pub const STOP_RIDING: u8 = 3;
    pub const INTERACT_UPDATE: u8 = 4;
    pub const NPC_OPEN: u8 = 5;
    pub const OPEN_INVENTORY: u8 = 6;
}
```

```rust
/// `CommandOriginData::CommandOriginType`.
pub mod command_origin_type {
    pub const PLAYER: u32 = 0;
    pub const COMMAND_BLOCK: u32 = 1;
    pub const MINECART_COMMAND_BLOCK: u32 = 2;
    pub const DEV_CONSOLE: u32 = 3;
    pub const TEST: u32 = 4;
    pub const AUTOMATION_PLAYER: u32 = 5;
    pub const CLIENT_AUTOMATION: u32 = 6;
    pub const DEDICATED_SERVER: u32 = 7;
    pub const ENTITY: u32 = 8;
    pub const VIRTUAL: u32 = 9;
    pub const GAME_ARGUMENT: u32 = 10;
    pub const ENTITY_SERVER: u32 = 11;
    pub const PRECOMPILED: u32 = 12;
    pub const GAME_DIRECTOR_ENTITY_SERVER: u32 = 13;
    pub const SCRIPTING: u32 = 14;
    pub const EXECUTE_CONTEXT: u32 = 15;
```

```rust
    /// Wire labels for the v898+ string form, indexed by value.
    ///
    /// v898 replaced several numeric enum fields with lowercase strings built by
    /// stripping underscores from the C++ enumerator name. Keeping the table as
    /// an array rather than a map means the label and the value can never
    /// disagree about ordering.
    pub const LABELS: [&str; 16] = [
        "player",
        "commandblock",
        "minecartcommandblock",
        "devconsole",
        "test",
        "automationplayer",
        "clientautomation",
        "dedicatedserver",
        "entity",
        "virtual",
        "gameargument",
        "entityserver",
        "precompiled",
        "gamedirectorentityserver",
        "scripting",
        "executecontext",
    ];
}
```

```rust
/// `CommandPermissionLevel`.
pub mod command_permission_level {
    pub const ANY: u32 = 0;
    pub const LABELS: [&str; 6] = [
        "any",
        "gamedirectors",
        "admin",
        "host",
        "owner",
        "internal",
    ];
}
```

```rust
/// `CommandOutput::CommandOutputType`.
pub mod command_output_type {
    pub const NONE: u32 = 0;
    pub const LABELS: [&str; 5] = ["none", "lastoutput", "silent", "alloutput", "dataset"];
}
```

```rust
/// Game rule value type tags in `LevelSettings`.
pub mod game_rule_type {
    /// v2168 only: the union slot is present but empty. No payload follows.
    pub const NULL: u32 = 0;
    pub const BOOL: u32 = 1;
    pub const INT: u32 = 2;
    pub const FLOAT: u32 = 3;
}
```

```rust
/// Look up a numeric value from a wire label, falling back to `default`.
///
/// Unknown labels are a fact of life when translating: a newer server can name
/// an enumerator the older table has never seen. Falling back keeps the packet
/// well-formed instead of dropping the player, which is the right trade for
/// fields like "which console typed this command".
pub fn value_from_label(labels: &[&str], label: &str, default: u32) -> u32 {
    labels
        .iter()
        .position(|candidate| *candidate == label)
        .map(|index| index as u32)
        .unwrap_or(default)
}
```

```rust
/// Look up a wire label from a numeric value, falling back to `labels[0]`.
///
/// The `&'static str` element bound is what makes the return borrow-free: every
/// table above is built from string literals, so indexing hands back a
/// `'static` label rather than something tied to the slice.
pub fn label_from_value(labels: &[&'static str], value: u32) -> &'static str {
    let index = value as usize;
    labels
        .get(index)
        .copied()
        .unwrap_or_else(|| labels.first().copied().unwrap_or(""))
}
```
