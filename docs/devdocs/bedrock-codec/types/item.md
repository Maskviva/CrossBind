# `bedrock-codec/src/types/item.rs`

## Overview

Item stack descriptors.

Three wire shapes, and picking the wrong one shifts every field after it:

* [`ItemInstance`] — `NetworkItemStackDescriptor` up to v944. Network id 0
  means air and terminates the record early.
* [`NetworkItemInstanceDescriptor`] — the recipe-result form. Same as above
  minus `HasNetID`/`StackNetworkID`, because a recipe result never carries a
  stack network id. Using [`ItemInstance`] here is a classic
  `CraftingData` corruption.
* [`NetworkItemInstanceDescriptorV2168`] — the same form after 1.26.40 took
  the air shortcut out. Air stops being one byte and becomes six, so this is
  the one pairing in the file where the two ends have deliberately different
  lengths for the commonest value.
* [`ItemInstanceV975`] — v975's cerealizer form. No air shortcut: every
  field is always present, the id became a fixed i16, and the net id gained
  a variant tag.
* [`ItemInstanceV2168`] — v2168 dropped that variant tag again. The single
  uvarint difference is invisible on an air stack (`HasNetID` is false, so
  neither version writes the tag) and shifts every following field on a
  stack that carries a net id — which is every stack the server tracks.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// Zero means air. Signed because v975 widened it to a plain i16.
    pub network_id: i32,
    pub count: u16,
    pub aux_value: u32,
    pub has_net_id: bool,
    pub stack_net_id: i32,
    /// `ItemStackNetIdVariant` case: 0 server net id, 1 request id, 2 legacy
    /// request id. v944 and earlier only ever use 0; carried so a round trip
    /// through v975 does not lose it.
    pub net_id_variant: u32,
    pub block_runtime_id: i32,
    /// Opaque tail: NBT, canPlace/canBreak lists, and so on.
    pub user_data: Vec<u8>,
}
```

```rust
/// v944 and earlier `NetworkItemStackDescriptor`.
pub struct ItemInstance;
```

```rust
/// Recipe-result form: no `HasNetID`, no `StackNetworkID`.
pub struct NetworkItemInstanceDescriptor;
```

```rust
/// v975 `cerealizer<NetworkItemStackDescriptor>::SerializedData`.
pub struct ItemInstanceV975;
```

```rust
    fn read(r: &mut Reader<'_>) -> Result<Item> {
        // No air shortcut here: air is id 0 with every following field present.
        let network_id = r.read_i16_le()? as i32;
        let count = r.read_u16_le()?;
        let aux_value = r.read_uvarint()?;
        let has_net_id = r.read_bool()?;
        let (net_id_variant, stack_net_id) = if has_net_id {
            (r.read_uvarint()?, r.read_varint()?)
        } else {
            (0, 0)
        };
        let block_runtime_id = r.read_uvarint()? as i32;
        let extra_len = r.read_count()?;
        let user_data = r.read_bytes(extra_len)?.to_vec();
        Ok(Item {
            network_id,
            count,
            aux_value,
            has_net_id,
            stack_net_id,
            net_id_variant,
            block_runtime_id,
            user_data,
        })
    }
```

```rust
/// v2168 `NetworkItemInstanceDescriptor`: the recipe/creative-icon form.
///
/// [`NetworkItemInstanceDescriptor`] minus the air shortcut. 1.26.40 deleted the
/// early return from `Reader.Item`, so every field is now always present:
///
/// ```text
/// 1.26.30  r.Varint32(&x.NetworkID); if x.NetworkID == 0 { return }; ...
/// 1.26.40  r.Varint32(&x.NetworkID); r.Uint16(&x.Count); ...
/// ```
///
/// The write side matches: v2168 emits a zero-length `ByteSlice` for the user
/// data of an id-0 stack rather than stopping. Air is therefore **1 byte** in
/// v1001 and **6 bytes** in v2168 (varint id, u16 count, uvarint aux, varint
/// block runtime id, uvarint user-data length), and a creative group full of
/// air icons legitimately grows. A previous revision kept the shortcut on both
/// ends to make the `map` a byte-for-byte identity — that made the handler a
/// no-op, which is why `CreativeContent` came out the same length it went in.
pub struct NetworkItemInstanceDescriptorV2168;
```

```rust
/// v2168 `cerealizer<NetworkItemStackDescriptor>::SerializedData`.
///
/// [`ItemInstanceV975`] minus the `ItemStackNetIdVariant` tag: v2168 writes the
/// stack network id straight after `HasNetID`. Everything else — the fixed i16
/// id, the absent air shortcut, the uvarint block runtime id, the opaque
/// user-data tail — is unchanged from v975.
///
/// `net_id_variant` is preserved on the [`Item`] rather than dropped, so a
/// v975 -> v2168 -> v975 round trip returns the original bytes. Going the other
/// way the field has nowhere to live on the wire and decodes as 0, which is the
/// only value a server ever sends.
pub struct ItemInstanceV2168;
```

```rust
    #[test]
    fn v975_air_still_writes_every_field() {
        let mut w = Writer::new();
        ItemInstanceV975::write(&mut w, &Item::default());
        // i16 id + u16 count + uvarint aux + bool + uvarint block + uvarint len
        assert_eq!(w.len(), 2 + 2 + 1 + 1 + 1 + 1);
    }
```

```rust
    #[test]
    fn v2168_differs_from_v975_by_exactly_the_variant_tag() {
        let with_net_id = Item {
            network_id: 5,
            count: 1,
            aux_value: 0,
            has_net_id: true,
            stack_net_id: 7,
            net_id_variant: 0,
            block_runtime_id: 0,
            user_data: Vec::new(),
        };
        let mut old = Writer::new();
        ItemInstanceV975::write(&mut old, &with_net_id);
        let mut new = Writer::new();
        ItemInstanceV2168::write(&mut new, &with_net_id);
        // One uvarint of 0 — a single byte — is all that separates them.
        assert_eq!(old.len(), new.len() + 1);
```

```rust
        // With no net id the tag is not written by either version, so the two
        // encodings coincide. A handler that only ever saw air would look
        // correct and still corrupt every real stack.
        let air = Item::default();
        let mut old_air = Writer::new();
        ItemInstanceV975::write(&mut old_air, &air);
        let mut new_air = Writer::new();
        ItemInstanceV2168::write(&mut new_air, &air);
        assert_eq!(old_air.as_slice(), new_air.as_slice());
    }
```

```rust
    #[test]
    fn descriptor_air_is_one_byte_before_v2168_and_six_after() {
        // The whole point of the v2168 descriptor: air stopped being a single
        // byte. A handler that keeps the shortcut on both ends looks correct on
        // a round trip and silently emits v1001 bytes to a v2168 client.
        let mut old = Writer::new();
        NetworkItemInstanceDescriptor::write(&mut old, &Item::default());
        assert_eq!(old.as_slice(), &[0x00]);
```

```rust
        let mut new = Writer::new();
        NetworkItemInstanceDescriptorV2168::write(&mut new, &Item::default());
        // varint id + u16 count + uvarint aux + varint block id + uvarint len
        assert_eq!(new.len(), 1 + 2 + 1 + 1 + 1);
    }
```
