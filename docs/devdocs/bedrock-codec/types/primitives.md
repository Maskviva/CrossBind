# `bedrock-codec/src/types/primitives.rs`

## Overview

Scalar and small-composite field types.

Each is a zero-sized marker; `Codec::Value` is what it decodes to. The
macro below exists because thirty of these differ only in which
reader/writer method they call, and spelling that out thirty times invites
exactly one transposed `le`/`be` that nobody notices until a client
disconnects.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
scalar!(/// Unsigned byte.
    Byte => u8, read_u8, write_u8);
scalar!(/// Signed byte.
    SByte => i8, read_i8, write_i8);
scalar!(/// One byte, nonzero is true.
    Bool => bool, read_bool, write_bool);
scalar!(/// Signed 16-bit little-endian.
    ShortLe => i16, read_i16_le, write_i16_le);
scalar!(/// Unsigned 16-bit little-endian.
    UShortLe => u16, read_u16_le, write_u16_le);
scalar!(/// Signed 32-bit little-endian.
    IntLe => i32, read_i32_le, write_i32_le);
scalar!(/// Unsigned 32-bit little-endian.
    UIntLe => u32, read_u32_le, write_u32_le);
scalar!(/// Signed 32-bit **big**-endian. Only the login-phase protocol version
    /// fields use this.
    IntBe => i32, read_i32_be, write_i32_be);
scalar!(/// Signed 64-bit little-endian.
    Int64Le => i64, read_i64_le, write_i64_le);
scalar!(/// Unsigned 64-bit little-endian.
    UInt64Le => u64, read_u64_le, write_u64_le);
scalar!(/// 32-bit IEEE 754 little-endian.
    FloatLe => f32, read_f32_le, write_f32_le);
scalar!(/// 64-bit IEEE 754 little-endian.
    DoubleLe => f64, read_f64_le, write_f64_le);
scalar!(/// Zigzag signed varint, 32-bit.
    VarInt => i32, read_varint, write_varint);
scalar!(/// LEB128 unsigned varint, 32-bit.
    UVarInt => u32, read_uvarint, write_uvarint);
scalar!(/// Zigzag signed varint, 64-bit.
    VarInt64 => i64, read_varint64, write_varint64);
scalar!(/// LEB128 unsigned varint, 64-bit.
    UVarInt64 => u64, read_uvarint64, write_uvarint64);
```

```rust
/// uvarint-prefixed UTF-8 string.
pub struct Str;
impl Codec for Str {
    type Value = String;
    fn read(r: &mut Reader<'_>) -> Result<String> {
        r.read_string()
    }
    fn write(w: &mut Writer, v: &String) {
        w.write_string(v)
    }
}
```

```rust
/// Every byte to the end of the packet.
pub struct RemainingBytes;
impl Codec for RemainingBytes {
    type Value = Vec<u8>;
    fn read(r: &mut Reader<'_>) -> Result<Vec<u8>> {
        Ok(r.read_remaining().to_vec())
    }
    fn write(w: &mut Writer, v: &Vec<u8>) {
        w.write_bytes(v)
    }
}
```

```rust
/// uvarint-prefixed opaque blob (a nested payload we don't decode).
pub struct ByteArray;
impl Codec for ByteArray {
    type Value = Vec<u8>;
    fn read(r: &mut Reader<'_>) -> Result<Vec<u8>> {
        let len = r.read_count()?;
        Ok(r.read_bytes(len)?.to_vec())
    }
    fn write(w: &mut Writer, v: &Vec<u8>) {
        w.write_count(v.len());
        w.write_bytes(v);
    }
}
```

```rust
// ── positions and vectors ─────────────────────────────────────────────
```

```rust
/// `BlockPos`: three zigzag varints. This is the v944+ shape.
pub struct BlockPos;
impl Codec for BlockPos {
    type Value = (i32, i32, i32);
    fn read(r: &mut Reader<'_>) -> Result<(i32, i32, i32)> {
        Ok((r.read_varint()?, r.read_varint()?, r.read_varint()?))
    }
    fn write(w: &mut Writer, v: &(i32, i32, i32)) {
        w.write_varint(v.0);
        w.write_varint(v.1);
        w.write_varint(v.2);
    }
}
```

```rust
/// `NetworkBlockPosition`: varint X, **u**varint Y, varint Z — the pre-v944
/// shape, where Y was unsigned on the wire.
///
/// Y is decoded as a wrapped signed value so a round trip through
/// [`BlockPos`] and back is lossless for the negative Y that deep worlds
/// legitimately use.
pub struct NetworkBlockPos;
impl Codec for NetworkBlockPos {
    type Value = (i32, i32, i32);
    fn read(r: &mut Reader<'_>) -> Result<(i32, i32, i32)> {
        let x = r.read_varint()?;
        let y = r.read_uvarint()? as i32; // wrapping: 0xFFFFFFF0 -> -16
        let z = r.read_varint()?;
        Ok((x, y, z))
    }
    fn write(w: &mut Writer, v: &(i32, i32, i32)) {
        w.write_varint(v.0);
        w.write_uvarint(v.1 as u32);
        w.write_varint(v.2);
    }
}
```

```rust
/// Three little-endian floats.
pub struct Vec3;
impl Codec for Vec3 {
    type Value = (f32, f32, f32);
    fn read(r: &mut Reader<'_>) -> Result<(f32, f32, f32)> {
        Ok((r.read_f32_le()?, r.read_f32_le()?, r.read_f32_le()?))
    }
    fn write(w: &mut Writer, v: &(f32, f32, f32)) {
        w.write_f32_le(v.0);
        w.write_f32_le(v.1);
        w.write_f32_le(v.2);
    }
}
```

```rust
/// Two little-endian floats.
pub struct Vec2;
impl Codec for Vec2 {
    type Value = (f32, f32);
    fn read(r: &mut Reader<'_>) -> Result<(f32, f32)> {
        Ok((r.read_f32_le()?, r.read_f32_le()?))
    }
    fn write(w: &mut Writer, v: &(f32, f32)) {
        w.write_f32_le(v.0);
        w.write_f32_le(v.1);
    }
}
```

```rust
/// `mce::UUID`: two little-endian u64 halves, most-significant first.
///
/// Kept as two integers rather than a 16-byte array or a parsed UUID, because
/// the in-memory shape then matches the wire and there is no byte-order step
/// to get backwards.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MceUuid {
    pub msb: u64,
    pub lsb: u64,
}
```

```rust
// ── composites ────────────────────────────────────────────────────────
```

```rust
/// uvarint count followed by that many `C`.
pub struct Array<C>(PhantomData<C>);
impl<C: Codec> Codec for Array<C> {
    type Value = Vec<C::Value>;
    fn read(r: &mut Reader<'_>) -> Result<Vec<C::Value>> {
        let count = r.read_count()?;
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(C::read(r)?);
        }
        Ok(out)
    }
    fn write(w: &mut Writer, v: &Vec<C::Value>) {
        w.write_count(v.len());
        for item in v {
            C::write(w, item);
        }
    }
}
```

```rust
/// `u32` little-endian count followed by that many `C`.
///
/// Not interchangeable with [`Array`]: a handful of packets (experiments in
/// `LevelSettings`, most notably) prefix with a fixed-width count.
pub struct ArrayU32<C>(PhantomData<C>);
impl<C: Codec> Codec for ArrayU32<C> {
    type Value = Vec<C::Value>;
    fn read(r: &mut Reader<'_>) -> Result<Vec<C::Value>> {
        let count = r.read_u32_le()? as usize;
        if count > r.remaining() {
            return Err(crate::Error::LengthLimit {
                got: count,
                limit: r.remaining(),
            });
        }
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(C::read(r)?);
        }
        Ok(out)
    }
    fn write(w: &mut Writer, v: &Vec<C::Value>) {
        w.write_u32_le(v.len() as u32);
        for item in v {
            C::write(w, item);
        }
    }
}
```

```rust
/// `i32` little-endian count followed by that many `C` (the v860 experiments
/// shape — same width as [`ArrayU32`], signed on the wire).
pub struct ArrayI32<C>(PhantomData<C>);
impl<C: Codec> Codec for ArrayI32<C> {
    type Value = Vec<C::Value>;
    fn read(r: &mut Reader<'_>) -> Result<Vec<C::Value>> {
        let raw = r.read_i32_le()?;
        if raw < 0 {
            return Err(crate::Error::Invalid("negative array count"));
        }
        let count = raw as usize;
        if count > r.remaining() {
            return Err(crate::Error::LengthLimit {
                got: count,
                limit: r.remaining(),
            });
        }
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(C::read(r)?);
        }
        Ok(out)
    }
    fn write(w: &mut Writer, v: &Vec<C::Value>) {
        w.write_i32_le(v.len() as i32);
        for item in v {
            C::write(w, item);
        }
    }
}
```

```rust
/// `bool` prefix, then `C` when the prefix is set.
///
/// This is what "Optional[T]" means in the protocol docs, and it is worth
/// spelling out: the prefix is a full byte, not a bit.
pub struct Optional<C>(PhantomData<C>);
impl<C: Codec> Codec for Optional<C> {
    type Value = Option<C::Value>;
    fn read(r: &mut Reader<'_>) -> Result<Option<C::Value>> {
        if r.read_bool()? {
            Ok(Some(C::read(r)?))
        } else {
            Ok(None)
        }
    }
    fn write(w: &mut Writer, v: &Option<C::Value>) {
        match v {
            Some(inner) => {
                w.write_bool(true);
                C::write(w, inner);
            }
            None => w.write_bool(false),
        }
    }
}
```

```rust
/// Two `C` in a row, for the index pairs that show up in command subcommands.
pub struct Pair<C>(PhantomData<C>);
impl<C: Codec> Codec for Pair<C> {
    type Value = (C::Value, C::Value);
    fn read(r: &mut Reader<'_>) -> Result<(C::Value, C::Value)> {
        Ok((C::read(r)?, C::read(r)?))
    }
    fn write(w: &mut Writer, v: &(C::Value, C::Value)) {
        C::write(w, &v.0);
        C::write(w, &v.1);
    }
}
```
