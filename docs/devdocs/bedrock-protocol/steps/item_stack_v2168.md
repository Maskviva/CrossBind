# `bedrock-protocol/src/steps/item_stack_v2168.rs`

## Overview

`ItemStackRequest` (147) and `ItemStackResponse` (148) across the v1001 /
v2168 boundary.

These were cancelled for two releases on the grounds that the action ids had
been renumbered and could not be re-encoded without a mapping table. Half of
that is right and half of it is not, and the difference matters: the action
**type ids did not move**. What moved is that the action is now sent under
its index in a Cereal variant list, and that list omits the two container
actions the client never sends, so everything above them runs two lower:

```text
v1001   u8 id
v2168   varuint32 variant, u8 id      variant = id > 8 ? id - 2 : id
```

v2168 writes the real id *as well as* the variant, and its own reader
ignores the id and trusts the variant. The mapping is exact and invertible,
so the table is two lines rather than a research project.

Three body-level changes ride along, and the first is the one that would
have been easy to miss because it is not in any packet's own diff:

* `StackRequestSlotInfo.StackNetworkID` went varint -> fixed `i32`. It is
  embedded in nine of the actions, so getting it wrong desynchronises almost
  every request rather than one.
* `MineBlockStackRequestAction.StackNetworkID` — same change, separately.
* `CraftGrindstoneRecipeStackRequestAction.RecipeNetworkID` went uvarint ->
  fixed `i32`.
* `AutoCraftRecipeStackRequestAction` lost its duplicate `TimesCrafted` byte.

### What cannot cross, and why

1.26.40 rewrote item descriptors from numeric to nominal:

```text
v1001  DefaultItemDescriptor: i16 NetworkID, then i16 Metadata if non-zero
v2168  DefaultItemDescriptor: String Name, varint32 Metadata
```

Turning a name into a network id needs the server's item registry, which
this crate does not have and cannot invent. Two actions carry descriptors:

* `CraftRecipeAuto` (13) — shift-click crafting. The ingredient list is the
  substance of the action, so a request containing one is dropped whole.
* `CraftResultsDeprecated` (19) — sent alongside ordinary crafting and
  creative pulls. Its payload is advisory: gophertunnel's own comment says
  it should not be used, and the server recomputes the result regardless.
  Dropping the action outright would change the action count that the peer
  validates, so it is re-emitted **with an empty result list** and its
  `TimesCrafted` intact. The action stays in place and in count; only its
  redundant contents are lost.

That second choice is what makes creative pulls and click-crafting work at
all: those flows are `CraftCreative`/`CraftRecipe` plus `Take`/`Place`, and
every one of those translates exactly. Only the deprecated echo is lossy.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// v1001 numbering. The two container actions exist here and nowhere else.
const ACTION_PLACE_IN_CONTAINER: u32 = 7;
const ACTION_TAKE_OUT_CONTAINER: u32 = 8;
const ACTION_CRAFT_RECIPE_AUTO: u32 = 13;
/// The highest action id, used to reject a variant that decodes out of range.
const ACTION_MAX: u32 = 19;
```

```rust
/// `ItemStackResponse.Status` value under which v1001 writes container info.
const RESPONSE_STATUS_OK: u8 = 0;
```

```rust
/// v2168 item descriptor variant for "a real item follows".
const DESCRIPTOR_INVALID: u32 = 0;
const DESCRIPTOR_DEFAULT: u32 = 1;
```

```rust
/// v1001 action id -> v2168 variant index.
fn action_variant(id: u32) -> u32 {
    if id > ACTION_TAKE_OUT_CONTAINER {
        id - 2
    } else {
        id
    }
}
```

```rust
/// v2168 variant index -> v1001 action id.
fn action_id(variant: u32) -> u32 {
    if variant >= ACTION_PLACE_IN_CONTAINER {
        variant + 2
    } else {
        variant
    }
}
```

```rust
// ── Shared sub-structures ───────────────────────────────────────────────
```

```rust
/// `FullContainerName`: a container id and an optional dynamic id. Unchanged.
fn full_container_name(r: &mut Reader<'_>, w: &mut Writer) -> Result<()> {
    w.write_u8(r.read_u8()?);
    let dynamic = Optional::<UIntLe>::read(r)?;
    Optional::<UIntLe>::write(w, &dynamic);
    Ok(())
}
```

```rust
/// `StackRequestSlotInfo`. The stack network id narrowed from a varint to a
/// fixed `i32`, which is the single most load-bearing change in this file.
fn slot_info(r: &mut Reader<'_>, w: &mut Writer, to_v2168: bool) -> Result<()> {
    full_container_name(r, w)?;
    w.write_u8(r.read_u8()?); // Slot
    if to_v2168 {
        let id = r.read_varint()?;
        w.write_i32_le(id);
    } else {
        let id = r.read_i32_le()?;
        w.write_varint(id);
    }
    Ok(())
}
```

```rust
/// One `CraftResultsDeprecated` result item.
///
/// v2168 names the item; v1001 numbers it. Returns `false` when the identifier
/// is not in the registry, which makes the caller refuse the whole request. The
/// one thing that must never happen here is emitting something plausible.
///
/// ```text
/// v2168  varuint variant, u8 legacy, [String name, varint meta], i16 count,
///        varuint blockRuntimeID, user data
/// v1001  varint id (0 ends the record), u16 count, uvarint meta,
///        varint blockRuntimeID, user data
/// ```
fn result_item(
    r: &mut Reader<'_>,
    w: &mut Writer,
    to_v2168: bool,
    names: &HashMap<String, i32>,
    ids: &HashMap<i32, String>,
) -> Result<bool> {
    if to_v2168 {
        let network_id = r.read_varint()?;
        if network_id == 0 {
            // Air: v1001 stops at the id, v2168 still writes a whole record.
            w.write_uvarint(DESCRIPTOR_INVALID);
            w.write_u8(DESCRIPTOR_INVALID as u8);
            w.write_i16_le(0);
            w.write_uvarint(0);
            w.write_count(0);
            return Ok(true);
        }
        let Some(name) = ids.get(&network_id) else {
            return Ok(false);
        };
        let count = r.read_u16_le()?;
        let metadata = r.read_uvarint()?;
        let block_runtime_id = r.read_varint()?;
        let extra = r.read_count()?;
        let user_data = r.read_bytes(extra)?.to_vec();
```

```rust
    let variant = r.read_uvarint()?;
    r.read_u8()?; // legacy variant
    if variant == DESCRIPTOR_DEFAULT {
        let name = Str::read(r)?;
        let metadata = r.read_varint()?;
        let count = r.read_i16_le()?;
        let block_runtime_id = r.read_uvarint()?;
        let extra = r.read_count()?;
        let user_data = r.read_bytes(extra)?.to_vec();
```

```rust
        let Some(network_id) = names.get(&name).copied() else {
            return Ok(false);
        };
        if network_id == 0 {
            w.write_varint(0);
            return Ok(true);
        }
        w.write_varint(network_id);
        w.write_u16_le(count as u16);
        w.write_uvarint(metadata as u32);
        w.write_varint(block_runtime_id as i32);
        w.write_count(user_data.len());
        w.write_bytes(&user_data);
        return Ok(true);
    }
    if variant != DESCRIPTOR_INVALID {
        return Ok(false);
    }
    // Invalid descriptor: the record is still present and still has to be
    // consumed before air goes out in its place.
    r.read_i16_le()?;
    r.read_uvarint()?;
    let extra = r.read_count()?;
    r.read_bytes(extra)?;
    w.write_varint(0);
    Ok(true)
}
```

```rust
// ── Actions ─────────────────────────────────────────────────────────────
```

```rust
/// Outcome of translating one action.
#[derive(Debug, PartialEq)]
pub(crate) enum ActionOutcome {
    /// Written to the output.
    Written,
    /// The whole request must be dropped: this action cannot cross.
    Blocked,
}
```

```rust
/// Translate one action, header and body.
fn action(
    r: &mut Reader<'_>,
    w: &mut Writer,
    to_v2168: bool,
    names: &HashMap<String, i32>,
    ids: &HashMap<i32, String>,
) -> Result<ActionOutcome> {
    let id = if to_v2168 {
        r.read_u8()? as u32
    } else {
        let variant = r.read_uvarint()?;
        r.read_u8()?; // legacy id, ignored: v2168's own reader trusts the variant
        if variant > action_variant(ACTION_MAX) {
            return Err(bad_action(variant));
        }
        action_id(variant)
    };
    if id > ACTION_MAX {
        return Err(bad_action(id));
    }
```

```rust
    // Shift-click crafting carries an ingredient list of item descriptors,
    // which are nominal in v2168 and numeric in v1001.
    if id == ACTION_CRAFT_RECIPE_AUTO {
        return Ok(ActionOutcome::Blocked);
    }
    // These two exist only in v1001's numbering and the client never sends
    // them. Arriving here means the stream is already misaligned.
    if id == ACTION_PLACE_IN_CONTAINER || id == ACTION_TAKE_OUT_CONTAINER {
        return Err(bad_action(id));
    }
```

```rust
    match id {
        // Take, Place: count then two slots.
        0 | 1 => {
            w.write_u8(r.read_u8()?);
            slot_info(r, w, to_v2168)?;
            slot_info(r, w, to_v2168)?;
        }
        // Swap: two slots, no count.
        2 => {
            slot_info(r, w, to_v2168)?;
            slot_info(r, w, to_v2168)?;
        }
        // Drop: count, slot, randomly.
        3 => {
            w.write_u8(r.read_u8()?);
            slot_info(r, w, to_v2168)?;
            w.write_bool(r.read_bool()?);
        }
        // Destroy, Consume: count and one slot.
        4 | 5 => {
            w.write_u8(r.read_u8()?);
            slot_info(r, w, to_v2168)?;
        }
        // Create: results slot.
        6 => w.write_u8(r.read_u8()?),
        // LabTableCombine, CraftNonImplemented: no body.
        9 | 18 => {}
        // BeaconPayment: two effects.
        10 => {
            w.write_varint(r.read_varint()?);
            w.write_varint(r.read_varint()?);
        }
        // MineBlock: the stack network id narrowed here too.
        11 => {
            w.write_varint(r.read_varint()?); // HotbarSlot
            w.write_varint(r.read_varint()?); // PredictedDurability
            if to_v2168 {
                let id = r.read_varint()?;
                w.write_i32_le(id);
            } else {
                let id = r.read_i32_le()?;
                w.write_varint(id);
            }
        }
        // CraftRecipe, CraftCreative: network id and craft count.
        12 | 14 => {
            w.write_uvarint(r.read_uvarint()?);
            w.write_u8(r.read_u8()?);
        }
        // CraftRecipeOptional: network id and filter string index.
        15 => {
            w.write_uvarint(r.read_uvarint()?);
            w.write_i32_le(r.read_i32_le()?);
        }
        // CraftGrindstone: the recipe id narrowed to a fixed i32.
        16 => {
            if to_v2168 {
                let recipe = r.read_uvarint()?;
                w.write_i32_le(recipe as i32);
            } else {
                let recipe = r.read_i32_le()?;
                w.write_uvarint(recipe as u32);
            }
            w.write_u8(r.read_u8()?); // NumberOfCrafts
            w.write_varint(r.read_varint()?); // Cost
        }
        // CraftLoom: pattern and craft count.
        17 => {
            let pattern = Str::read(r)?;
            Str::write(w, &pattern);
            w.write_u8(r.read_u8()?);
        }
        // CraftResultsDeprecated: every result item must be carried across by
        // name, which needs the registry. A previous revision emitted an empty
        // list here, reasoning that the action is deprecated and its contents
        // redundant. The server reads the first result unconditionally and
        // dereferenced a null pointer -- "lossy but harmless" became a server
        // crash. There is no shortcut: translate every item or refuse.
        19 => {
            let items = r.read_count()?;
            w.write_count(items);
            for _ in 0..items {
                if !result_item(r, w, to_v2168, names, ids)? {
                    return Ok(ActionOutcome::Blocked);
                }
            }
            w.write_u8(r.read_u8()?); // TimesCrafted
        }
        other => return Err(bad_action(other)),
    }
```

```rust
// ── Packets ─────────────────────────────────────────────────────────────
```

```rust
/// `ItemStackRequest` (147), serverbound.
///
/// Returns `false` when the packet must be cancelled because a request carried
/// an action that cannot cross.
pub(crate) fn item_stack_request(
    w: &mut PacketWrapper,
    to_v2168: bool,
    names: &HashMap<String, i32>,
    ids: &HashMap<i32, String>,
) -> Result<bool> {
    let mut out = Writer::new();
    let requests = w.reader().read_count()?;
    out.write_count(requests);
```

```rust
    for _ in 0..requests {
        out.write_varint(w.reader().read_varint()?); // RequestID
```

```rust
        out.write_i32_le(w.reader().read_i32_le()?); // FilterCause
    }
```

```rust
/// The container-info block of one response entry.
fn response_containers(r: &mut Reader<'_>, w: &mut Writer, to_v2168: bool) -> Result<()> {
    let containers = r.read_count()?;
    w.write_count(containers);
    for _ in 0..containers {
        full_container_name(r, w)?;
        let slots = r.read_count()?;
        w.write_count(slots);
        for _ in 0..slots {
            w.write_u8(r.read_u8()?); // Slot
            w.write_u8(r.read_u8()?); // HotbarSlot
            w.write_u8(r.read_u8()?); // Count
```

```rust
            if to_v2168 {
                let net = r.read_varint()?;
                w.write_bool(true);
                w.write_bool(true);
                w.write_varint(net);
            } else if read_double_optional_from(r)? {
                w.write_varint(r.read_varint()?);
            } else {
                // v1001 has no way to say "unset". Zero is what the field held
                // before v2168 made it optional.
                w.write_varint(0);
            }
```

```rust
            let name = Str::read(r)?;
            Str::write(w, &name);
            let filtered = Str::read(r)?;
            Str::write(w, &filtered);
            w.write_varint(r.read_varint()?); // DurabilityCorrection
        }
    }
    Ok(())
}
```

```rust
/// `ItemStackResponse` (148), clientbound.
///
/// v1001 gates the container list on `Status == OK`; v2168 wraps it in a double
/// optional and lets the two disagree. Going down, a list that arrives under a
/// non-OK status has nowhere to go and is discarded; a missing list under an OK
/// status becomes an empty one, because v1001 will read a count either way.
pub(crate) fn item_stack_response(w: &mut PacketWrapper, to_v2168: bool) -> Result<()> {
    let mut out = Writer::new();
    let entries = w.reader().read_count()?;
    out.write_count(entries);
```

```rust
    for _ in 0..entries {
        let status = w.reader().read_u8()?;
        out.write_u8(status);
        out.write_varint(w.reader().read_varint()?); // RequestID
```

```rust
/// `ItemRegistry` (162), clientbound. Forwarded byte-for-byte; the point is the
/// side effect.
///
/// The table is the server's own, so caching it is the opposite of guessing: a
/// name that is not in it genuinely does not exist on this server, and the
/// stack-request handler refuses rather than inventing an id.
pub(crate) fn cache_item_registry(w: &mut PacketWrapper, state: &mut ConnState) -> Result<()> {
    let body = w.reader().read_remaining().to_vec();
    w.writer().write_bytes(&body);
```

```rust
    let mut r = Reader::new(&body);
    let count = r.read_count()?;
    let mut names = HashMap::with_capacity(count);
    let mut ids = HashMap::with_capacity(count);
    for _ in 0..count {
        let name = Str::read(&mut r)?;
        let network_id = r.read_i16_le()? as i32;
        r.read_bool()?; // ComponentBased
        r.read_varint()?; // Version
        NamedCompoundTag::read(&mut r)?; // Data
        ids.insert(network_id, name.clone());
        names.insert(name, network_id);
    }
    state
        .notices
        .push(format!("item registry cached: {count} entries"));
    state.item_ids = names;
    state.item_names = ids;
    Ok(())
}
```

```rust
    fn v1001_slot(w: &mut Writer, slot: u8, net: i32) {
        w.write_u8(0); // ContainerID
        Optional::<UIntLe>::write(w, &None);
        w.write_u8(slot);
        w.write_varint(net);
    }
```

```rust
    /// A creative pull: CraftCreative, then Destroy, then the deprecated echo.
    fn v1001_creative_pull() -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(1); // one request
        w.write_varint(-3); // RequestID
        w.write_count(3); // three actions
```

```rust
        w.write_u8(14); // CraftCreative
        w.write_uvarint(755);
        w.write_u8(1);
```

```rust
        w.write_u8(4); // Destroy
        w.write_u8(64);
        v1001_slot(&mut w, 50, 12);
```

```rust
        w.write_u8(19); // CraftResultsDeprecated
        w.write_count(0);
        w.write_u8(1);
```

```rust
        w.write_count(0); // no filter strings
        w.write_i32_le(0); // FilterCause
        w.into_vec()
    }
```

```rust
    #[test]
    fn variant_mapping_is_invertible_and_skips_the_container_pair() {
        for id in 0..=ACTION_MAX {
            if id == ACTION_PLACE_IN_CONTAINER || id == ACTION_TAKE_OUT_CONTAINER {
                continue;
            }
            assert_eq!(action_id(action_variant(id)), id, "id {id} did not survive");
        }
        // The pair the variant list omits.
        assert_eq!(action_variant(6), 6);
        assert_eq!(action_variant(9), 7);
        assert_eq!(action_id(7), 9);
    }
```

```rust
    #[test]
    fn the_slot_network_id_becomes_fixed_width() {
        // A varint of 12 is one byte; the v2168 field is four. Three actions
        // with one slot between them means exactly three bytes of growth from
        // this field, plus one per action for the added variant tag.
        let original = v1001_creative_pull();
        let widened = run(&original, true);
        assert_eq!(widened.len(), original.len() + 3 + 3);
    }
```

```rust
    #[test]
    fn shift_click_crafting_is_refused_rather_than_guessed() {
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(1);
        w.write_count(1);
        w.write_u8(13); // CraftRecipeAuto
        let body = w.into_vec();
```

```rust
    #[test]
    fn an_out_of_range_variant_is_an_error_not_a_silent_shift() {
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(1);
        w.write_count(1);
        w.write_uvarint(99); // no such variant
        w.write_u8(99);
        let body = w.into_vec();
```

```rust
    /// A creative pull whose deprecated echo actually carries a result.
    fn v2168_pull_with_result(name: &str) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(-3);
        w.write_count(1); // one action
        w.write_uvarint(action_variant(19));
        w.write_u8(19);
        w.write_count(1); // one result item
        w.write_uvarint(DESCRIPTOR_DEFAULT);
        w.write_u8(DESCRIPTOR_DEFAULT as u8);
        Str::write(&mut w, &name.to_owned());
        w.write_varint(0); // metadata
        w.write_i16_le(64); // count
        w.write_uvarint(0); // block runtime id
        w.write_count(0); // user data
        w.write_u8(1); // TimesCrafted
        w.write_count(0); // filter strings
        w.write_i32_le(0);
        w.into_vec()
    }
```

```rust
    /// The regression that matters: an empty result list crashed the server.
    /// Whatever else this handler does, the count it writes must equal the
    /// count it read.
    #[test]
    fn a_result_list_never_comes_out_empty() {
        let (names, ids) = stone_tables();
        let input = v2168_pull_with_result("minecraft:stone");
        let mut w = PacketWrapper::new(&input);
        assert!(item_stack_request(&mut w, false, &names, &ids).unwrap());
        let out = w.finish();
```

```rust
        let mut r = Reader::new(&out);
        assert_eq!(r.read_count().unwrap(), 1); // requests
        assert_eq!(r.read_varint().unwrap(), -3); // RequestID
        assert_eq!(r.read_count().unwrap(), 1); // actions
        assert_eq!(r.read_u8().unwrap(), 19); // CraftResultsDeprecated
        assert_eq!(r.read_count().unwrap(), 1, "the result list must survive");
        assert_eq!(r.read_varint().unwrap(), 1, "resolved to the registry id");
        assert_eq!(r.read_u16_le().unwrap(), 64);
    }
```

```rust
    #[test]
    fn a_response_round_trips_and_moves_the_optional() {
        let mut w = Writer::new();
        w.write_count(1);
        w.write_u8(RESPONSE_STATUS_OK);
        w.write_varint(-3); // RequestID
        w.write_count(1); // one container
        w.write_u8(0);
        Optional::<UIntLe>::write(&mut w, &None);
        w.write_count(1); // one slot
        w.write_u8(50);
        w.write_u8(50);
        w.write_u8(64);
        w.write_varint(12); // StackNetworkID
        Str::write(&mut w, &String::new());
        Str::write(&mut w, &String::new());
        w.write_varint(0);
        let original = w.into_vec();
```

```rust
    #[test]
    fn a_rejected_response_carries_no_container_list_down() {
        // Status 1 (error) with a list present: v1001 would not read it.
        let mut w = Writer::new();
        w.write_count(1);
        w.write_u8(1);
        w.write_varint(7);
        w.write_bool(true);
        w.write_bool(true);
        w.write_count(0);
        let body = w.into_vec();
```
