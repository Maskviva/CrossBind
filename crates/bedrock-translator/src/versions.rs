pub use bedrock_protocol::versions::*;

pub use bedrock_protocol::catalog::PROTOCOLS as TRANSLATABLE;

pub fn is_translatable(protocol: u32) -> bool {
    TRANSLATABLE.contains(&protocol)
}

pub fn nearest_translatable_below(protocol: u32) -> Option<u32> {
    TRANSLATABLE
        .iter()
        .copied()
        .filter(|candidate| *candidate <= protocol)
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translatable_protocol_has_a_name() {
        for protocol in TRANSLATABLE {
            assert!(
                name_of(*protocol).is_some(),
                "protocol {protocol} is translatable but unnamed"
            );
        }
    }

    #[test]
    fn nearest_below_picks_the_right_neighbour() {
        assert_eq!(nearest_translatable_below(2200), Some(2193));
        assert_eq!(nearest_translatable_below(1000), Some(975));
        assert_eq!(nearest_translatable_below(900), Some(898));
        assert_eq!(nearest_translatable_below(859), Some(859));
        assert_eq!(nearest_translatable_below(800), None);
    }
}
