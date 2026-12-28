use crate::PacketWrapper;
use bedrock_protocol::prelude::*;

pub(super) fn settings(w: &mut PacketWrapper, newer: bool) -> Result<()> {
    let fixed = w.reader().read_bytes(10)?;
    w.writer().write_bytes(fixed);
    if newer {
        w.write::<Byte>(0);
    } else {
        w.read::<Byte>()?;
    }
    if w.has_remaining() {
        return Err(Error::Invalid("unexpected NetworkSettings length"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_settings_exact_lengths_and_sctp_profile() {
        let mut data = [0, 1, 1, 0, 1, 42, 0, 0, 128, 63, 0, 0];
        for len in 0..=12 {
            for newer in [false, true] {
                let mut w = PacketWrapper::new(&data[..len]);
                let result = settings(&mut w, newer);
                if len == if newer { 10 } else { 11 } {
                    result.unwrap();
                    assert_eq!(w.finish(), data[..21 - len]);
                } else {
                    assert!(result.is_err());
                }
            }
        }
        data[10] = 2;
        let mut w = PacketWrapper::new(&data[..11]);
        settings(&mut w, false).unwrap();
        assert_eq!(w.finish(), data[..10]);
    }
}
