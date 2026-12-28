use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn delta(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    w.passthrough::<UVarInt64>()?;
    for _ in 0..3 {
        w.passthrough::<Optional<FloatLe>>()?;
    }
    for _ in 0..3 {
        w.passthrough::<Optional<Byte>>()?;
    }
    for _ in 0..4 {
        w.passthrough::<Bool>()?;
    }
    if newer {
        w.write::<UVarInt64>(0);
    } else {
        w.read::<UVarInt64>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("trailing movement delta"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_final_interpolation_tick_count_changes() {
        let old = [171, 1, 0, 1, 0, 0, 0, 64, 0, 1, 100, 0, 1, 70, 0, 1, 0, 1];
        let mut w = PacketWrapper::new(&old);
        delta(&mut w, true).unwrap();
        assert_eq!(w.finish(), [&old[..], &[0]].concat());
        for tail in [&[0x81, 1][..], &[], &[0x81], &[0, 0]] {
            let data = [&old[..], tail].concat();
            let mut w = PacketWrapper::new(&data);
            let result = delta(&mut w, false);
            if tail == [0x81, 1] {
                result.unwrap();
                assert_eq!(w.finish(), old);
            } else {
                assert!(result.is_err());
            }
        }
    }
}
