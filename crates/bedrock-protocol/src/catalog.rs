use crate::items::ItemTable;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug)]
pub struct Catalog {
    pub items: ItemTable,
    pub actors: HashSet<&'static str>,
    pub blocks: HashMap<&'static str, u32>,
    block_names: HashMap<u32, &'static str>,
}

impl Catalog {
    fn parse(raw: &'static str) -> Self {
        let mut items = String::from("name\tid\n");
        let mut actors = HashSet::new();
        let mut blocks = HashMap::new();
        let mut block_names = HashMap::new();
        for line in raw.lines().skip(1) {
            let (kind, rest) = line.split_once('\t').unwrap();
            let (name, id) = rest.split_once('\t').unwrap();
            match kind {
                "item" => {
                    items.push_str(rest);
                    items.push('\n');
                }
                "actor" => assert!(actors.insert(name)),
                "block" => {
                    let runtime = id.parse().unwrap();
                    assert!(blocks.insert(name, runtime).is_none());
                    assert!(block_names.insert(runtime, name).is_none());
                }
                _ => panic!("unexpected catalog row"),
            }
        }
        let items = ItemTable::from_registry_tsv(&items).expect("invalid embedded item table");
        Self {
            items,
            actors,
            blocks,
            block_names,
        }
    }

    pub fn default_block_name(&self, runtime: u32) -> Option<&'static str> {
        self.block_names.get(&runtime).copied()
    }
}

macro_rules! catalogs {
    ($($protocol:literal => $build:literal),+ $(,)?) => {
        pub const PROTOCOLS: &[u32] = &[$($protocol),+];
        pub fn get(protocol: u32) -> Option<&'static Catalog> {
            match protocol {
                $($protocol => {
                    static TABLE: OnceLock<Catalog> = OnceLock::new();
                    Some(TABLE.get_or_init(|| Catalog::parse(include_str!(concat!("../data/captured/v", stringify!($protocol), ".tsv")))))
                })+
                _ => None,
            }
        }
        pub(crate) fn protocol_for_build(input: &str) -> Option<u32> {
            $(if input == $build || Some(input) == $build.rsplit_once('.').map(|(version, _)| version) {
                return Some($protocol);
            })+
            None
        }
    };
}

catalogs! {
    859 => "1.21.120.4", 860 => "1.21.124.2", 898 => "1.21.130.4",
    924 => "1.26.0.2", 944 => "1.26.12.2", 975 => "1.26.20.5",
    1001 => "1.26.32.2", 2168 => "1.26.40.8", 2169 => "1.26.45.1",
    2193 => "1.26.51.1", 2225 => "1.26.60.6", 2259 => "1.26.70.3",
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::{name_of, resolve};

    #[test]
    fn every_snapshot_has_unambiguous_ids_and_fallbacks() {
        assert!(PROTOCOLS.windows(2).all(|p| p[0] < p[1]));
        for &protocol in PROTOCOLS {
            let c = get(protocol).unwrap();
            assert_eq!(resolve(name_of(protocol).unwrap()), Some(protocol));
            assert_eq!(resolve(&protocol.to_string()), Some(protocol));
            assert!(c.actors.contains("minecraft:bat"));
            assert_eq!(c.items.id("minecraft:dirt"), Some(3));
            assert_eq!(c.blocks["minecraft:dirt"], 2186211206);
            for (name, id) in c.items.entries() {
                assert_ne!(id, 0);
                assert_eq!(c.items.name(id), Some(name));
            }
        }
        assert_eq!(
            get(975).unwrap().items.id("minecraft:acacia_boat"),
            Some(411)
        );
        assert_eq!(resolve("1.26.51.1"), Some(2193));
        assert_eq!(resolve("1.26.12"), Some(944));
        assert_eq!(resolve("1.26.70.99"), None);
        assert_eq!(resolve("1.21"), None);
    }
}
