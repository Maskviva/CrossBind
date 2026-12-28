# `bedrock-codec/src/types/commands.rs`

## Overview

`AvailableCommands`, `CommandRequest` and `CommandOutput` types.

v898 reshaped the command packets more than any other single step: several
numeric enum fields became lowercase strings, index widths changed from
variable to fixed, and `CommandOutput` swapped two fields around. All of it
has to be exact, because `AvailableCommands` is one packet the client will
disconnect over rather than tolerate.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
// ── shapes shared by both versions ────────────────────────────────────
```

```rust
// ── command enums: index width depends on the value-table size ────────
```

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEnum {
    pub name: String,
    /// Indices into the packet's shared enum-value table.
    pub values: Vec<u32>,
}
```

```rust
/// v898: indices are always `i32` little-endian.
pub struct CommandEnumV898;
impl Codec for CommandEnumV898 {
    type Value = CommandEnum;
    fn read(r: &mut Reader<'_>) -> Result<CommandEnum> {
        let name = r.read_string()?;
        let count = r.read_count()?;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(r.read_i32_le()? as u32);
        }
        Ok(CommandEnum { name, values })
    }
    fn write(w: &mut Writer, v: &CommandEnum) {
        w.write_string(&v.name);
        w.write_count(v.values.len());
        for value in &v.values {
            w.write_i32_le(*value as i32);
        }
    }
}
```

```rust
/// v860: index width is chosen from how many enum values the packet declared —
/// `u8` up to 256, `u16` up to 65536, `u32` beyond.
///
/// This is why the v860 enum codec cannot be a plain unit struct: it needs the
/// value-table size, which lives in an earlier field of the same packet. A
/// handler reads that array first and passes its length in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumIndexWidth {
    U8,
    U16,
    U32,
}
```

```rust
/// Read/write v860 command enums with an explicit index width.
///
/// Free functions rather than a `Codec` impl: the width is runtime data, and
/// threading it through the associated-type machinery would buy nothing.
pub fn read_command_enum_v860(r: &mut Reader<'_>, width: EnumIndexWidth) -> Result<CommandEnum> {
    let name = r.read_string()?;
    let count = r.read_count()?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(width.read(r)?);
    }
    Ok(CommandEnum { name, values })
}
```

```rust
// ── subcommands ───────────────────────────────────────────────────────
```

```rust
/// v860: `u16` pairs.
pub struct CommandSubcommandV860;
impl Codec for CommandSubcommandV860 {
    type Value = CommandSubcommand;
    fn read(r: &mut Reader<'_>) -> Result<CommandSubcommand> {
        let name = r.read_string()?;
        let count = r.read_count()?;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push((r.read_u16_le()? as u32, r.read_u16_le()? as u32));
        }
        Ok(CommandSubcommand { name, values })
    }
    fn write(w: &mut Writer, v: &CommandSubcommand) {
        w.write_string(&v.name);
        w.write_count(v.values.len());
        for (a, b) in &v.values {
            w.write_u16_le(*a as u16);
            w.write_u16_le(*b as u16);
        }
    }
}
```

```rust
/// v898: uvarint pairs.
pub struct CommandSubcommandV898;
impl Codec for CommandSubcommandV898 {
    type Value = CommandSubcommand;
    fn read(r: &mut Reader<'_>) -> Result<CommandSubcommand> {
        let name = r.read_string()?;
        let count = r.read_count()?;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push((r.read_uvarint()?, r.read_uvarint()?));
        }
        Ok(CommandSubcommand { name, values })
    }
    fn write(w: &mut Writer, v: &CommandSubcommand) {
        w.write_string(&v.name);
        w.write_count(v.values.len());
        for (a, b) in &v.values {
            w.write_uvarint(*a);
            w.write_uvarint(*b);
        }
    }
}
```

```rust
// ── command definitions ───────────────────────────────────────────────
```

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDefinition {
    pub name: String,
    pub description: String,
    pub flags: u16,
    /// Numeric `CommandPermissionLevel`, even in the versions that put a string
    /// on the wire — the codec converts at the boundary so translation code only
    /// ever deals in numbers.
    pub permission: u32,
    pub alias_index: i32,
    pub subcommand_indices: Vec<u32>,
    pub overloads: Vec<CommandOverload>,
}
```

```rust
/// v860: `u8` permission, `u16` subcommand indices.
pub struct CommandDefinitionV860;
impl Codec for CommandDefinitionV860 {
    type Value = CommandDefinition;
    fn read(r: &mut Reader<'_>) -> Result<CommandDefinition> {
        let name = r.read_string()?;
        let description = r.read_string()?;
        let flags = r.read_u16_le()?;
        let permission = r.read_u8()? as u32;
        let alias_index = r.read_i32_le()?;
        let sub_count = r.read_count()?;
        let mut subcommand_indices = Vec::with_capacity(sub_count);
        for _ in 0..sub_count {
            subcommand_indices.push(r.read_u16_le()? as u32);
        }
        let overloads = Array::<CommandOverloadCodec>::read(r)?;
        Ok(CommandDefinition {
            name,
            description,
            flags,
            permission,
            alias_index,
            subcommand_indices,
            overloads,
        })
    }
    fn write(w: &mut Writer, v: &CommandDefinition) {
        w.write_string(&v.name);
        w.write_string(&v.description);
        w.write_u16_le(v.flags);
        w.write_u8(v.permission as u8);
        w.write_i32_le(v.alias_index);
        w.write_count(v.subcommand_indices.len());
        for index in &v.subcommand_indices {
            w.write_u16_le(*index as u16);
        }
        Array::<CommandOverloadCodec>::write(w, &v.overloads);
    }
}
```

```rust
/// v898: permission is a lowercase label string, subcommand indices are `i32`.
pub struct CommandDefinitionV898;
impl Codec for CommandDefinitionV898 {
    type Value = CommandDefinition;
    fn read(r: &mut Reader<'_>) -> Result<CommandDefinition> {
        let name = r.read_string()?;
        let description = r.read_string()?;
        let flags = r.read_u16_le()?;
        let permission = value_from_label(&cpl::LABELS, &r.read_string()?, cpl::ANY);
        let alias_index = r.read_i32_le()?;
        let sub_count = r.read_count()?;
        let mut subcommand_indices = Vec::with_capacity(sub_count);
        for _ in 0..sub_count {
            subcommand_indices.push(r.read_i32_le()? as u32);
        }
        let overloads = Array::<CommandOverloadCodec>::read(r)?;
        Ok(CommandDefinition {
            name,
            description,
            flags,
            permission,
            alias_index,
            subcommand_indices,
            overloads,
        })
    }
    fn write(w: &mut Writer, v: &CommandDefinition) {
        w.write_string(&v.name);
        w.write_string(&v.description);
        w.write_u16_le(v.flags);
        w.write_string(label_from_value(&cpl::LABELS, v.permission));
        w.write_i32_le(v.alias_index);
        w.write_count(v.subcommand_indices.len());
        for index in &v.subcommand_indices {
            w.write_i32_le(*index as i32);
        }
        Array::<CommandOverloadCodec>::write(w, &v.overloads);
    }
}
```

```rust
// ── command origin ────────────────────────────────────────────────────
```

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOrigin {
    pub origin_type: u32,
    pub uuid: MceUuid,
    pub request_id: String,
    /// `-1` when the source version omitted it.
    pub player_id: i64,
}
```

```rust
/// v860: uvarint type, and `player_id` present only for Test and
/// AutomationPlayer origins.
pub struct CommandOriginV860;
impl Codec for CommandOriginV860 {
    type Value = CommandOrigin;
    fn read(r: &mut Reader<'_>) -> Result<CommandOrigin> {
        let origin_type = r.read_uvarint()?;
        let uuid = Uuid::read(r)?;
        let request_id = r.read_string()?;
        let player_id = if origin_type == cot::TEST || origin_type == cot::AUTOMATION_PLAYER {
            r.read_varint64()?
        } else {
            -1
        };
        Ok(CommandOrigin {
            origin_type,
            uuid,
            request_id,
            player_id,
        })
    }
    fn write(w: &mut Writer, v: &CommandOrigin) {
        w.write_uvarint(v.origin_type);
        Uuid::write(w, &v.uuid);
        w.write_string(&v.request_id);
        if v.origin_type == cot::TEST || v.origin_type == cot::AUTOMATION_PLAYER {
            w.write_varint64(v.player_id);
        }
    }
}
```

```rust
/// v898: label string type, and `player_id` unconditionally present as `i64`.
pub struct CommandOriginV898;
impl Codec for CommandOriginV898 {
    type Value = CommandOrigin;
    fn read(r: &mut Reader<'_>) -> Result<CommandOrigin> {
        let origin_type = value_from_label(&cot::LABELS, &r.read_string()?, cot::PLAYER);
        let uuid = Uuid::read(r)?;
        let request_id = r.read_string()?;
        let player_id = r.read_i64_le()?;
        Ok(CommandOrigin {
            origin_type,
            uuid,
            request_id,
            player_id,
        })
    }
    fn write(w: &mut Writer, v: &CommandOrigin) {
        w.write_string(label_from_value(&cot::LABELS, v.origin_type));
        Uuid::write(w, &v.uuid);
        w.write_string(&v.request_id);
        w.write_i64_le(v.player_id);
    }
}
```

```rust
/// A `CommandOutput` message: id, an "internal" flag, and substitution params.
///
/// v860 and v898 carry the same three fields in a **different order**, which is
/// the entire reason this type exists rather than a passthrough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutputMessage {
    pub message_id: String,
    pub internal: bool,
    pub parameters: Vec<String>,
}
```

```rust
/// v860: `internal`, then id, then params.
pub struct CommandOutputMessageV860;
impl Codec for CommandOutputMessageV860 {
    type Value = CommandOutputMessage;
    fn read(r: &mut Reader<'_>) -> Result<CommandOutputMessage> {
        let internal = r.read_bool()?;
        let message_id = r.read_string()?;
        let parameters = Array::<crate::types::primitives::Str>::read(r)?;
        Ok(CommandOutputMessage {
            message_id,
            internal,
            parameters,
        })
    }
    fn write(w: &mut Writer, v: &CommandOutputMessage) {
        w.write_bool(v.internal);
        w.write_string(&v.message_id);
        Array::<crate::types::primitives::Str>::write(w, &v.parameters);
    }
}
```

```rust
/// v898: id, then `internal`, then params.
pub struct CommandOutputMessageV898;
impl Codec for CommandOutputMessageV898 {
    type Value = CommandOutputMessage;
    fn read(r: &mut Reader<'_>) -> Result<CommandOutputMessage> {
        let message_id = r.read_string()?;
        let internal = r.read_bool()?;
        let parameters = Array::<crate::types::primitives::Str>::read(r)?;
        Ok(CommandOutputMessage {
            message_id,
            internal,
            parameters,
        })
    }
    fn write(w: &mut Writer, v: &CommandOutputMessage) {
        w.write_string(&v.message_id);
        w.write_bool(v.internal);
        Array::<crate::types::primitives::Str>::write(w, &v.parameters);
    }
}
```

```rust
    #[test]
    fn permission_survives_the_label_round_trip() {
        let def = CommandDefinition {
            name: "give".into(),
            description: "".into(),
            flags: 0,
            permission: 2, // admin
            alias_index: -1,
            subcommand_indices: vec![],
            overloads: vec![],
        };
        let mut w = Writer::new();
        CommandDefinitionV898::write(&mut w, &def);
        let bytes = w.into_vec();
        let mut r = Reader::new(&bytes);
        assert_eq!(CommandDefinitionV898::read(&mut r).unwrap(), def);
    }
```

```rust
        // v860: uvarint type (1) + uuid (16) + "r" (1 len + 1) = 19.
        // PLAYER is neither Test nor AutomationPlayer, so no player id.
        let mut a = Writer::new();
        CommandOriginV860::write(&mut a, &origin);
        assert_eq!(a.len(), 19);
```

```rust
        // v898: "player" (1 + 6) + uuid (16) + "r" (2) + i64 (8) = 33.
        let mut b = Writer::new();
        CommandOriginV898::write(&mut b, &origin);
        assert_eq!(b.len(), 33);
```
