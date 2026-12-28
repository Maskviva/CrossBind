# `bedrock-codec/src/types/actor_data.rs`

## Overview

`SynchedActorData` (entity metadata) lists.

A tagged-union list: each entry is `key`, `type`, then a payload whose shape
the type selects. Translation needs it decoded rather than skipped, because
three things happen across versions — a key's integer value can be a sound
event id that shifted, whole keys can be absent from the older version and
must be filtered out, and the entry *header* itself changed at 1.26.40.

Two header shapes, hence two codecs:

* [`ActorDataEntry`] / [`ActorDataList`] — `key`, `type`, payload. Everything
  up to and including v1001.
* [`ActorDataEntryV2168`] / [`ActorDataListV2168`] — the same, with the type
  repeated as a trailing byte after the uvarint. 1.26.40 moved this list onto
  Cereal and kept the pre-Cereal type tag alongside the new selector; the
  client rejects the entry if the two disagree.

The extra byte is *per entry*, not per packet, so forwarding a v1001 list to
a v2168 client does not fail at a fixed offset — the first entry's payload is
read as the legacy tag, and every field after that is a plausible-looking
misread. That is why this is one byte and yet corrupts the whole packet.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// One metadata entry. The payload is a small enum rather than a `Vec<u8>` blob
/// because remapping rules need to read and rewrite the integer cases.
#[derive(Debug, Clone, PartialEq)]
pub enum ActorDataValue {
    Byte(u8),
    Short(i16),
    Int(i32),
    Float(f32),
    Str(String),
    Compound(Vec<u8>),
    Pos((i32, i32, i32)),
    Int64(i64),
    Vec3((f32, f32, f32)),
}
```

```rust
    /// The value as an integer, for the Int/Int64 cases only.
    ///
    /// Sound-event remapping targets exactly those two: a rule that also fired
    /// on Byte or Float would corrupt unrelated fields that happen to share a
    /// key number in some other entity type.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            ActorDataValue::Int(v) => Some(*v as i64),
            ActorDataValue::Int64(v) => Some(*v),
            _ => None,
        }
    }
```

```rust
    /// Replace an integer value in place, preserving its width.
    pub fn set_int(&mut self, value: i64) {
        match self {
            ActorDataValue::Int(slot) => *slot = value as i32,
            ActorDataValue::Int64(slot) => *slot = value,
            _ => {}
        }
    }
}
```

```rust
/// The payload half of an entry: everything after the `key`/`type` header.
///
/// Shared by both header shapes, because only the header moved at 1.26.40. A
/// second copy of this match is exactly the kind of thing that drifts.
fn read_value(r: &mut Reader<'_>, type_id: u32) -> Result<ActorDataValue> {
    Ok(match type_id {
        dit::BYTE => ActorDataValue::Byte(r.read_u8()?),
        dit::SHORT => ActorDataValue::Short(r.read_i16_le()?),
        dit::INT => ActorDataValue::Int(r.read_varint()?),
        dit::FLOAT => ActorDataValue::Float(r.read_f32_le()?),
        dit::STRING => ActorDataValue::Str(r.read_string()?),
        dit::COMPOUND_TAG => ActorDataValue::Compound(NamedCompoundTag::read(r)?),
        dit::POS => ActorDataValue::Pos(BlockPos::read(r)?),
        dit::INT64 => ActorDataValue::Int64(r.read_varint64()?),
        dit::VEC3 => ActorDataValue::Vec3(Vec3::read(r)?),
        other => {
            // An unknown type means we cannot find the end of this entry, so we
            // cannot find the start of the next one either. Bail out and let the
            // caller forward the packet untouched.
            return Err(Error::BadDiscriminant {
                what: "ActorData value type",
                value: other as i64,
            });
        }
    })
}
```

```rust
/// A single `key + type + payload` entry, up to and including v1001.
pub struct ActorDataEntry;
```

```rust
/// A v2168 entry: `key`, `type`, **`type` again as a byte**, payload.
///
/// The duplicate is not redundant to the client — it compares the byte against
/// the Cereal selector and rejects the packet when they differ. Writing the
/// value twice is therefore the only correct thing to do; writing a zero, or
/// omitting it, both fail on the far side.
///
/// Only nine value types exist (0..=8), so narrowing the uvarint to a byte
/// cannot lose information: any type that would not fit has already been
/// rejected by [`read_value`].
pub struct ActorDataEntryV2168;
```

```rust
    fn read(r: &mut Reader<'_>) -> Result<ActorDataItem> {
        let key = r.read_uvarint()?;
        let type_id = r.read_uvarint()?;
        let legacy_type = r.read_u8()? as u32;
        if legacy_type != type_id {
            // Disagreeing tags mean this is not a v2168 metadata list — most
            // likely the caller reached here at the wrong offset. Refusing is
            // what turns that into one log line instead of a corrupted packet.
            return Err(Error::BadDiscriminant {
                what: "ActorData legacy value type",
                value: legacy_type as i64,
            });
        }
        Ok(ActorDataItem {
            key,
            value: read_value(r, type_id)?,
        })
    }
```

```rust
fn read_list<E: Codec<Value = ActorDataItem>>(r: &mut Reader<'_>) -> Result<Vec<ActorDataItem>> {
    // `read_count` rejects a count larger than the bytes left, so the capacity
    // below cannot be talked into a huge allocation by a malformed packet.
    let count = r.read_count()?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(E::read(r)?);
    }
    Ok(out)
}
```

```rust
/// uvarint count followed by that many [`ActorDataEntry`].
pub struct ActorDataList;
```

```rust
/// uvarint count followed by that many [`ActorDataEntryV2168`].
pub struct ActorDataListV2168;
```

```rust
    #[test]
    fn unknown_value_type_errors() {
        // key 1, type 200 -> no way to know where this entry ends.
        let bytes = [0x01, 0x01, 0xC8, 0x01];
        let mut r = Reader::new(&bytes);
        assert!(ActorDataList::read(&mut r).is_err());
    }
```

```rust
    #[test]
    fn v2168_writes_the_type_twice_and_reads_it_back() {
        let list = vec![ActorDataItem {
            key: 4,
            value: ActorDataValue::Str("nametag".into()),
        }];
        let mut w = Writer::new();
        ActorDataListV2168::write(&mut w, &list);
        let bytes = w.into_vec();
        // count, key, uvarint type, byte type, then the string.
        assert_eq!(&bytes[..4], &[0x01, 0x04, dit::STRING as u8, dit::STRING as u8]);
```

```rust
    #[test]
    fn v2168_rejects_a_list_that_is_really_the_older_shape() {
        // The failure this guards is a handler that reaches the metadata list at
        // the wrong offset, or one wired up in the wrong direction: without the
        // cross-check the older bytes decode into a plausible-looking entry and
        // the corruption surfaces somewhere else entirely.
        let list = vec![ActorDataItem {
            key: 1,
            value: ActorDataValue::Int(1000),
        }];
        let mut w = Writer::new();
        ActorDataList::write(&mut w, &list);
        let bytes = w.into_vec();
        let mut r = Reader::new(&bytes);
        assert!(ActorDataListV2168::read(&mut r).is_err());
    }
```
