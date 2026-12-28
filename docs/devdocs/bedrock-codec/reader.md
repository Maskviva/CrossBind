# `bedrock-codec/src/reader.rs`

## Overview

Cursor over a packet body.

Every method is bounds-checked and returns [`Error::Eof`] rather than
panicking: the input is attacker-controlled, and a malformed packet must
degrade to "forward unchanged", not to a downed server.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// Bedrock's own string cap: 32767 UTF-16 code units, worst case 4 bytes each.
pub const MAX_STRING_BYTES: usize = 32767 * 4;
```

```rust
    /// Bytes between a previously recorded position and the cursor.
    ///
    /// Lets a codec establish the extent of a self-describing sub-structure by
    /// walking it, then hand back the original bytes verbatim. That is how NBT
    /// is handled here: re-encoding a tag tree risks changing bytes the client
    /// hashes, and a translator has no reason to interpret the contents.
    pub fn bytes_from(&self, start: usize) -> &'a [u8] {
        let start = start.min(self.pos);
        &self.data[start..self.pos]
    }
```

```rust
    /// Big-endian i32. Used by exactly two fields — the protocol version in
    /// `RequestNetworkSettings` and `Login` — and getting the endianness wrong
    /// there is why a translator silently fails to be detected at all.
    pub fn read_i32_be(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.read_array::<4>()?))
    }
```

```rust
    /// LEB128, capped at 32 bits.
    pub fn read_uvarint(&mut self) -> Result<u32> {
        let mut result: u32 = 0;
        let mut shift = 0u32;
        loop {
            let b = self.read_u8()?;
            result |= ((b & 0x7F) as u32) << shift;
            if b & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift >= 35 {
                return Err(Error::VarIntTooLong);
            }
        }
    }
```

```rust
    /// Zigzag-decoded signed varint, 32 bits.
    pub fn read_varint(&mut self) -> Result<i32> {
        let raw = self.read_uvarint()?;
        Ok(((raw >> 1) as i32) ^ -((raw & 1) as i32))
    }
```

```rust
    /// LEB128, capped at 64 bits.
    pub fn read_uvarint64(&mut self) -> Result<u64> {
        let mut result: u64 = 0;
        let mut shift = 0u32;
        loop {
            let b = self.read_u8()?;
            result |= ((b & 0x7F) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift >= 70 {
                return Err(Error::VarIntTooLong);
            }
        }
    }
```

```rust
    /// Zigzag-decoded signed varint, 64 bits.
    pub fn read_varint64(&mut self) -> Result<i64> {
        let raw = self.read_uvarint64()?;
        Ok(((raw >> 1) as i64) ^ -((raw & 1) as i64))
    }
```

```rust
    /// uvarint-prefixed UTF-8.
    pub fn read_string(&mut self) -> Result<String> {
        let len = self.read_uvarint()? as usize;
        if len > MAX_STRING_BYTES {
            return Err(Error::LengthLimit {
                got: len,
                limit: MAX_STRING_BYTES,
            });
        }
        let bytes = self.read_bytes(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| Error::BadUtf8)
    }
```

```rust
    /// Read a uvarint count and reject it if it cannot possibly be satisfied.
    ///
    /// A count is at minimum one byte per element, so a count larger than the
    /// remaining input is a lie. Checking here turns a malicious `0xFFFFFFFF`
    /// into an immediate error instead of a `Vec::with_capacity` that tries to
    /// reserve four gigabytes.
    pub fn read_count(&mut self) -> Result<usize> {
        let count = self.read_uvarint()? as usize;
        if count > self.remaining() {
            return Err(Error::LengthLimit {
                got: count,
                limit: self.remaining(),
            });
        }
        Ok(count)
    }
}
```
