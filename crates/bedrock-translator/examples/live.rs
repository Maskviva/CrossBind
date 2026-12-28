use bedrock_translator::{Direction, Outcome, Session};
use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut session = Session::new(args.next().unwrap(), args.next().unwrap()).unwrap();
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut header = [0u8; 7];
    while input.read(&mut header[..1])? != 0 {
        input.read_exact(&mut header[1..])?;
        let id = u16::from_le_bytes(header[1..3].try_into().unwrap());
        let size = u32::from_le_bytes(header[3..].try_into().unwrap());
        assert!(size <= 32 << 20);
        let mut body = vec![0; size as usize];
        input.read_exact(&mut body)?;
        let way = match header[0] {
            0 => Direction::Clientbound,
            1 => Direction::Serverbound,
            _ => panic!("invalid direction"),
        };
        let result = session.convert(way, id, &body);
        if result.filtered {
            eprintln!("filtered {way:?} {id}");
        }
        for notice in result.notices {
            eprintln!("{way:?} {id}: {notice}");
        }
        let len = match &result.outcome {
            Outcome::Unchanged => u32::MAX,
            Outcome::Drop => u32::MAX - 1,
            Outcome::Rewritten(bytes) => bytes.len() as u32,
        };
        output.write_all(&len.to_le_bytes())?;
        if let Outcome::Rewritten(bytes) = result.outcome {
            output.write_all(&bytes)?;
        }
        output.flush()?;
    }
    Ok(())
}
