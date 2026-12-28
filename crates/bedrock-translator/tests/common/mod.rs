use bedrock_translator::{Direction, Outcome, Session};

pub fn send(session: &mut Session, direction: Direction, id: u16, packet: &[u8]) -> Vec<u8> {
    let result = session.convert(direction, id, packet);
    match result.outcome {
        Outcome::Rewritten(bytes) => bytes,
        Outcome::Unchanged => packet.to_vec(),
        Outcome::Drop => panic!("packet {id} dropped: {:?}", result.notices),
    }
}
