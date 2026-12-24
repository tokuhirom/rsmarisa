//! Ported from: tools/marisa-benchmark.cc
//!
//! Measures build / lookup / reverse lookup / common prefix search /
//! predictive search over a key list, printing the same table as the C++
//! `marisa-benchmark -s` so the two can be compared side by side.
//!
//! Usage:
//!   cargo run --release --example marisa_benchmark -- [-N MIN] [-n MAX] FILE
//!
//! `FILE` has one key per line. Unlike the C++ tool, a trailing `\t<weight>`
//! is not interpreted, and every key gets the weight 1.0.

use rsmarisa::{Agent, Keyset, Trie};
use std::time::Instant;

fn ns_per_key(start: Instant, num_keys: usize) -> f64 {
    start.elapsed().as_nanos() as f64 / num_keys as f64
}

fn benchmark(keys: &[&[u8]], num_tries: i32) {
    let mut keyset = Keyset::new();
    for key in keys {
        keyset.push_back_bytes(key, 1.0).expect("key too long");
    }

    let mut trie = Trie::new();
    let start = Instant::now();
    trie.build(&mut keyset, num_tries);
    let build = ns_per_key(start, keys.len());

    let mut agent = Agent::new();
    let start = Instant::now();
    for i in 0..keyset.size() {
        let key = keyset.get(i);
        agent.set_query_bytes(key.as_bytes());
        assert!(trie.lookup(&mut agent) && agent.key().id() == key.id());
    }
    let lookup = ns_per_key(start, keys.len());

    let mut agent = Agent::new();
    let start = Instant::now();
    for i in 0..keyset.size() {
        let key = keyset.get(i);
        agent.set_query_id(key.id());
        trie.reverse_lookup(&mut agent);
        assert!(agent.key().id() == key.id() && agent.key().as_bytes() == key.as_bytes());
    }
    let reverse = ns_per_key(start, keys.len());

    let mut agent = Agent::new();
    let start = Instant::now();
    for i in 0..keyset.size() {
        let key = keyset.get(i);
        agent.set_query_bytes(key.as_bytes());
        while trie.common_prefix_search(&mut agent) {
            assert!(agent.key().id() <= key.id());
        }
        assert!(agent.key().id() == key.id());
    }
    let prefix = ns_per_key(start, keys.len());

    let mut agent = Agent::new();
    let start = Instant::now();
    for i in 0..keyset.size() {
        let key = keyset.get(i);
        agent.set_query_bytes(key.as_bytes());
        assert!(trie.predictive_search(&mut agent) && agent.key().id() == key.id());
        while trie.predictive_search(&mut agent) {
            assert!(agent.key().id() > key.id());
        }
    }
    let predict = ns_per_key(start, keys.len());

    println!(
        "{num_tries:6} {:10} {build:8.1} {lookup:8.1} {reverse:8.1} {prefix:8.1} {predict:8.1}",
        trie.io_size()
    );
}

fn main() {
    let (mut min, mut max, mut file) = (1, 5, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|v| v.parse().ok());
        match arg.as_str() {
            "-N" => min = number().expect("-N needs a number"),
            "-n" => max = number().expect("-n needs a number"),
            _ => file = Some(arg),
        }
    }
    let file = file.expect("usage: marisa_benchmark [-N MIN] [-n MAX] FILE");
    let data = std::fs::read(&file).expect("failed to read the key file");
    let data = data.strip_suffix(b"\n").unwrap_or(&data);
    let keys: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();

    println!("Number of keys: {}", keys.len());
    println!(
        "{:>6} {:>10} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "#tries", "size", "build", "lookup", "reverse", "prefix", "predict"
    );
    println!(
        "{:>6} {:>10} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "", "[bytes]", "[ns]", "[ns]", "[ns]", "[ns]", "[ns]"
    );
    for num_tries in min..=max {
        benchmark(&keys, num_tries);
    }
}
