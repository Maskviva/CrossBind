use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

#[derive(Clone, Copy)]
pub(crate) enum Layout {
    Legacy,
    BlockTags,
    Families,
}

impl Layout {
    fn counts(self) -> (usize, usize) {
        match self {
            Self::Legacy => (2, 1),
            Self::BlockTags => (3, 3),
            Self::Families => (4, 4),
        }
    }
}

fn lists(w: &mut PacketWrapper, from: usize, to: usize, priority: bool) -> Result<()> {
    for index in 0..from {
        let r = w.reader();
        let pos = r.position();
        for _ in 0..r.read_count()? {
            let len = r.read_uvarint()? as usize;
            r.skip(len)?;
            if priority {
                r.skip(4)?;
            }
        }
        if index < to {
            let bytes = r.bytes_from(pos);
            w.writer().write_bytes(bytes);
        }
    }
    for _ in from..to {
        w.writer().write_count(0);
    }
    Ok(())
}

pub(crate) fn presets(w: &mut PacketWrapper, from: Layout, to: Layout) -> Result<()> {
    let (priorities, exclusions) = from.counts();
    let (next_priorities, next_exclusions) = to.counts();
    w.passthrough_each(|w| {
        w.passthrough::<Str>()?;
        lists(w, priorities, next_priorities, true)?;
        w.passthrough::<Optional<IntLe>>()?;
        w.passthrough::<Optional<IntLe>>()?;
        Ok(())
    })?;
    w.passthrough_each(|w| {
        w.passthrough::<Str>()?;
        lists(w, exclusions, next_exclusions, false)?;
        w.passthrough_each(|w| w.passthrough::<Str>().map(drop))?;
        w.passthrough_each(|w| {
            w.passthrough::<Str>()?;
            w.passthrough::<Str>()?;
            Ok(())
        })?;
        w.passthrough::<Optional<Str>>()?;
        w.passthrough::<Optional<Str>>()?;
        Ok(())
    })?;
    w.passthrough::<Byte>()?;
    if w.has_remaining() {
        return Err(Error::Invalid("trailing aim assist data"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Layout::*, *};

    fn sample(layout: Layout, populated: Layout) -> Vec<u8> {
        let mut w = Writer::new();
        w.write_count(1);
        w.write_string("category");
        for i in 0..layout.counts().0 {
            let active = i < populated.counts().0;
            w.write_count(usize::from(active));
            if active {
                w.write_string("priority");
                w.write_i32_le(-3);
            }
        }
        Optional::<IntLe>::write(&mut w, &Some(30));
        w.write_bool(false);
        w.write_count(1);
        w.write_string("preset");
        for i in 0..layout.counts().1 {
            let active = i < populated.counts().1;
            w.write_count(usize::from(active));
            if active {
                w.write_string("exclude");
            }
        }
        w.write_count(1);
        w.write_string("water");
        w.write_count(1);
        w.write_string("item");
        w.write_string("category");
        w.write_bool(false);
        w.write_bool(true);
        w.write_string("hand");
        w.write_u8(1);
        w.into_vec()
    }

    #[test]
    fn lists_expand_and_shrink_without_losing_defaults() {
        for (old, new) in [(Legacy, BlockTags), (BlockTags, Families)] {
            for (from, to) in [(old, new), (new, old)] {
                let data = sample(from, from);
                let mut w = PacketWrapper::new(&data);
                presets(&mut w, from, to).unwrap();
                assert_eq!(w.finish(), sample(to, old));
                assert!(
                    presets(&mut PacketWrapper::new(&data[..data.len() - 1]), from, to).is_err()
                );
            }
        }
    }
}
