use bedrock_translator::{Direction, Outcome, Session};
use std::collections::HashMap;
use std::io::{self, Read, Write};

const MAX_BODY: usize = 32 << 20;

pub fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid bridge message or session state",
    )
}

pub fn serve(
    mut input: impl Read,
    mut output: impl Write,
    server: u32,
    clients: &[u32],
    multiplex: Option<usize>,
) -> io::Result<()> {
    let mut sessions = HashMap::<u32, Session>::new();
    let mut frame = [0u8; 11];
    let prefix = if multiplex.is_some() { 4 } else { 0 };
    while input.read(&mut frame[..1])? != 0 {
        input.read_exact(&mut frame[1..prefix + 7])?;
        let key = if multiplex.is_some() {
            let key = u32::from_le_bytes(frame[..4].try_into().unwrap());
            if key == 0 {
                return Err(invalid());
            }
            key
        } else {
            0
        };
        let header = &frame[prefix..prefix + 7];
        let id = u16::from_le_bytes(header[1..3].try_into().unwrap());
        let size = u32::from_le_bytes(header[3..].try_into().unwrap()) as usize;
        let result = match header[0] {
            2 if !sessions.contains_key(&key)
                && sessions.len() < multiplex.unwrap_or(1)
                && size == 0
                && clients.contains(&u32::from(id)) =>
            {
                sessions.insert(key, Session::new(id, server).map_err(io::Error::other)?);
                Outcome::Unchanged
            }
            3 if id == 0 && size == 0 => {
                sessions.remove(&key).ok_or_else(invalid)?;
                Outcome::Unchanged
            }
            kind @ (0 | 1) if size <= MAX_BODY && id <= 1023 => {
                let state = sessions.get_mut(&key).ok_or_else(invalid)?;
                let mut body = vec![0; size];
                input.read_exact(&mut body)?;
                let direction = if kind == 1 {
                    Direction::Serverbound
                } else {
                    Direction::Clientbound
                };
                let translation = state.convert(direction, id, &body);
                if bedrock_translator::diag::enabled()
                    || bedrock_translator::pipeline::trace_limit() != 0
                {
                    for line in &translation.notices {
                        eprintln!("[crossbind] bridge session {key}: {line}");
                    }
                }
                if multiplex.is_some() && translation.outcome == Outcome::Drop {
                    let action = if translation.filtered {
                        "filtered"
                    } else {
                        "dropped"
                    };
                    eprintln!(
                        "[crossbind-gateway] session {key} {action} {direction:?} packet {id}"
                    );
                } else if translation.filtered {
                    eprintln!("crossbind local bridge filtered {direction:?} packet {id}");
                } else if translation.outcome == Outcome::Drop {
                    eprintln!("crossbind local bridge dropped {direction:?} packet {id}");
                }
                translation.outcome
            }
            _ => return Err(invalid()),
        };
        let size = match &result {
            Outcome::Unchanged => u32::MAX,
            Outcome::Drop => u32::MAX - 1,
            Outcome::Rewritten(bytes) if bytes.len() <= MAX_BODY => bytes.len() as u32,
            _ => return Err(invalid()),
        };
        output.write_all(&size.to_le_bytes())?;
        if let Outcome::Rewritten(bytes) = result {
            output.write_all(&bytes)?;
        }
        output.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framed_sessions_reset_and_reject_unbounded_messages() {
        let open = [2, 0xd3, 8, 0, 0, 0, 0];
        let close = [3, 0, 0, 0, 0, 0, 0];
        let huge = [0, 0, 0, 0xff, 0xff, 0xff, 0xff];
        for bad in [vec![open, open], vec![close], vec![open, huge]] {
            assert!(serve(&bad.concat()[..], io::sink(), 2225, &[2259], None).is_err());
        }
        assert!(serve(&open[..], io::sink(), 2225, &[2225], None).is_err());
        let mut result = vec![];
        serve(
            &[open, close, open, close].concat()[..],
            &mut result,
            2225,
            &[2259],
            None,
        )
        .unwrap();
        assert_eq!(result, [255; 16]);
    }

    fn frame(key: u32, kind: u8, id: u16) -> [u8; 11] {
        let mut bytes = [0; 11];
        bytes[..4].copy_from_slice(&key.to_le_bytes());
        bytes[4] = kind;
        bytes[5..7].copy_from_slice(&id.to_le_bytes());
        bytes
    }

    #[test]
    fn interleaved_clients_filter_independently_and_release_their_slots() {
        let old = frame(1, 2, 859);
        let native = frame(2, 2, 2225);
        let close = frame(1, 3, 0);
        let input = [
            old,
            native,
            frame(1, 0, 337),
            frame(2, 0, 337),
            close,
            frame(1, 2, 2225),
            frame(1, 0, 337),
            close,
            frame(2, 3, 0),
        ]
        .concat();
        let mut output = vec![];
        serve(&input[..], &mut output, 2225, &[859, 2225], Some(2)).unwrap();
        let mut expected = [255; 36];
        expected[8] = 254;
        assert_eq!(output, expected);
    }

    #[test]
    fn multiplex_rejects_unknown_duplicate_closed_or_excess_sessions() {
        let open = frame(1, 2, 859);
        let close = frame(1, 3, 0);
        for frames in [
            vec![frame(0, 2, 859)],
            vec![open, open],
            vec![open, frame(2, 2, 859)],
            vec![open, frame(2, 0, 1)],
            vec![open, close, close],
            vec![open, close, frame(1, 0, 1)],
            vec![open, frame(1, 0, 1024)],
            vec![frame(1, 2, 9999)],
        ] {
            assert!(serve(&frames.concat()[..], io::sink(), 2225, &[859], Some(1)).is_err());
        }
        assert!(serve(&open[..9], io::sink(), 2225, &[859], Some(1)).is_err());
    }
}
