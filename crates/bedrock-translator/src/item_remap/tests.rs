use super::*;
use bedrock_protocol::items::{ItemTable, TableError};

#[test]
fn unknown_id_becomes_real_dirt_without_inheriting_metadata() {
    let state = ConnState::new(859);
    let hop = Hop {
        from: 860,
        to: 859,
        direction: Direction::Serverbound,
    };
    let mut item = Item {
        network_id: 30000,
        count: 7,
        has_net_id: true,
        stack_net_id: 89,
        aux_value: 6,
        user_data: vec![1, 2, 3],
        ..Default::default()
    };
    assert!(hop.item(&state, &mut item).unwrap());
    assert_eq!(
        (item.network_id, item.block_runtime_id as u32),
        (3, 2186211206)
    );
    assert_eq!((item.stack_net_id, item.count, item.aux_value), (89, 7, 0));
    assert_eq!(item.user_data, vec![0; 10]);
    assert!(!hop.item(&state, &mut item).unwrap());
}

#[test]
fn zero_id_can_be_a_block_and_not_air() {
    let state = ConnState::new(859);
    let hop = Hop {
        from: 860,
        to: 859,
        direction: Direction::Serverbound,
    };
    let mut item = Item::default();
    hop.item(&state, &mut item).unwrap();
    assert_eq!(item, Item::default());
    item.count = 1;
    item.block_runtime_id = hop.source().blocks["minecraft:stone"] as i32;
    hop.item(&state, &mut item).unwrap();
    assert_eq!(item.network_id, 1);
}

#[test]
fn duplicate_or_incomplete_tables_are_invalid() {
    assert!(matches!(
        ItemTable::from_registry_tsv("name\tid\na\t1\nb\t1"),
        Err(TableError::DuplicateId { .. })
    ));
    assert!(matches!(
        ItemTable::from_registry_tsv("name\tvalue\na\t1"),
        Err(TableError::BadHeader(_))
    ));
    assert!(matches!(
        ItemTable::from_registry_tsv("name\tid\n"),
        Err(TableError::Empty)
    ));
    assert_eq!(
        ItemTable::from_registry_tsv("name\tid\na\t1")
            .unwrap()
            .len(),
        1
    );
}
