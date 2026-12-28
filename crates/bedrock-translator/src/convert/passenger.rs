use crate::item_remap::Hop;
use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn changes(hop: Hop) -> bool {
    [2225, 2259]
        .iter()
        .any(|v| (hop.from >= *v) != (hop.to >= *v))
}

fn passenger(w: &mut PacketWrapper, hop: Hop) -> Result<()> {
    let riding = hop.from >= 2225 && w.read::<Bool>()?;
    if hop.to >= 2225 {
        w.write::<Bool>(riding);
    }
    if riding {
        let r = w.reader();
        let start = r.position();
        BlockPos::read(r)?;
        r.skip(12 + 8 + 1)?;
        let pose = r.bytes_from(start);
        if hop.to >= 2225 {
            w.writer().write_bytes(pose);
        }
        if hop.from >= 2259 {
            w.reader().skip(8 + 16)?;
        } else if hop.to >= 2259 {
            w.writer().write_bytes(&[0; 24]);
        }
    }
    Ok(())
}

pub(super) fn tail(w: &mut PacketWrapper, hop: Hop, player: bool) -> Result<()> {
    let r = w.reader();
    let start = r.position();
    ActorDataListV2168::read(r)?;
    for _ in 0..r.read_count()? {
        r.read_uvarint()?;
        r.read_varint()?;
    }
    for _ in 0..r.read_count()? {
        r.read_uvarint()?;
        r.skip(4)?;
    }
    if player {
        r.skip(8 + 2)?;
        let layers = r.read_count()?;
        r.skip(layers * 22)?;
    }
    for _ in 0..r.read_count()? {
        r.read_varint64()?;
        r.read_varint64()?;
        r.skip(3 + 4)?;
    }
    let data = r.bytes_from(start);
    w.writer().write_bytes(data);
    passenger(w, hop)?;
    if player {
        w.passthrough::<Str>()?;
        w.passthrough::<IntLe>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing add entity data"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction;

    fn run(data: &[u8], from: u32, to: u32, player: bool) -> Result<Vec<u8>> {
        let mut w = PacketWrapper::new(data);
        let hop = Hop {
            from,
            to,
            direction: Direction::Clientbound,
        };
        tail(&mut w, hop, player)?;
        Ok(w.finish())
    }

    #[test]
    fn passenger_precedes_device_and_build_platform_only_for_players() {
        for player in [true, false] {
            let mut w = Writer::new();
            w.write_bytes(&[0, 1, 2, 3, 0]);
            if player {
                w.write_bytes(&[0; 10]);
                w.write_u8(1);
                w.write_bytes(&[9; 22]);
            }
            w.write_bytes(&[1, 2, 4, 1, 0, 1, 0, 0, 0, 0]);
            let head = w.into_vec();
            let tail: &[u8] = if player {
                &[2, b'i', b'd', 1, 2, 3, 4]
            } else {
                &[]
            };
            let old = [&head[..], tail].concat();
            let middle = [&head[..], &[0], tail].concat();
            assert_eq!(run(&old, 2193, 2225, player).unwrap(), middle);
            assert_eq!(run(&middle, 2225, 2193, player).unwrap(), old);
            let riding = [&head[..], &[1], &[0; 24], tail].concat();
            assert_eq!(run(&riding, 2225, 2193, player).unwrap(), old);
            let new = run(&riding, 2225, 2259, player).unwrap();
            assert_eq!(new.len(), riding.len() + 24);
            assert_eq!(run(&new, 2259, 2225, player).unwrap(), riding);
            assert!(run(&new[..new.len() - 1], 2259, 2225, player).is_err());
        }
    }
}
