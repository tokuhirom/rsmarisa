//! Rust-specific: property-based tests that compare a trie with a sorted set.
//!
//! The key sets are small but use a tiny alphabet, so that they share many
//! prefixes and suffixes. Run more cases with
//! `PROPTEST_CASES=100000 cargo test --release --test random_test`.

use std::collections::BTreeSet;

use proptest::prelude::*;
use proptest::sample::select;

use rsmarisa::base::{CacheLevel, NodeOrder, TailMode};
use rsmarisa::{Agent, Keyset, Trie};

type Bytes = Vec<u8>;

fn key() -> impl Strategy<Value = Bytes> {
    prop_oneof![
        6 => prop::collection::vec(select(&b"ab"[..]), 0..8),
        // Keys with null bytes are stored in a different tail format
        2 => prop::collection::vec(select(&[0u8, b'a', 0xff][..]), 0..6),
        1 => prop::collection::vec(any::<u8>(), 0..40),
        1 => "(app|ban|ana|le|ly|ing|tion){0,6}".prop_map(String::into_bytes),
    ]
}

/// From an empty set to sets that need more than one block in the bit vectors.
fn keys() -> impl Strategy<Value = Vec<Bytes>> {
    prop_oneof![
        3 => prop::collection::vec(key(), 0..20),
        1 => prop::collection::vec(key(), 100..600),
    ]
}

fn config() -> impl Strategy<Value = i32> {
    let cache = select(
        &[
            CacheLevel::Huge,
            CacheLevel::Large,
            CacheLevel::Normal,
            CacheLevel::Small,
            CacheLevel::Tiny,
        ][..],
    );
    let tail = select(&[TailMode::TextTail, TailMode::BinaryTail][..]);
    let order = select(&[NodeOrder::Label, NodeOrder::Weight][..]);
    (1..6, cache, tail, order)
        .prop_map(|(tries, cache, tail, order)| tries | cache as i32 | tail as i32 | order as i32)
}

fn build(keys: &[Bytes], config: i32) -> (Keyset, Trie) {
    let mut keyset = Keyset::new();
    for (i, key) in keys.iter().enumerate() {
        keyset.push_back_bytes(key, (i % 7) as f32).unwrap();
    }
    let mut trie = Trie::new();
    trie.build(&mut keyset, config);
    (keyset, trie)
}

/// Checks that every search on `trie` gives the same result as on `keys`.
fn check(trie: &Trie, keys: &BTreeSet<Bytes>, queries: &[Bytes]) -> Result<(), TestCaseError> {
    prop_assert_eq!(trie.num_keys(), keys.len());
    // One agent is used for all searches, to check that no state is left over
    let mut agent = Agent::new();
    let mut ids = BTreeSet::new();
    for key in keys {
        agent.set_query_bytes(key);
        prop_assert!(trie.lookup(&mut agent), "not found: {:?}", key);
        prop_assert_eq!(agent.key().as_bytes(), &key[..]);
        let id = agent.key().id();
        prop_assert!(
            id < keys.len() && ids.insert(id),
            "bad id: {} {:?}",
            id,
            key
        );
        agent.set_query_id(id);
        trie.reverse_lookup(&mut agent);
        prop_assert_eq!(agent.key().as_bytes(), &key[..]);
    }

    for query in queries {
        agent.set_query_bytes(query);
        prop_assert_eq!(trie.lookup(&mut agent), keys.contains(query), "{:?}", query);

        let mut found = vec![];
        agent.set_query_bytes(query);
        while trie.common_prefix_search(&mut agent) {
            found.push(agent.key().as_bytes().to_vec());
            prop_assert!(found.len() <= keys.len(), "endless search: {:?}", query);
        }
        let expected: Vec<_> = (0..=query.len())
            .map(|end| query[..end].to_vec())
            .filter(|it| keys.contains(it))
            .collect();
        prop_assert_eq!(found, expected, "common prefix search: {:?}", query);

        let mut found = vec![];
        agent.set_query_bytes(query);
        while trie.predictive_search(&mut agent) {
            found.push(agent.key().as_bytes().to_vec());
            prop_assert!(found.len() <= keys.len(), "endless search: {:?}", query);
        }
        if trie.node_order() == NodeOrder::Weight {
            found.sort();
        }
        let expected: Vec<_> = (keys.iter())
            .filter(|it| it.starts_with(query))
            .cloned()
            .collect();
        prop_assert_eq!(found, expected, "predictive search: {:?}", query);
    }
    Ok(())
}

proptest! {
    // Add a failing input as an ordinary test instead of a regression file
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Rust-specific: all searches agree with a sorted set, also after saving
    /// and loading.
    #[test]
    fn random_keys_are_searched_correctly(
        keys in keys(),
        mut queries in prop::collection::vec(key(), 1..20),
        config in config(),
    ) {
        let (keyset, trie) = build(&keys, config);
        let set: BTreeSet<Bytes> = keys.iter().cloned().collect();
        // Queries that are longer or shorter than a key
        for key in keys.iter().take(5) {
            queries.push([&key[..], b"a"].concat());
            queries.push(key[..key.len() / 2].to_vec());
        }
        check(&trie, &set, &queries)?;

        // build() stores the ID of each key in the keyset
        let mut agent = Agent::new();
        for (i, key) in keys.iter().enumerate() {
            agent.set_query_bytes(key);
            prop_assert!(trie.lookup(&mut agent));
            prop_assert_eq!(keyset.get(i).id(), agent.key().id(), "{:?}", key);
        }

        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_str().unwrap();
        trie.save(path).unwrap();
        let bytes = std::fs::read(path).unwrap();
        prop_assert_eq!(bytes.len(), trie.io_size());

        let mut loaded = Trie::new();
        loaded.load(path).unwrap();
        check(&loaded, &set, &queries)?;
        let mut mapped = Trie::new();
        mapped.mmap(path).unwrap();
        prop_assert!(loaded.validate().is_ok());
        prop_assert!(mapped.validate().is_ok());
        check(&mapped, &set, &queries)?;

        for trie in [&loaded, &mapped] {
            let file = tempfile::NamedTempFile::new().unwrap();
            let path = file.path().to_str().unwrap();
            trie.save(path).unwrap();
            prop_assert!(std::fs::read(path).unwrap() == bytes, "saved file has changed");
        }
    }
}
