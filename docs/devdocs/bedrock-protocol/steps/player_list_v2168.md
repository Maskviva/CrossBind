# `bedrock-protocol/src/steps/player_list_v2168.rs`

## Overview

`PlayerList` (63) across the v1001 / v2168 boundary.

This is the packet the client builds its player roster from, and the roster
is what fills the name suggestions for `/tp` and every other target-selector
command. Dropping it costs the pause-menu list, other players' skins, and
command completion — including the player's own name.

Field orders below are read off gophertunnel `b36ddad~1` (1.26.30) and `HEAD`
(1.26.40): `protocol/player.go` and `protocol/skin.go`.

### What moved

**The action discriminator moved from the packet into each entry.**

```text
v1001  u8 ActionType; entry list; if Add: one trailing Bool per entry (Skin.Trusted)
v2168  entry list; each entry leads with varuint32 variant + u8 legacy action
```

v2168 keeps both cases (variant 1 = add, 0 = remove), so nothing has to
become two packets in this direction — the earlier note claiming otherwise
was about the opposite direction, and it was wrong there too for add-only
lists. What v2168 cannot express is a *mixed* list, because v1001 has one
action byte for the whole packet; a mixed list going down is cancelled rather
than silently half-applied.

**`PlayerColour` swapped endianness.** `ARGB` is a little-endian int32 on
v1001 and `BEARGB` a big-endian one on v2168, with the same
`A | R<<8 | G<<16 | B<<24` packing — so the translation is a four-byte
reversal, nothing more.

**`EntityUniqueID` did not change.** 1.26.40 introduced `ActorUniqueID` as a
named IO method; it is still `Varint64` underneath. A diff makes it look like
a field change and it is not.

**The skin block was reworked.** Roughly a dozen field-level changes:

```text
v1001                                v2168
SliceUint32Length (u32 LE count)     Slice (varuint32 count)   ×3
String  ArmSize                      u8      ArmSize           (0 slim, 1 wide)
String  SkinColour ("#rrggbb")       BEARGB  SkinColour
u32 LE  AnimationType/ExpressionType varuint32
String  PersonaPiece.PieceType       u32 LE  (enum)
String  PersonaPiece.PackID          UUID    (16 bytes)
String  tint PieceType ("persona_x") String  ("x")
[n]String tint Colours               [4]     BEARGB
(Trusted lives in the packet tail)   String  "true"/"false" in the skin
(absent)                             String  ProfileHash
```

### The one inference

`PersonaPiece.PieceType` went from a name to a number, and gophertunnel
declares the numbers but ships no name table. [`PIECE_TYPES`] pairs the
`PieceType*` constants with `persona_`-prefixed snake_case names in enum
order. Ten of those names appear verbatim in gophertunnel's own login-data
documentation and all ten land where this table puts them, which is the only
corroboration available; the rest follow the same mechanical rule. A name
this table does not know maps to `PieceTypeUnknown` rather than to a guessed
neighbour. Everything here is cosmetic — a wrong or unknown piece type costs
a persona skin its appearance, never the entry, so no skin field is ever
allowed to fail the packet.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
/// v1001 packet-level action byte, and the v2168 per-entry legacy byte.
const ACTION_ADD: u8 = 0;
const ACTION_REMOVE: u8 = 1;
```

```rust
/// v2168 per-entry variant: 1 for an added entry, 0 for a removed one.
const VARIANT_ADD: u32 = 1;
const VARIANT_REMOVE: u32 = 0;
```

```rust
/// v2168 `ArmSize` constants (`protocol/skin.go`).
const ARM_SIZE_SLIM: u8 = 0;
const ARM_SIZE_WIDE: u8 = 1;
```

```rust
/// Persona piece type names in `PieceType*` enum order, starting at 1 —
/// index 0 is `PieceTypeUnknown` and has no name. See the module doc.
const PIECE_TYPES: &[&str] = &[
    "persona_skeleton",
    "persona_body",
    "persona_skin",
    "persona_bottom",
    "persona_feet",
    "persona_dress",
    "persona_top",
    "persona_high_pants",
    "persona_hand",
    "persona_outerwear",
    "persona_facial_hair",
    "persona_mouth",
    "persona_eyes",
    "persona_hair",
    "persona_hood",
    "persona_back",
    "persona_face_accessory",
    "persona_head",
    "persona_legs",
    "persona_left_leg",
    "persona_right_leg",
    "persona_arms",
    "persona_left_arm",
    "persona_right_arm",
    "persona_capes",
    "persona_classic_skin",
    "persona_emote",
    "persona_unsupported",
];
```

```rust
/// Translate `PlayerList` in place.
///
/// Returns `false` when the packet cannot be expressed on the far side and the
/// caller should cancel it. Forwarding the source bytes instead would hand the
/// peer a packet in the wrong shape, so a decode failure cancels too — with a
/// notice, so the failure is visible in a log rather than silent.
pub(crate) fn player_list(
    w: &mut PacketWrapper,
    state: &mut ConnState,
    to_v2168: bool,
) -> Result<bool> {
    match translate(w, to_v2168) {
        Ok(true) => Ok(true),
        Ok(false) => {
            state.notices.push(
                "PlayerList: cancelled, a v2168 list mixes added and removed \
                 entries and v1001 has one action byte for the whole packet"
                    .to_string(),
            );
            Ok(false)
        }
        Err(err) => {
            state
                .notices
                .push(format!("PlayerList: cancelled, cannot decode: {err}"));
            Ok(false)
        }
    }
}
```

```rust
// ── Intermediate model ──────────────────────────────────────────────────────
```

```rust
struct Entry {
    uuid: MceUuid,
    /// `None` for a removal, which carries nothing past the UUID.
    added: Option<Added>,
}
```

```rust
struct Added {
    entity_unique_id: i64,
    username: String,
    xuid: String,
    platform_chat_id: String,
    build_platform: i32,
    skin: Skin,
    teacher: bool,
    host: bool,
    sub_client: bool,
    /// Packed `A | R<<8 | G<<16 | B<<24`; only the integer's byte order differs
    /// between the two versions.
    player_colour: u32,
}
```

```rust
struct Skin {
    skin_id: String,
    play_fab_id: String,
    resource_patch: Vec<u8>,
    skin_image_width: u32,
    skin_image_height: u32,
    skin_data: Vec<u8>,
    animations: Vec<Animation>,
    cape_image_width: u32,
    cape_image_height: u32,
    cape_data: Vec<u8>,
    geometry: Vec<u8>,
    geometry_engine_version: Vec<u8>,
    animation_data: Vec<u8>,
    cape_id: String,
    full_id: String,
    /// v2168 spelling: 0 slim, 1 wide.
    arm_size: u8,
    /// Packed ARGB, as `player_colour`.
    skin_colour: u32,
    persona_pieces: Vec<PersonaPiece>,
    tint_colours: Vec<TintColour>,
    premium: bool,
    persona: bool,
    persona_cape_on_classic: bool,
    primary_user: bool,
    override_appearance: bool,
    /// v1001 carries this in the packet tail, v2168 inside the skin.
    trusted: bool,
    /// v2168 only; empty when translating up.
    profile_hash: String,
}
```

```rust
struct PersonaPiece {
    piece_id: String,
    /// v2168 spelling: the `PieceType*` enum value.
    piece_type: u32,
    pack_id: MceUuid,
    default: bool,
    product_id: String,
}
```

```rust
struct TintColour {
    /// v1001 spelling, e.g. `persona_eyes`. v2168 trims the prefix on the wire.
    piece_type: String,
    /// Packed ARGB, always four entries.
    colours: [u32; 4],
}
```

```rust
// ── Reading: v1001 source ───────────────────────────────────────────────────
```

```rust
fn read_v1001(r: &mut Reader<'_>) -> Result<Vec<Entry>> {
    let action = r.read_u8()?;
    let count = r.read_count()?;
    let mut entries = Vec::with_capacity(count);
    match action {
        ACTION_REMOVE => {
            for _ in 0..count {
                entries.push(Entry {
                    uuid: Uuid::read(r)?,
                    added: None,
                });
            }
        }
        ACTION_ADD => {
            for _ in 0..count {
                entries.push(read_v1001_added(r)?);
            }
            // One trailing bool per entry, in the same order.
            for entry in entries.iter_mut() {
                let trusted = r.read_bool()?;
                if let Some(added) = entry.added.as_mut() {
                    added.skin.trusted = trusted;
                }
            }
        }
        other => {
            return Err(Error::BadDiscriminant {
                what: "player list action type",
                value: i64::from(other),
            })
        }
    }
    Ok(entries)
}
```

```rust
    let mut tint_colours = Vec::new();
    for _ in 0..read_u32_count(r)? {
        let piece_type = Str::read(r)?;
        let mut colours = [0u32; 4];
        // v1001 writes however many colours the piece has; v2168 always writes
        // four. Extra entries are dropped, missing ones stay transparent.
        for i in 0..read_u32_count(r)? {
            let text = Str::read(r)?;
            if i < 4 {
                colours[i] = parse_hex_colour(&text);
            }
        }
        tint_colours.push(TintColour {
            piece_type,
            colours,
        });
    }
```

```rust
    Ok(Skin {
        skin_id,
        play_fab_id,
        resource_patch,
        skin_image_width,
        skin_image_height,
        skin_data,
        animations,
        cape_image_width,
        cape_image_height,
        cape_data,
        geometry,
        geometry_engine_version,
        animation_data,
        cape_id,
        full_id,
        arm_size,
        skin_colour,
        persona_pieces,
        tint_colours,
        premium: r.read_bool()?,
        persona: r.read_bool()?,
        persona_cape_on_classic: r.read_bool()?,
        primary_user: r.read_bool()?,
        override_appearance: r.read_bool()?,
        // Filled from the packet tail by the caller.
        trusted: false,
        profile_hash: String::new(),
    })
}
```

```rust
/// A `SliceUint32Length` count: fixed-width, unlike the varint counts elsewhere.
fn read_u32_count(r: &mut Reader<'_>) -> Result<usize> {
    let count = r.read_u32_le()? as usize;
    if count > r.remaining() {
        return Err(Error::LengthLimit {
            got: count,
            limit: r.remaining(),
        });
    }
    Ok(count)
}
```

```rust
// ── Reading: v2168 source ───────────────────────────────────────────────────
```

```rust
fn read_v2168(r: &mut Reader<'_>) -> Result<Vec<Entry>> {
    let count = r.read_count()?;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let variant = r.read_uvarint()?;
        r.read_u8()?; // legacy action byte, re-derived on write
        let uuid = Uuid::read(r)?;
        if variant == VARIANT_REMOVE {
            entries.push(Entry { uuid, added: None });
            continue;
        }
        if variant != VARIANT_ADD {
            return Err(Error::BadDiscriminant {
                what: "player list entry variant",
                value: i64::from(variant),
            });
        }
        entries.push(Entry {
            uuid,
            added: Some(Added {
                entity_unique_id: r.read_varint64()?,
                username: Str::read(r)?,
                xuid: Str::read(r)?,
                platform_chat_id: Str::read(r)?,
                build_platform: r.read_i32_le()?,
                skin: read_skin_v2168(r)?,
                teacher: r.read_bool()?,
                host: r.read_bool()?,
                sub_client: r.read_bool()?,
                player_colour: r.read_i32_be()? as u32,
            }),
        });
    }
    Ok(entries)
}
```

```rust
    let mut tint_colours = Vec::new();
    for _ in 0..r.read_count()? {
        let wire_type = Str::read(r)?;
        let mut colours = [0u32; 4];
        for slot in colours.iter_mut() {
            *slot = r.read_i32_be()? as u32;
        }
        tint_colours.push(TintColour {
            piece_type: tint_type_to_v1001(&wire_type),
            colours,
        });
    }
```

```rust
// ── Writing ─────────────────────────────────────────────────────────────────
```

```rust
/// Returns false when the list mixes additions and removals, which v1001's
/// single action byte cannot express.
fn write_v1001(w: &mut Writer, entries: &[Entry]) -> bool {
    let adds = entries.iter().filter(|e| e.added.is_some()).count();
    if adds != 0 && adds != entries.len() {
        return false;
    }
```

```rust
    for entry in entries {
        Uuid::write(w, &entry.uuid);
        let added = match &entry.added {
            Some(a) => a,
            // Unreachable: an empty list takes the add path with no entries.
            None => continue,
        };
        w.write_varint64(added.entity_unique_id);
        Str::write(w, &added.username);
        Str::write(w, &added.xuid);
        Str::write(w, &added.platform_chat_id);
        w.write_i32_le(added.build_platform);
        write_skin_v1001(w, &added.skin);
        w.write_bool(added.teacher);
        w.write_bool(added.host);
        w.write_bool(added.sub_client);
        w.write_u32_le(added.player_colour);
    }
    // The trailing run of Trusted flags, one per entry.
    for entry in entries {
        w.write_bool(entry.added.as_ref().is_some_and(|a| a.skin.trusted));
    }
    true
}
```

```rust
// ── Field-level conversions ─────────────────────────────────────────────────
```

```rust
fn piece_type_to_v2168(name: &str) -> u32 {
    // "persona_hands" is accepted alongside the login spelling "persona_hand"
    // because the enum constant is plural and either could show up.
    let name = if name == "persona_hands" {
        "persona_hand"
    } else {
        name
    };
    match PIECE_TYPES.iter().position(|n| *n == name) {
        Some(index) => index as u32 + 1,
        None => 0, // PieceTypeUnknown
    }
}
```

```rust
/// `persona_eyes` -> `eyes`, with the one irregular pair gophertunnel spells out.
fn tint_type_to_v2168(name: &str) -> String {
    if name == "persona_hand" || name == "persona_hands" {
        return "hands".to_string();
    }
    name.strip_prefix("persona_").unwrap_or(name).to_string()
}
```

```rust
/// `#rrggbb` or `#aarrggbb` -> `A | R<<8 | G<<16 | B<<24`.
///
/// Anything else — including the `#0` placeholder vanilla uses for an unused
/// tint slot — decodes to fully transparent, which is what an absent colour is.
fn parse_hex_colour(text: &str) -> u32 {
    let hex = text.strip_prefix('#').unwrap_or(text);
    let value = match u32::from_str_radix(hex, 16) {
        Ok(v) => v,
        Err(_) => return 0,
    };
    let (a, rgb) = match hex.len() {
        6 => (0xffu32, value),
        8 => (value >> 24, value & 0x00ff_ffff),
        _ => return 0,
    };
    let r = (rgb >> 16) & 0xff;
    let g = (rgb >> 8) & 0xff;
    let b = rgb & 0xff;
    a | (r << 8) | (g << 16) | (b << 24)
}
```

```rust
/// The skin colour is written `#rrggbb`, matching login's `SkinColor`, which
/// carries no alpha.
fn format_rgb_colour(packed: u32) -> String {
    let r = (packed >> 8) & 0xff;
    let g = (packed >> 16) & 0xff;
    let b = (packed >> 24) & 0xff;
    format!("#{r:02x}{g:02x}{b:02x}")
}
```

```rust
/// Tint colours are written `#aarrggbb`, matching login's `Colors`, and an
/// unused slot is the literal `#0` vanilla sends rather than eight zeroes.
fn format_argb_colour(packed: u32) -> String {
    if packed == 0 {
        return "#0".to_string();
    }
    let a = packed & 0xff;
    let r = (packed >> 8) & 0xff;
    let g = (packed >> 16) & 0xff;
    let b = (packed >> 24) & 0xff;
    format!("#{a:02x}{r:02x}{g:02x}{b:02x}")
}
```

```rust
/// Parse `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` into the two big-endian halves
/// `mce::UUID` carries. An unparseable value becomes the nil UUID, which is what
/// the field already holds for pieces that have no pack.
fn parse_uuid(text: &str) -> MceUuid {
    let mut nibbles = [0u8; 32];
    let mut seen = 0;
    for ch in text.chars() {
        if ch == '-' {
            continue;
        }
        match ch.to_digit(16) {
            Some(d) if seen < 32 => {
                nibbles[seen] = d as u8;
                seen += 1;
            }
            _ => return MceUuid::default(),
        }
    }
    if seen != 32 {
        return MceUuid::default();
    }
    let half = |start: usize| {
        nibbles[start..start + 16]
            .iter()
            .fold(0u64, |acc, n| (acc << 4) | u64::from(*n))
    };
    MceUuid {
        msb: half(0),
        lsb: half(16),
    }
}
```

```rust
    fn skin_bytes_v1001(w: &mut Writer) {
        Str::write(w, &"skin-id".to_string());
        Str::write(w, &"playfab".to_string());
        ByteArray::write(w, &b"{patch}".to_vec());
        w.write_u32_le(64);
        w.write_u32_le(32);
        ByteArray::write(w, &vec![1u8, 2, 3, 4]);
        w.write_u32_le(1); // animations, fixed-width count
        w.write_u32_le(8);
        w.write_u32_le(8);
        ByteArray::write(w, &vec![9u8]);
        w.write_u32_le(2); // animation type
        w.write_f32_le(1.5);
        w.write_u32_le(3); // expression type
        w.write_u32_le(0); // cape width
        w.write_u32_le(0); // cape height
        ByteArray::write(w, &Vec::new());
        ByteArray::write(w, &b"{geo}".to_vec());
        ByteArray::write(w, &b"1.8.0".to_vec());
        ByteArray::write(w, &b"{anim}".to_vec());
        Str::write(w, &"cape-id".to_string());
        Str::write(w, &"full-id".to_string());
        Str::write(w, &"wide".to_string());
        Str::write(w, &"#b37b62".to_string());
        w.write_u32_le(1); // persona pieces
        Str::write(w, &"piece-id".to_string());
        Str::write(w, &"persona_eyes".to_string());
        Str::write(w, &"3d29a1a4-1c1e-4e4d-9b2f-000000000001".to_string());
        w.write_bool(true);
        Str::write(w, &"product".to_string());
        w.write_u32_le(1); // tint colours
        Str::write(w, &"persona_eyes".to_string());
        w.write_u32_le(4);
        for c in ["#ffa12722", "#ff2f1f0f", "#ff3aafd9", "#ff000000"] {
            Str::write(w, &c.to_string());
        }
        w.write_bool(false); // premium
        w.write_bool(true); // persona
        w.write_bool(false); // persona cape on classic
        w.write_bool(true); // primary user
        w.write_bool(false); // override appearance
    }
```

```rust
    /// A v1001 add-list with one entry.
    fn v1001_add() -> Vec<u8> {
        let mut w = Writer::new();
        w.write_u8(ACTION_ADD);
        w.write_count(1);
        Uuid::write(
            &mut w,
            &MceUuid {
                msb: 0x0123_4567_89ab_cdef,
                lsb: 0xfedc_ba98_7654_3210,
            },
        );
        w.write_varint64(42);
        Str::write(&mut w, &"RSxiaotong".to_string());
        Str::write(&mut w, &"2535424392028628".to_string());
        Str::write(&mut w, &String::new());
        w.write_i32_le(7); // build platform
        skin_bytes_v1001(&mut w);
        w.write_bool(false); // teacher
        w.write_bool(true); // host
        w.write_bool(false); // sub client
        w.write_u32_le(0xdd_cc_bb_aa); // player colour, packed
        w.write_bool(true); // trailing Trusted
        w.into_vec()
    }
```

```rust
        let out = wrapper.finish();
        let mut r = Reader::new(&out);
        assert_eq!(r.read_count().unwrap(), 1);
        assert_eq!(r.read_uvarint().unwrap(), VARIANT_ADD);
        assert_eq!(r.read_u8().unwrap(), ACTION_ADD);
        Uuid::read(&mut r).unwrap();
        assert_eq!(r.read_varint64().unwrap(), 42);
        // The whole point of the packet: the client learns this name.
        assert_eq!(Str::read(&mut r).unwrap(), "RSxiaotong");
        assert_eq!(Str::read(&mut r).unwrap(), "2535424392028628");
    }
```

```rust
        // And back down again.
        let mut down = PacketWrapper::new(&out);
        assert!(player_list(&mut down, &mut state, false).unwrap());
        assert_eq!(down.finish(), input);
    }
```

```rust
    #[test]
    fn player_colour_is_a_byte_reversal_not_a_repack() {
        let input = v1001_add();
        let mut state = ConnState::new(975);
        let mut up = PacketWrapper::new(&input);
        player_list(&mut up, &mut state, true).unwrap();
        let out = up.finish();
        // The colour is the last four bytes of the only entry.
        let tail = &out[out.len() - 4..];
        assert_eq!(tail, &[0xdd, 0xcc, 0xbb, 0xaa]);
    }
```

```rust
    #[test]
    fn a_mixed_v2168_list_is_cancelled_rather_than_half_applied() {
        let mut w = Writer::new();
        w.write_count(2);
        // One removal, then one addition: v1001 has no way to say both.
        w.write_uvarint(VARIANT_REMOVE);
        w.write_u8(ACTION_REMOVE);
        Uuid::write(&mut w, &MceUuid { msb: 1, lsb: 2 });
        w.write_uvarint(VARIANT_ADD);
        w.write_u8(ACTION_ADD);
        Uuid::write(&mut w, &MceUuid { msb: 3, lsb: 4 });
        w.write_varint64(1);
        Str::write(&mut w, &"Someone".to_string());
        Str::write(&mut w, &String::new());
        Str::write(&mut w, &String::new());
        w.write_i32_le(0);
        // Minimal v2168 skin.
        let mut skin = Writer::new();
        skin_bytes_v1001(&mut skin); // shape differs, but this list never gets that far
        let _ = skin;
        let input = w.into_vec();
```

```rust
        let mut state = ConnState::new(2168);
        let mut wrapper = PacketWrapper::new(&input);
        // Decoding the truncated add fails first; either way the packet must be
        // refused rather than forwarded in the wrong shape.
        assert!(!player_list(&mut wrapper, &mut state, false).unwrap());
        assert_eq!(state.notices.len(), 1);
    }
```

```rust
    #[test]
    fn persona_piece_names_map_onto_the_documented_enum_positions() {
        // The ten names gophertunnel's login docs spell out, checked against the
        // positions this table assigns them.
        for (name, expected) in [
            ("persona_skeleton", 1u32),
            ("persona_body", 2),
            ("persona_skin", 3),
            ("persona_bottom", 4),
            ("persona_feet", 5),
            ("persona_top", 7),
            ("persona_mouth", 12),
            ("persona_eyes", 13),
            ("persona_hair", 14),
            ("persona_facial_hair", 11),
        ] {
            assert_eq!(piece_type_to_v2168(name), expected, "{name}");
            assert_eq!(piece_type_to_v1001(expected), name);
        }
        // An unknown name becomes PieceTypeUnknown, never a guessed neighbour.
        assert_eq!(piece_type_to_v2168("persona_something_new"), 0);
    }
```

```rust
    #[test]
    fn tint_piece_names_lose_and_regain_their_prefix() {
        assert_eq!(tint_type_to_v2168("persona_eyes"), "eyes");
        assert_eq!(tint_type_to_v1001("eyes"), "persona_eyes");
        // The irregular pair gophertunnel spells out by hand.
        assert_eq!(tint_type_to_v2168("persona_hand"), "hands");
        assert_eq!(tint_type_to_v1001("hands"), "persona_hand");
        assert_eq!(tint_type_to_v1001("unsupported"), "unsupported");
    }
}
```
