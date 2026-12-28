use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Plain,
    Named,
    Categorized,
    Queued,
}

fn category(kind: u8) -> Result<u8> {
    match kind {
        0 | 5 | 6 | 9..=11 => Ok(0),
        1 | 7 | 8 => Ok(1),
        2..=4 => Ok(2),
        _ => Err(Error::Invalid("unknown text type")),
    }
}

fn names(group: u8) -> Result<impl Iterator<Item = &'static str>> {
    Ok(enums::TEXT_CATEGORIES_V898
        .lines()
        .nth(group as usize)
        .ok_or(Error::Invalid("invalid text category"))?
        .split('\t'))
}

pub(crate) fn text(w: &mut PacketWrapper, from: Format, to: Format) -> Result<()> {
    let (kind, translate) = if from == Format::Plain {
        (w.read::<Byte>()?, w.read::<Bool>()?)
    } else {
        let translate = w.read::<Bool>()?;
        let group = w.read::<Byte>()?;
        if from == Format::Named {
            for expected in names(group)? {
                if w.read::<Str>()? != expected {
                    return Err(Error::Invalid("invalid text category label"));
                }
            }
        }
        let kind = w.read::<Byte>()?;
        if category(kind)? != group {
            return Err(Error::Invalid("mismatched text category"));
        }
        (kind, translate)
    };
    let group = category(kind)?;
    if to == Format::Plain {
        w.write::<Byte>(kind);
        w.write::<Bool>(translate);
    } else {
        w.write::<Bool>(translate);
        w.write::<Byte>(group);
        if to == Format::Named {
            for name in names(group)? {
                w.writer().write_string(name);
            }
        }
        w.write::<Byte>(kind);
    }
    if group == 1 {
        w.passthrough::<Str>()?;
    }
    w.passthrough::<Str>()?;
    if group == 2 {
        w.passthrough_each(|w| w.passthrough::<Str>().map(drop))?;
        let queue = from == Format::Queued && w.read::<Bool>()?;
        if to == Format::Queued {
            w.write::<Bool>(queue);
        }
    }
    w.passthrough::<Str>()?;
    w.passthrough::<Str>()?;
    let filtered = if from == Format::Plain {
        let value = w.read::<Str>()?;
        (!value.is_empty()).then_some(value)
    } else {
        w.read::<Optional<Str>>()?
    };
    if to == Format::Plain {
        w.write::<Str>(filtered.unwrap_or_default());
    } else {
        w.write::<Optional<Str>>(filtered);
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing text data"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Format::*, *};

    fn run(data: &[u8], from: Format, to: Format) -> Result<Vec<u8>> {
        let mut w = PacketWrapper::new(data);
        text(&mut w, from, to)?;
        Ok(w.finish())
    }

    #[test]
    fn all_text_types_round_trip_through_all_steps() {
        for kind in 0..12 {
            for filter in ["", "filtered"] {
                let mut w = Writer::new();
                w.write_u8(kind);
                w.write_bool(kind == 2);
                if matches!(kind, 1 | 7 | 8) {
                    w.write_string("name");
                }
                w.write_string("hello");
                if (2..=4).contains(&kind) {
                    w.write_count(2);
                    w.write_string("first");
                    w.write_string("second");
                }
                for s in ["xuid", "platform", filter] {
                    w.write_string(s);
                }
                let old = w.into_vec();
                let mid = run(&old, Plain, Named).unwrap();
                let modern = run(&mid, Named, Categorized).unwrap();
                assert_eq!(modern[2], kind);
                let queued = run(&modern, Categorized, Queued).unwrap();
                assert_eq!(
                    queued.len(),
                    modern.len() + usize::from((2..=4).contains(&kind))
                );
                assert_eq!(run(&queued, Queued, Categorized).unwrap(), modern);
                assert_eq!(run(&modern, Categorized, Named).unwrap(), mid);
                assert_eq!(run(&mid, Named, Plain).unwrap(), old);
                assert!(run(&mid[..mid.len() - 1], Named, Plain).is_err());
            }
        }
    }

    #[test]
    fn malformed_categories_and_unknown_types_are_rejected() {
        assert!(run(&[1, 1, 3], Categorized, Named).is_err());
        assert!(run(&[0, 2, 1, b'x'], Named, Plain).is_err());
        assert!(run(&[12, 0], Plain, Named).is_err());
    }
}
