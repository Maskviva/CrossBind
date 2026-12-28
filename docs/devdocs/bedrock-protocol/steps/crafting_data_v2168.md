# `bedrock-protocol/src/steps/crafting_data_v2168.rs`

## Overview

`CraftingData` (52) across the v1001 / v2168 boundary.

Three separate changes stack up in this packet, and they are easy to mistake
for one. Field orders below are read off gophertunnel `b36ddad~1`
(`protocol/recipe.go`, 1.26.30) and `HEAD` (1.26.40).

**1. The recipe list became eight typed vectors.**

```text
v1001  varuint32 count, each: varint32 recipeType + body
v2168  Shaped, Shapeless, Multi, UserDataShapeless, ShapelessChemistry,
       ShapedChemistry, SmithingTransform, SmithingTrim — each its own
       length-prefixed vector, in that order
```

The `recipeType` discriminants are **not** dense. `recipe.go` declares them
with `iota` and two blank slots where furnace / furnace-data used to sit, so
the run is 0, 1, 4, 5, 6, 7, 8, 9 — not 0..7. Reading them as dense sends
every multi/shulker/chemistry/smithing recipe down the wrong parser, and the
first one of those desyncs the rest of the packet.

**2. Ingredients became nominal.**

```text
v1001  u8 type; body; varint32 Count
         1 Default:      i16 NetworkID, [i16 Meta if NetworkID != 0]
         4 Deferred:     String Name, i16 Meta
v2168  varuint32 variant; body; varint32 Count
         0 Invalid:      varint32 aux (32767)
         1 Default:      String kind ("name"|"molang"|"item_tag"), then
                         "name": String Name, varint32 Meta
```

Note this is *not* the descriptor form used by item stack requests — that one
carries a redundant `u8` legacy id after the variant and a `u16` count. Recipes
use `Reader.ItemDescriptorCount`, which has neither. Turning a numeric id into
a name needs the server's item registry, which is why this borrows
`ConnState`'s `item_ids` / `item_names` (cached from `ItemRegistry` 162, which
the server sends earlier in the spawn sequence).

**3. `RecipeUnlockRequirement` gained an outer `Optional` and widened.**

```text
v1001  u8 Context;      if Context == 0 { ingredient slice }
v2168  bool set; if set { varint32 Context, bool present,
                          if present { ingredient slice } }
```

Plus one easy-to-miss detail: a shaped recipe's input slice is
`FuncSliceOfLen(Width*Height)` on v1001 — **no length prefix** — and a plain
length-prefixed `FuncSlice` on v2168.

### Failure policy

An ingredient the registry cannot name is a *recipe*-level failure, not a
packet-level one: that recipe is left out and the rest are sent. Dropping the
whole packet costs the client every recipe it has, which is the bug this
handler exists to fix. Only losing structural sync — a bad discriminant, a
truncated body — cancels the packet, because past that point nothing decoded
can be trusted.

The tail (potion recipes, potion container changes, material reducers, the
clear flag) is byte-identical on both versions, so it is copied verbatim
rather than re-encoded. `PotionRecipe`, `PotionContainerChangeRecipe` and
`MaterialReducer` are unchanged between the two commits.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// v1001 `recipeType` discriminants (`protocol/recipe.go`). Slots 2 and 3 are
/// the blanks left by furnace and furnace-data.
const TYPE_SHAPELESS: i32 = 0;
const TYPE_SHAPED: i32 = 1;
const TYPE_MULTI: i32 = 4;
const TYPE_USER_DATA_SHAPELESS: i32 = 5;
const TYPE_SHAPELESS_CHEMISTRY: i32 = 6;
const TYPE_SHAPED_CHEMISTRY: i32 = 7;
const TYPE_SMITHING_TRANSFORM: i32 = 8;
const TYPE_SMITHING_TRIM: i32 = 9;
```

```rust
/// v1001 `ItemDescriptor` type ids. v2168 kept 0..3 and dropped 4 and 5.
const DESC_INVALID: u8 = 0;
const DESC_DEFAULT: u8 = 1;
const DESC_MOLANG: u8 = 2;
const DESC_ITEM_TAG: u8 = 3;
const DESC_DEFERRED: u8 = 4;
const DESC_COMPLEX_ALIAS: u8 = 5;
```

```rust
/// The filler `Varint32` v2168 writes after an invalid or tag descriptor. The
/// reader discards it; gophertunnel's writer always emits this value.
const DESCRIPTOR_AUX: i32 = 32767;
```

```rust
/// Refuse a shaped recipe claiming a grid larger than this. `Width * Height` is
/// the ingredient count and carries no length prefix on v1001, so a corrupt
/// dimension would otherwise drive an unbounded read.
const MAX_GRID: i64 = 1024;
```

```rust
/// Translate `CraftingData` in place.
///
/// Returns `false` when the packet could not be decoded at all and the caller
/// should cancel it. Recipes that survive decoding but cannot be expressed on
/// the far side are dropped individually and reported through `state.notices`.
pub(crate) fn crafting_data(
    w: &mut PacketWrapper,
    state: &mut ConnState,
    to_v2168: bool,
) -> Result<bool> {
    // Moved out and back so the tables can be borrowed while `state` is also
    // mutable for notices.
    let names = std::mem::take(&mut state.item_ids);
    let ids = std::mem::take(&mut state.item_names);
    let result = translate(w, &names, &ids, to_v2168);
    state.item_ids = names;
    state.item_names = ids;
```

```rust
    match result {
        Ok(report) => {
            if report.skipped > 0 {
                state.notices.push(format!(
                    "CraftingData: {} of {} recipes dropped (ingredient not in item registry)",
                    report.skipped, report.total,
                ));
            }
            Ok(true)
        }
        Err(err) => {
            // Forwarding the source bytes would hand the client a packet in the
            // wrong shape, so this cancels instead. The notice is what makes the
            // difference visible in a log.
            state
                .notices
                .push(format!("CraftingData: cancelled, cannot decode: {err}"));
            Ok(false)
        }
    }
}
```

```rust
/// Read `w` as the source version and rebuild it as the destination version.
fn translate(
    w: &mut PacketWrapper,
    names: &HashMap<String, i32>,
    ids: &HashMap<i32, String>,
    to_v2168: bool,
) -> Result<Report> {
    let ctx = Ctx {
        to_v2168,
        names,
        ids,
    };
    let recipes = if to_v2168 {
        read_v1001_list(w.reader(), &ctx)?
    } else {
        read_v2168_vectors(w.reader(), &ctx)?
    };
```

```rust
    // Everything after the recipe section is version-invariant.
    let tail = w.reader().read_remaining().to_vec();
```

```rust
/// Direction plus the two registry views, so the read/write helpers take one
/// argument instead of three.
struct Ctx<'a> {
    /// True when the destination is v2168 (and therefore the source is v1001).
    to_v2168: bool,
    /// Item name -> network id.
    names: &'a HashMap<String, i32>,
    /// Network id -> item name.
    ids: &'a HashMap<i32, String>,
}
```

```rust
// ── Intermediate model ──────────────────────────────────────────────────────
```

```rust
/// v2168 wraps the requirement in an `Optional`; v1001 has no absent form, so
/// an absent one decodes to the zero value the peer's own decoder would leave
/// behind — context 0 with no ingredients.
struct Unlock {
    present: bool,
    context: i32,
    /// The wire bool that guards the ingredient slice. gophertunnel derives it
    /// from `Context == 0` when writing but honours the wire when reading, so it
    /// is carried rather than recomputed.
    has_ingredients: bool,
    ingredients: Vec<IngredientCount>,
}
```

```rust
/// One ingredient, in whichever identity the source version spelled it. `Item`
/// keeps both slots because the registry may resolve either way; a descriptor
/// with neither cannot be written to the destination.
enum Ingredient {
    Invalid,
    Item {
        id: Option<i32>,
        name: Option<String>,
        meta: i32,
    },
    MoLang {
        expression: String,
        version: i16,
    },
    ItemTag {
        tag: String,
    },
    /// v1001 only. 1.26.40 deleted the variant, so these cannot be upgraded.
    ComplexAlias {
        name: String,
    },
}
```

```rust
/// A recipe that decoded cleanly but has no spelling on the destination version.
struct Unrepresentable;
```

```rust
// ── Reading: v1001 source ───────────────────────────────────────────────────
```

```rust
// ── Reading: v2168 source ───────────────────────────────────────────────────
```

```rust
// ── Reading: recipe bodies (shared shape, version-specific details) ─────────
```

```rust
fn read_shaped(r: &mut Reader<'_>, ctx: &Ctx<'_>) -> Result<Shaped> {
    let recipe_id = Str::read(r)?;
    let width = r.read_varint()?;
    let height = r.read_varint()?;
    let inputs = if ctx.to_v2168 {
        // v1001: the ingredient count is Width * Height, with no prefix.
        let cells = i64::from(width) * i64::from(height);
        if !(0..=MAX_GRID).contains(&cells) {
            return Err(Error::Invalid("shaped recipe grid out of range"));
        }
        let mut v = Vec::with_capacity(cells as usize);
        for _ in 0..cells {
            v.push(read_ingredient(r, ctx)?);
        }
        v
    } else {
        read_ingredient_slice(r, ctx)?
    };
    Ok(Shaped {
        recipe_id,
        width,
        height,
        inputs,
        outputs: read_output_slice(r, ctx)?,
        uuid: Uuid::read(r)?,
        block: Str::read(r)?,
        priority: r.read_varint()?,
        assume_symmetry: r.read_bool()?,
        unlock: read_unlock(r, ctx)?,
        network_id: r.read_uvarint()?,
    })
}
```

```rust
fn read_unlock(r: &mut Reader<'_>, ctx: &Ctx<'_>) -> Result<Unlock> {
    if ctx.to_v2168 {
        // v1001: `Single(RecipeUnlockRequirement)` — no outer optional, and
        // Context is a byte.
        let context = i32::from(r.read_u8()?);
        let has_ingredients = context == 0;
        let ingredients = if has_ingredients {
            read_ingredient_slice(r, ctx)?
        } else {
            Vec::new()
        };
        return Ok(Unlock {
            present: true,
            context,
            has_ingredients,
            ingredients,
        });
    }
    // v2168: `OptionalMarshaler`, then the body's own present flag.
    if !r.read_bool()? {
        return Ok(Unlock {
            present: false,
            context: 0,
            has_ingredients: false,
            ingredients: Vec::new(),
        });
    }
    let context = r.read_varint()?;
    let has_ingredients = r.read_bool()?;
    let ingredients = if has_ingredients {
        read_ingredient_slice(r, ctx)?
    } else {
        Vec::new()
    };
    Ok(Unlock {
        present: true,
        context,
        has_ingredients,
        ingredients,
    })
}
```

```rust
fn read_ingredient_v1001(r: &mut Reader<'_>) -> Result<Ingredient> {
    Ok(match r.read_u8()? {
        DESC_INVALID => Ingredient::Invalid,
        DESC_DEFAULT => {
            let id = i32::from(r.read_i16_le()?);
            // The metadata field is only present for a non-zero id.
            let meta = if id != 0 {
                i32::from(r.read_i16_le()?)
            } else {
                0
            };
            Ingredient::Item {
                id: Some(id),
                name: None,
                meta,
            }
        }
        DESC_MOLANG => Ingredient::MoLang {
            expression: Str::read(r)?,
            version: i16::from(r.read_u8()?),
        },
        DESC_ITEM_TAG => Ingredient::ItemTag { tag: Str::read(r)? },
        DESC_DEFERRED => {
            // Name plus metadata: the same information v2168 spells as "name",
            // so this upgrades without touching the registry.
            let name = Str::read(r)?;
            Ingredient::Item {
                id: None,
                name: Some(name),
                meta: i32::from(r.read_i16_le()?),
            }
        }
        DESC_COMPLEX_ALIAS => Ingredient::ComplexAlias { name: Str::read(r)? },
        other => {
            return Err(Error::BadDiscriminant {
                what: "item descriptor type",
                value: i64::from(other),
            })
        }
    })
}
```

```rust
fn read_ingredient_v2168(r: &mut Reader<'_>) -> Result<Ingredient> {
    let variant = r.read_uvarint()?;
    if variant == u32::from(DESC_INVALID) {
        r.read_varint()?; // filler
        return Ok(Ingredient::Invalid);
    }
    if variant != u32::from(DESC_DEFAULT) {
        return Err(Error::BadDiscriminant {
            what: "item descriptor variant",
            value: i64::from(variant),
        });
    }
    // Everything non-invalid arrives under variant 1 and is discriminated by a
    // name string instead.
    let kind = Str::read(r)?;
    Ok(match kind.as_str() {
        "name" => Ingredient::Item {
            id: None,
            name: Some(Str::read(r)?),
            meta: r.read_varint()?,
        },
        "molang" => Ingredient::MoLang {
            expression: Str::read(r)?,
            version: r.read_i16_le()?,
        },
        "item_tag" => {
            let tag = Str::read(r)?;
            r.read_varint()?; // filler
            Ingredient::ItemTag { tag }
        }
        _ => return Err(Error::Invalid("unknown item descriptor kind")),
    })
}
```

```rust
// ── Writing ─────────────────────────────────────────────────────────────────
```

```rust
/// Encode each entry into its own buffer first: a recipe that turns out to be
/// unrepresentable must not leave a partial body behind, and the count prefix
/// has to reflect the survivors.
fn write_vec<T>(
    out: &mut Writer,
    items: &[T],
    ctx: &Ctx<'_>,
    skipped: &mut usize,
    encode: fn(&T, &Ctx<'_>) -> Result<Emit<Vec<u8>>>,
) -> Result<()> {
    let mut bodies = Vec::with_capacity(items.len());
    for item in items {
        match encode(item, ctx)? {
            Ok(bytes) => bodies.push(bytes),
            Err(Unrepresentable) => *skipped += 1,
        }
    }
    out.write_count(bodies.len());
    for body in &bodies {
        out.write_bytes(body);
    }
    Ok(())
}
```

```rust
    // Bucketing loses the server's original ordering. Recipes are addressed by
    // their network id, so the order carries no meaning.
    collect(&mut tagged, TYPE_SHAPED, &r.shaped, ctx, &mut skipped, encode_shaped)?;
    collect(
        &mut tagged,
        TYPE_SHAPELESS,
        &r.shapeless,
        ctx,
        &mut skipped,
        encode_shapeless,
    )?;
    for m in &r.multi {
        let mut w = Writer::new();
        write_multi(&mut w, m);
        tagged.push((TYPE_MULTI, w.into_vec()));
    }
    collect(
        &mut tagged,
        TYPE_USER_DATA_SHAPELESS,
        &r.user_data_shapeless,
        ctx,
        &mut skipped,
        encode_shapeless,
    )?;
    collect(
        &mut tagged,
        TYPE_SHAPELESS_CHEMISTRY,
        &r.shapeless_chemistry,
        ctx,
        &mut skipped,
        encode_shapeless,
    )?;
    collect(
        &mut tagged,
        TYPE_SHAPED_CHEMISTRY,
        &r.shaped_chemistry,
        ctx,
        &mut skipped,
        encode_shaped,
    )?;
    collect(
        &mut tagged,
        TYPE_SMITHING_TRANSFORM,
        &r.smithing_transform,
        ctx,
        &mut skipped,
        encode_smithing_transform,
    )?;
    collect(
        &mut tagged,
        TYPE_SMITHING_TRIM,
        &r.smithing_trim,
        ctx,
        &mut skipped,
        encode_smithing_trim,
    )?;
```

```rust
fn encode_shaped(r: &Shaped, ctx: &Ctx<'_>) -> Result<Emit<Vec<u8>>> {
    // v1001 derives the ingredient count from the dimensions, so a mismatch
    // would silently truncate or overrun the next recipe.
    if !ctx.to_v2168 && i64::from(r.width) * i64::from(r.height) != r.inputs.len() as i64 {
        return Err(Error::Invalid(
            "shaped recipe ingredients do not match width times height",
        ));
    }
    let mut w = Writer::new();
    Str::write(&mut w, &r.recipe_id);
    w.write_varint(r.width);
    w.write_varint(r.height);
    if ctx.to_v2168 {
        if write_ingredient_slice(&mut w, &r.inputs, ctx)?.is_err() {
            return Ok(Err(Unrepresentable));
        }
    } else {
        for ingredient in &r.inputs {
            if write_ingredient(&mut w, ingredient, ctx)?.is_err() {
                return Ok(Err(Unrepresentable));
            }
        }
    }
    write_output_slice(&mut w, &r.outputs, ctx);
    Uuid::write(&mut w, &r.uuid);
    Str::write(&mut w, &r.block);
    w.write_varint(r.priority);
    w.write_bool(r.assume_symmetry);
    if write_unlock(&mut w, &r.unlock, ctx)?.is_err() {
        return Ok(Err(Unrepresentable));
    }
    w.write_uvarint(r.network_id);
    Ok(Ok(w.into_vec()))
}
```

```rust
fn write_unlock(w: &mut Writer, u: &Unlock, ctx: &Ctx<'_>) -> Result<Emit<()>> {
    if ctx.to_v2168 {
        w.write_bool(u.present);
        if !u.present {
            return Ok(Ok(()));
        }
        w.write_varint(u.context);
        w.write_bool(u.has_ingredients);
        if u.has_ingredients {
            return write_ingredient_slice(w, &u.ingredients, ctx);
        }
        return Ok(Ok(()));
    }
    // v1001 has no absent form and no inner flag: the ingredient slice follows
    // exactly when the context is zero.
    let context = if u.present { u.context } else { 0 };
    let byte = u8::try_from(context).map_err(|_| Error::Invalid("recipe unlock context"))?;
    w.write_u8(byte);
    if context == 0 {
        let ingredients: &[IngredientCount] = if u.has_ingredients {
            &u.ingredients
        } else {
            &[]
        };
        return write_ingredient_slice(w, ingredients, ctx);
    }
    Ok(Ok(()))
}
```

```rust
fn write_ingredient_slice(
    w: &mut Writer,
    items: &[IngredientCount],
    ctx: &Ctx<'_>,
) -> Result<Emit<()>> {
    // Encoded aside so an unrepresentable member leaves nothing behind.
    let mut body = Writer::new();
    for item in items {
        if write_ingredient(&mut body, item, ctx)?.is_err() {
            return Ok(Err(Unrepresentable));
        }
    }
    w.write_count(items.len());
    w.write_bytes(&body.into_vec());
    Ok(Ok(()))
}
```

```rust
fn write_ingredient_v2168(
    w: &mut Writer,
    d: &Ingredient,
    ids: &HashMap<i32, String>,
) -> Emit<()> {
    match d {
        Ingredient::Invalid => {
            w.write_uvarint(u32::from(DESC_INVALID));
            w.write_varint(DESCRIPTOR_AUX);
        }
        Ingredient::Item { id, name, meta } => {
            // A zero id is the numeric spelling of "no item", which v2168 says
            // with the invalid variant rather than a name.
            if name.is_none() && *id == Some(0) {
                w.write_uvarint(u32::from(DESC_INVALID));
                w.write_varint(DESCRIPTOR_AUX);
            } else {
                let resolved = match name {
                    Some(n) => n.clone(),
                    None => match id.and_then(|i| ids.get(&i)) {
                        Some(n) => n.clone(),
                        // No name for this id: the registry has not arrived, or
                        // the server sent an id it never registered. Either way
                        // there is nothing honest to write.
                        None => return Err(Unrepresentable),
                    },
                };
                w.write_uvarint(u32::from(DESC_DEFAULT));
                w.write_string("name");
                Str::write(w, &resolved);
                w.write_varint(*meta);
            }
        }
        Ingredient::MoLang {
            expression,
            version,
        } => {
            w.write_uvarint(u32::from(DESC_DEFAULT));
            w.write_string("molang");
            Str::write(w, expression);
            w.write_i16_le(*version);
        }
        Ingredient::ItemTag { tag } => {
            w.write_uvarint(u32::from(DESC_DEFAULT));
            w.write_string("item_tag");
            Str::write(w, tag);
            w.write_varint(DESCRIPTOR_AUX);
        }
        // 1.26.40 removed the variant outright.
        Ingredient::ComplexAlias { .. } => return Err(Unrepresentable),
    }
    Ok(())
}
```

```rust
    /// One v1001 shapeless recipe. Ingredient uses the v1001 numeric descriptor
    /// (type 1, i16 id, i16 meta since id != 0), unlock is `Context=1` (always
    /// unlocked, no ingredient table), and the tail is one empty potion/potion
    /// container/material-reducer list plus `ClearRecipes=false`.
    fn v1001_bytes() -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(1); // recipe count
        w.write_varint(TYPE_SHAPELESS);
        Str::write(&mut w, &"recipe:stone_from_iron".to_string());
        w.write_count(1); // inputs
        w.write_u8(DESC_DEFAULT);
        w.write_i16_le(9); // iron ingot
        w.write_i16_le(0); // meta
        w.write_varint(1); // ingredient count
        w.write_count(1); // outputs
        NetworkItemInstanceDescriptor::write(&mut w, &plain_output(5));
        Uuid::write(&mut w, &MceUuid::default());
        Str::write(&mut w, &"crafting_table".to_string());
        w.write_varint(0); // priority
        w.write_u8(1); // unlock context: always unlocked
        w.write_uvarint(7); // recipe network id
        w.write_count(0); // potion recipes
        w.write_count(0); // potion container recipes
        w.write_count(0); // material reducers
        w.write_bool(false); // clear recipes
        w.into_vec()
    }
```

```rust
        // Shaped vector: empty.
        assert_eq!(r.read_count().unwrap(), 0);
        // Shapeless vector: one entry.
        assert_eq!(r.read_count().unwrap(), 1);
        assert_eq!(Str::read(&mut r).unwrap(), "recipe:stone_from_iron");
        // Input slice length, then the one ingredient: variant, "name",
        // "minecraft:iron_ingot", meta 0, ingredient count 1.
        assert_eq!(r.read_count().unwrap(), 1); // input slice length
        assert_eq!(r.read_uvarint().unwrap(), u32::from(DESC_DEFAULT));
        assert_eq!(Str::read(&mut r).unwrap(), "name");
        assert_eq!(Str::read(&mut r).unwrap(), "minecraft:iron_ingot");
        assert_eq!(r.read_varint().unwrap(), 0); // meta
        assert_eq!(r.read_varint().unwrap(), 1); // ingredient count
    }
```

```rust
        // Translate up, then back down, and check the v1001 form matches.
        let mut up = PacketWrapper::new(&input);
        crafting_data(&mut up, &mut state, true).unwrap();
        let v2168_bytes = up.finish();
```

```rust
    #[test]
    fn unknown_ingredient_drops_only_that_recipe() {
        let mut state = state_with_registry();
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(TYPE_SHAPELESS);
        Str::write(&mut w, &"recipe:unknown".to_string());
        w.write_count(1);
        w.write_u8(DESC_DEFAULT);
        w.write_i16_le(999); // not in the registry
        w.write_i16_le(0);
        w.write_varint(1);
        w.write_count(0); // outputs
        Uuid::write(&mut w, &MceUuid::default());
        Str::write(&mut w, &"crafting_table".to_string());
        w.write_varint(0);
        w.write_u8(1);
        w.write_uvarint(1);
        w.write_count(0);
        w.write_count(0);
        w.write_count(0);
        w.write_bool(false);
        let input = w.into_vec();
```

```rust
        let out = wrapper.finish();
        let mut r = Reader::new(&out);
        assert_eq!(r.read_count().unwrap(), 0); // shaped
        assert_eq!(r.read_count().unwrap(), 0); // shapeless: the bad recipe is gone
    }
```

```rust
    #[test]
    fn recipe_type_discriminants_are_not_dense() {
        // The regression this whole rewrite exists for: iota in recipe.go skips
        // 2 and 3 (furnace, furnace-data), so Multi is 4, not 3.
        assert_eq!(TYPE_MULTI, 4);
        assert_eq!(TYPE_USER_DATA_SHAPELESS, 5);
        assert_eq!(TYPE_SHAPELESS_CHEMISTRY, 6);
        assert_eq!(TYPE_SHAPED_CHEMISTRY, 7);
        assert_eq!(TYPE_SMITHING_TRANSFORM, 8);
        assert_eq!(TYPE_SMITHING_TRIM, 9);
    }
```

```rust
    #[test]
    fn multi_recipe_round_trips_through_the_correct_vector() {
        // A Multi recipe (type 4) sent from v1001 must land in the Multi vector
        // (the third one) on the v2168 side, not be misread as UserDataShapeless.
        let mut state = state_with_registry();
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(TYPE_MULTI);
        Uuid::write(&mut w, &MceUuid::default());
        w.write_uvarint(42);
        w.write_count(0);
        w.write_count(0);
        w.write_count(0);
        w.write_bool(false);
        let input = w.into_vec();
```

```rust
        let out = wrapper.finish();
        let mut r = Reader::new(&out);
        assert_eq!(r.read_count().unwrap(), 0); // shaped
        assert_eq!(r.read_count().unwrap(), 0); // shapeless
        assert_eq!(r.read_count().unwrap(), 1); // multi: the recipe landed here
        Uuid::read(&mut r).unwrap();
        assert_eq!(r.read_uvarint().unwrap(), 42);
    }
```

```rust
    #[test]
    fn shaped_recipe_grid_has_no_length_prefix_on_v1001() {
        // Width * Height ingredients follow directly on v1001, with no count
        // prefix; v2168 adds one. Getting this backwards desyncs the packet.
        let mut state = state_with_registry();
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(TYPE_SHAPED);
        Str::write(&mut w, &"recipe:shaped".to_string());
        w.write_varint(2); // width
        w.write_varint(1); // height
        for _ in 0..2 {
            w.write_u8(DESC_DEFAULT);
            w.write_i16_le(5);
            w.write_i16_le(0);
            w.write_varint(1);
        }
        w.write_count(1); // outputs
        NetworkItemInstanceDescriptor::write(&mut w, &plain_output(5));
        Uuid::write(&mut w, &MceUuid::default());
        Str::write(&mut w, &"crafting_table".to_string());
        w.write_varint(0);
        w.write_bool(false); // assume symmetry
        w.write_u8(1); // unlock: always unlocked
        w.write_uvarint(3);
        w.write_count(0);
        w.write_count(0);
        w.write_count(0);
        w.write_bool(false);
        let input = w.into_vec();
```

```rust
        let out = wrapper.finish();
        let mut r = Reader::new(&out);
        assert_eq!(r.read_count().unwrap(), 1); // shaped: one recipe, cleanly parsed
        Str::read(&mut r).unwrap();
        assert_eq!(r.read_varint().unwrap(), 2); // width
        assert_eq!(r.read_varint().unwrap(), 1); // height
        assert_eq!(r.read_count().unwrap(), 2); // v2168 DOES prefix the count
    }
```

```rust
    #[test]
    fn unlock_requirement_absent_on_v1001_has_no_outer_flag() {
        // v1001 has no Optional wrapper around the unlock requirement at all;
        // this only exercises that the v1001 writer never emits one.
        let mut state = state_with_registry();
        let mut w = Writer::new();
        w.write_count(1);
        w.write_varint(TYPE_SHAPELESS);
        Str::write(&mut w, &"recipe:no_unlock".to_string());
        w.write_count(0); // inputs
        w.write_count(0); // outputs
        Uuid::write(&mut w, &MceUuid::default());
        Str::write(&mut w, &"crafting_table".to_string());
        w.write_varint(0);
        w.write_u8(2); // context: PlayerInWater (not None -> no ingredient table)
        w.write_uvarint(9);
        w.write_count(0);
        w.write_count(0);
        w.write_count(0);
        w.write_bool(false);
        let input = w.into_vec();
```

```rust
        let mut up = PacketWrapper::new(&input);
        crafting_data(&mut up, &mut state, true).unwrap();
        let v2168_bytes = up.finish();
        let mut r = Reader::new(&v2168_bytes);
        r.read_count().unwrap(); // shaped
        assert_eq!(r.read_count().unwrap(), 1); // shapeless
        Str::read(&mut r).unwrap();
        r.read_count().unwrap(); // inputs
        r.read_count().unwrap(); // outputs
        Uuid::read(&mut r).unwrap();
        Str::read(&mut r).unwrap();
        r.read_varint().unwrap(); // priority
        assert!(r.read_bool().unwrap(), "v2168 outer Optional must be present");
        assert_eq!(r.read_varint().unwrap(), 2); // context carried through
        assert!(!r.read_bool().unwrap(), "context != 0 means no ingredient table");
    }
```

```rust
    #[test]
    fn malformed_packet_is_cancelled_not_forwarded() {
        let mut state = state_with_registry();
        let input = vec![0xFFu8]; // a count that claims more bytes than exist
        let mut wrapper = PacketWrapper::new(&input);
        let ok = crafting_data(&mut wrapper, &mut state, true).unwrap();
        assert!(!ok, "an undecodable packet must be reported as cancel, not forwarded");
        assert!(state.notices.iter().any(|n| n.contains("cannot decode")));
    }
}
```
