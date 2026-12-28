# `bedrock-codec/src/types/nbt.rs`

## Overview

Bedrock **network** NBT.

Not Java's NBT. The differences bite:

| field        | Java            | Bedrock network      |
|--------------|-----------------|----------------------|
| string len   | u16 big-endian  | uvarint              |
| int          | i32 big-endian  | zigzag varint        |
| long         | i64 big-endian  | zigzag varint64      |
| short/float/double | big-endian | little-endian      |

### Bytes, not a tree

[`NamedCompoundTag`] decodes to `Vec<u8>` — the tag's own wire bytes,
verbatim. It walks the structure only far enough to find where the tag ends.

That is a deliberate choice, not a shortcut. A translator never needs to
read inside an item's user data or a block's property tag; it needs to know
how many bytes to step over so it can reach the next field. Decoding to a
tree and re-encoding would add a second place for the format to be wrong,
and any asymmetry between the two would silently corrupt tags that pass
through untouched.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Matches BDS's own limit. Deep enough for any legitimate tag, shallow enough
/// that a hostile packet can't blow the stack.
const MAX_DEPTH: u32 = 512;
```

```rust
/// An empty named compound: type 10, empty name, immediate End.
///
/// Handlers that must *insert* an NBT field where the source version had none
/// write this.
pub const EMPTY_NAMED_COMPOUND: [u8; 3] = [TAG_COMPOUND, 0x00, TAG_END];
```

```rust
/// uvarint-prefixed string, as it appears inside a tag.
fn skip_nbt_string(r: &mut Reader<'_>) -> Result<()> {
    let len = r.read_count()?;
    r.skip(len)
}
```

```rust
/// Advance past one tag payload of the given type.
fn skip_payload(r: &mut Reader<'_>, tag_type: u8, depth: u32) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::Invalid("NBT nesting too deep"));
    }
    match tag_type {
        TAG_BYTE => r.skip(1),
        TAG_SHORT => r.skip(2),
        TAG_INT => {
            r.read_varint()?;
            Ok(())
        }
        TAG_LONG => {
            r.read_varint64()?;
            Ok(())
        }
        TAG_FLOAT => r.skip(4),
        TAG_DOUBLE => r.skip(8),
        TAG_BYTE_ARRAY => {
            // Signed on the wire, so a negative length is possible input and
            // must be rejected rather than cast into a huge skip.
            let len = r.read_varint()?;
            if len < 0 {
                return Err(Error::Invalid("negative NBT byte-array length"));
            }
            r.skip(len as usize)
        }
        TAG_STRING => skip_nbt_string(r),
        TAG_LIST => {
            let elem_type = r.read_u8()?;
            let count = r.read_varint()?;
            if count < 0 {
                return Err(Error::Invalid("negative NBT list length"));
            }
            // An empty list carries element type End; anything else with type
            // End is malformed, but a zero count makes it moot either way.
            if elem_type != TAG_END {
                for _ in 0..count {
                    skip_payload(r, elem_type, depth + 1)?;
                }
            }
            Ok(())
        }
        TAG_COMPOUND => {
            loop {
                let child = r.read_u8()?;
                if child == TAG_END {
                    return Ok(());
                }
                skip_nbt_string(r)?; // child name
                skip_payload(r, child, depth + 1)?;
            }
        }
        TAG_INT_ARRAY => {
            let count = r.read_varint()?;
            if count < 0 {
                return Err(Error::Invalid("negative NBT int-array length"));
            }
            for _ in 0..count {
                r.read_varint()?;
            }
            Ok(())
        }
        TAG_LONG_ARRAY => {
            let count = r.read_varint()?;
            if count < 0 {
                return Err(Error::Invalid("negative NBT long-array length"));
            }
            for _ in 0..count {
                r.read_varint64()?;
            }
            Ok(())
        }
        other => Err(Error::BadDiscriminant {
            what: "NBT tag",
            value: other as i64,
        }),
    }
}
```

```rust
/// Advance past a root tag: type byte, name, payload.
///
/// A root type of End means "no NBT here" and is a single byte — which is why
/// this returns instead of erroring on it.
fn skip_named_tag(r: &mut Reader<'_>) -> Result<()> {
    let tag_type = r.read_u8()?;
    if tag_type == TAG_END {
        return Ok(());
    }
    if tag_type != TAG_COMPOUND {
        // Every NBT field in every Bedrock packet has a compound root. A
        // different type means we are not where we think we are in the packet,
        // and continuing would produce plausible-looking garbage.
        return Err(Error::BadDiscriminant {
            what: "NBT root tag",
            value: tag_type as i64,
        });
    }
    skip_nbt_string(r)?; // root name, conventionally empty
    skip_payload(r, TAG_COMPOUND, 0)
}
```

```rust
/// A named root compound, carried as its own wire bytes.
pub struct NamedCompoundTag;
```

```rust
    fn write(w: &mut Writer, v: &Vec<u8>) {
        // An empty value would produce a truncated packet, so normalise it to a
        // well-formed empty compound instead of writing nothing.
        if v.is_empty() {
            w.write_bytes(&EMPTY_NAMED_COMPOUND);
        } else {
            w.write_bytes(v);
        }
    }
}
```

```rust
    #[test]
    fn stops_exactly_at_tag_end_and_leaves_the_tail() {
        // {"a": 1b} followed by a sentinel that must NOT be consumed.
        let tag = [
            TAG_COMPOUND, 0x00, // root, empty name
            TAG_BYTE, 0x01, b'a', 0x2A, // "a" = 42b
            TAG_END,
        ];
        let mut buf = tag.to_vec();
        buf.push(0xEE); // sentinel
        let mut r = Reader::new(&buf);
        let out = NamedCompoundTag::read(&mut r).unwrap();
        assert_eq!(out, tag.to_vec());
        assert_eq!(r.remaining(), 1);
    }
```

```rust
    #[test]
    fn nested_list_of_compounds() {
        let tag = [
            TAG_COMPOUND, 0x00,
            TAG_LIST, 0x01, b'l', // "l"
            TAG_COMPOUND, 0x04,   // element type compound, zigzag varint 2 -> 0x04
            TAG_END,              // element 0: empty compound
            TAG_END,              // element 1: empty compound
            TAG_END,              // close root
        ];
        assert_eq!(roundtrip(&tag).unwrap(), tag.to_vec());
    }
```
