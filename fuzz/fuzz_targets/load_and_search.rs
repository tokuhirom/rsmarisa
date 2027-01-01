//! Loads arbitrary bytes as a dictionary, and searches it if it is valid.
//!
//! Loading must return an error instead of panicking or allocating a lot of
//! memory. The same goes for the searches after `validate()` has succeeded.

#![no_main]

use libfuzzer_sys::fuzz_target;
use rsmarisa::grimoire::io::{Reader, Writer};
use rsmarisa::{Agent, Trie};

/// Nested tries can hold very long keys in a small file, so that listing all
/// keys takes too long.
const MAX_SEARCHES: usize = 200;
const MAX_TRIES: usize = 4;

/// The input starts with the length of the query, the query, and zeros up to
/// this size. The dictionary follows.
const QUERY_BLOCK: usize = 16;

fuzz_target!(|input: &[u8]| {
    let Some((query, data)) = input.split_at_checked(QUERY_BLOCK) else {
        return;
    };
    let query_len = (query[0] as usize).min(QUERY_BLOCK - 1);
    let query = &query[1..=query_len];

    let mut read = Trie::new();
    let is_read = read.read(&mut Reader::from_bytes(data)).is_ok();

    let mut words = vec![0u64; data.len().div_ceil(8)];
    let mut mapped = Trie::new();
    // SAFETY: `mapped` is declared after `words`, so it is dropped first. `Vec<u64>`
    // is only used to align the data.
    let bytes: &'static [u8] = unsafe {
        let ptr = words.as_mut_ptr().cast::<u8>();
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        std::slice::from_raw_parts(ptr, data.len())
    };
    assert_eq!(mapped.map(bytes).is_ok(), is_read);
    if !is_read {
        return;
    }

    let is_valid = read.validate().is_ok();
    assert_eq!(mapped.validate().is_ok(), is_valid);
    if !is_valid {
        return;
    }
    let found = search(&read, query);
    assert_eq!(search(&mapped, query), found);

    let mut writer = Writer::from_vec(Vec::new());
    read.write(&mut writer).unwrap();
});

/// Runs every kind of search, and returns the keys found.
fn search(trie: &Trie, query: &[u8]) -> Vec<(usize, Vec<u8>)> {
    let mut found = Vec::new();
    let mut agent = Agent::new();

    agent.set_query_bytes(query);
    if trie.lookup(&mut agent) {
        found.push((agent.key().id(), agent.key().as_bytes().to_vec()));
    }

    agent.set_query_bytes(query);
    while trie.common_prefix_search(&mut agent) {
        found.push((agent.key().id(), agent.key().as_bytes().to_vec()));
    }

    if trie.num_tries() > MAX_TRIES {
        return found;
    }
    for query in [query, b""] {
        agent.set_query_bytes(query);
        for _ in 0..MAX_SEARCHES {
            if !trie.predictive_search(&mut agent) {
                break;
            }
            found.push((agent.key().id(), agent.key().as_bytes().to_vec()));
        }
    }

    for id in 0..trie.num_keys().min(MAX_SEARCHES) {
        agent.set_query_id(id);
        trie.reverse_lookup(&mut agent);
        found.push((id, agent.key().as_bytes().to_vec()));
    }
    found
}
