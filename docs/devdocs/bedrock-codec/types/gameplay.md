# `bedrock-codec/src/types/gameplay.rs`

## Overview

Game rules and experiments — the two variable-shaped blocks inside
`LevelSettings`.

## Annotated source

Blank-line-delimited chunks from the original source that carry a comment, shown verbatim (comments and code together) in source order. Pure-code chunks with no commentary are omitted — see the source file itself for those.

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum GameRuleValue {
    /// v2168 only: the rule is named but carries no value. Nothing follows the
    /// type tag on the wire.
    Null,
    Bool(bool),
    /// An **unsigned** varint up to v1001, a fixed `u32` little-endian from
    /// v2168. Stored signed only because the struct predates the fixed-width
    /// form; every value on the wire is unsigned in both.
    ///
    /// Reading it as a zigzag varint consumes exactly the same bytes, so the
    /// mistake does not desynchronise anything and does not show up in a
    /// same-codec round trip. It only surfaces at the v1001/v2168 boundary,
    /// where the value is re-encoded in a different width and the client is
    /// handed a rule value that was never sent — `randomtickspeed 3` arriving
    /// as 4294967294, for instance.
    Int(i32),
    Float(f32),
}
```

```rust
    fn write(w: &mut Writer, v: &Vec<GameRule>) {
        // Null rules have no representation before v2168. They are dropped
        // rather than coerced to a zero of some type: a client that never
        // receives a rule falls back to its own default, whereas one that
        // receives `false` for a rule the server left unset is actively
        // misinformed. The count has to be computed over the survivors.
        let kept = v.iter().filter(|rule| rule.value != GameRuleValue::Null);
        w.write_count(kept.clone().count());
        for rule in kept {
            w.write_string(&rule.name);
            w.write_bool(rule.editable);
            w.write_uvarint(rule.value.type_id());
            match &rule.value {
                GameRuleValue::Null => unreachable!("filtered above"),
                GameRuleValue::Bool(x) => w.write_bool(*x),
                GameRuleValue::Int(x) => w.write_uvarint(*x as u32),
                GameRuleValue::Float(x) => w.write_f32_le(*x),
            }
        }
    }
}
```

```rust
/// v2168 game rules: `Int` became a fixed `u32` and a null variant appeared.
///
/// The type tags themselves did not move, so a rule list that contains no ints
/// and no nulls encodes identically under both codecs.
pub struct GameRulesV2168;
```

```rust
/// One experiment entry, shared by both count widths below.
pub struct ExperimentEntry;
```

```rust
/// v924+ experiments: `u32` little-endian count.
pub type Experiments = ArrayU32<ExperimentEntry>;
/// v860/v898 experiments: `i32` little-endian count.
pub type ExperimentsV860 = ArrayI32<ExperimentEntry>;
```

```rust
    #[test]
    fn game_rule_int_is_an_unsigned_varint() {
        let rules = vec![GameRule {
            name: "randomTickSpeed".into(),
            editable: true,
            value: GameRuleValue::Int(3),
        }];
        let mut w = Writer::new();
        GameRules::write(&mut w, &rules);
        let bytes = w.into_vec();
        // Unsigned: 3 encodes as 0x03. Zigzag would double it to 0x06 and hand
        // the peer a value nobody sent. Both are one byte, so nothing
        // desynchronises and only an assertion on the byte itself catches it.
        assert_eq!(*bytes.last().unwrap(), 0x03);
        let mut r = Reader::new(&bytes);
        assert_eq!(GameRules::read(&mut r).unwrap(), rules);
    }
```

```rust
    /// The reason the width matters: an int rule crossing the v1001/v2168
    /// boundary is re-encoded, so a misread here becomes a wrong value on the
    /// client rather than a parse failure anyone would notice.
    #[test]
    fn an_int_rule_keeps_its_value_across_the_v2168_boundary() {
        let rules = vec![GameRule {
            name: "randomTickSpeed".into(),
            editable: true,
            value: GameRuleValue::Int(3),
        }];
```

```rust
        let mut r = Reader::new(&v2168);
        assert_eq!(GameRulesV2168::read(&mut r).unwrap(), rules);
        // And the fixed-width form really is four little-endian bytes.
        assert_eq!(&v2168[v2168.len() - 4..], &[3, 0, 0, 0]);
    }
```

```rust
        // The v1001 form cannot carry the null, so the count must shrink to
        // match — writing 2 and then emitting 1 rule would shift the whole
        // remainder of StartGame.
        let mut old = Writer::new();
        GameRules::write(&mut old, &rules);
        let bytes = old.into_vec();
        assert_eq!(bytes[0], 1);
        let mut r = Reader::new(&bytes);
        assert_eq!(GameRules::read(&mut r).unwrap(), rules[1..].to_vec());
        assert_eq!(r.remaining(), 0);
    }
```

```rust
    #[test]
    fn experiment_count_widths_differ() {
        let exps = vec![Experiment {
            name: "x".into(),
            enabled: true,
        }];
        let mut a = Writer::new();
        Experiments::write(&mut a, &exps);
        let mut b = Writer::new();
        ExperimentsV860::write(&mut b, &exps);
        // Same length (both 4-byte counts) but they are distinct types so a
        // handler cannot mix them up silently.
        assert_eq!(a.len(), b.len());
        assert_eq!(a.as_slice(), b.as_slice());
    }
}
```
