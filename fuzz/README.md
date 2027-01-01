# Fuzzing

Feeds broken dictionaries to rsmarisa, using
[cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html). It needs the
nightly toolchain and `cargo install cargo-fuzz`.

```bash
# In the root of the repository. Writes valid dictionaries to start from.
cargo run --manifest-path fuzz/Cargo.toml --bin make_corpus fuzz/corpus/load_and_search

# Runs until it finds a problem. Limit it with -max_total_time=SECONDS.
cargo +nightly fuzz run load_and_search -- -max_len=8192 -timeout=5
```

`load_and_search` checks that

- loading returns an error instead of panicking, for `read()` and `map()` alike
- after `Trie::validate()` has succeeded, searches neither panic nor run forever

Only the searches that it makes are checked. To keep each run short, it stops after
200 results per query for `predictive_search()` and after the first 200 IDs for
`reverse_lookup()`, and skips both if the dictionary has more than 4 nested tries.
So it doesn't show that listing all keys ends.

An input that causes a problem is written to `fuzz/artifacts/`. Run it again with
`cargo +nightly fuzz run load_and_search FILE`. When fixing the problem, add a
normal test for it as well, since CI fuzzes only for a short time.
