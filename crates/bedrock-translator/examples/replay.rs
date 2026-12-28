use bedrock_translator::{Direction, Outcome, Session};
use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut sessions = None;
    let mut header = [0u8; 7];
    while input.read(&mut header[..1])? != 0 {
        input.read_exact(&mut header[1..])?;
        let id = u16::from_le_bytes(header[1..3].try_into().unwrap());
        let size = u32::from_le_bytes(header[3..].try_into().unwrap());
        if header[0] == 2 {
            sessions = Some((
                Session::new(id, size).unwrap(),
                Session::new(size, id).unwrap(),
            ));
            continue;
        }
        assert!(size <= 32 << 20);
        let mut body = vec![0; size as usize];
        input.read_exact(&mut body)?;
        let (up, down) = sessions.as_mut().expect("missing replay header");
        if header[0] == 3 {
            let result = up.convert(Direction::Clientbound, id, &body);
            assert!(
                !matches!(result.outcome, Outcome::Drop),
                "catalog {id}: {:?}",
                result.notices
            );
            continue;
        }
        let result = if header[0] == 1 {
            up.convert(Direction::Serverbound, id, &body)
        } else {
            down.convert(Direction::Clientbound, id, &body)
        };
        let bytes = match result.outcome {
            Outcome::Unchanged => body,
            Outcome::Rewritten(bytes) => bytes,
            Outcome::Drop => {
                for notice in result.notices {
                    eprintln!("{notice}");
                }
                output.write_all(&u32::MAX.to_le_bytes())?;
                continue;
            }
        };
        output.write_all(&(bytes.len() as u32).to_le_bytes())?;
        output.write_all(&bytes)?;
    }
    output.flush()
}
