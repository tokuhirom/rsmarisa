# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [v1.1.1](https://github.com/tokuhirom/rsmarisa/compare/v1.1.0...v1.1.1) - 2027-01-01

- test: compare searches on random key sets with a sorted set by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/47

## [v1.1.0](https://github.com/tokuhirom/rsmarisa/compare/v1.0.0...v1.1.0) - 2027-01-01

- test: fuzz loading and searching broken dictionaries by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/45
- feat: add Trie::validate() to detect broken dictionaries by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/44
- chore(deps): bump the github-actions group with 2 updates by @dependabot[bot] in https://github.com/tokuhirom/rsmarisa/pull/43

## [Unreleased]

### Added
- `Trie::validate()` checks that a loaded dictionary is not broken, so that searching it neither panics nor runs forever

### Fixed
- Return an error instead of panicking when the configuration flags of a dictionary are invalid, and instead of overflowing the stack when it has too many nested tries

## [v1.0.0](https://github.com/tokuhirom/rsmarisa/compare/v0.4.5...v1.0.0) - 2026-12-24

- fix: make large dictionaries byte-identical to C++ marisa-trie by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/38
- perf: speed up building and searching by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/39
- docs: update README for 1.0 by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/41
- feat!: replace raw pointers with borrows in Agent, Key and Keyset by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/42

## [v0.4.5](https://github.com/tokuhirom/rsmarisa/compare/v0.4.4...v0.4.5) - 2026-12-24

- fix: return an error for truncated or inconsistent dictionary files by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/35
- ci: declare read-only token permissions for CI and release by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/36

## [Unreleased]

### Changed
- **Breaking**: `Agent`, `Key`, `Query` and `Keyset` no longer hold raw pointers, so callers do not have to manage string lifetimes
  - `Agent` copies the query, so the string passed to `set_query_str()` / `set_query_bytes()` may be dropped before the search
  - `Key` and `Query` now borrow their string (`Key<'a>`, `Query<'a>`), and `Agent::key()`, `Agent::query()` and `Keyset::get()` return them by value
  - `Keyset::push_back_key()` and `push_back_key_with_marker()` take `Key` by value
  - `Keyset::get_mut()` is replaced by `Keyset::set_id()` and `Keyset::set_weight()`
  - Removed `Key::ptr()`, `Query::ptr()`, `Agent::query_mut()`, `Agent::key_mut()`, `Agent::state()`, `Agent::state_mut()` and the `Agent::set_key_*()` methods
- Build dictionaries about 1.5x faster, and search small dictionaries up to 10% faster (see BENCHMARKS.md)

### Fixed
- Fix an overflow panic in debug builds when a predictive search ends inside a text TAIL near the start of the buffer
- Build the same cache size as C++ marisa-trie; dictionaries with many keys got a cache up to twice as large
- Do not write an unused rank index for binary TAIL, matching C++ marisa-trie
- Return an error instead of aborting when a dictionary file is truncated or its sizes don't match its contents

## [v0.4.4](https://github.com/tokuhirom/rsmarisa/compare/v0.4.3...v0.4.4) - 2026-12-22

- perf: make Trie::mmap() reference the mapped file instead of copying it by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/33

## [v0.4.3](https://github.com/tokuhirom/rsmarisa/compare/v0.4.2...v0.4.3) - 2026-12-17

- chore: update toolchain (edition 2024), dependencies and CI actions by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/27
- ci: pin GitHub Actions to commit SHAs by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/29
- ci: remove pin-check workflow by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/30
- perf(vector): broadword select fallback; buffer Reader and borrow in from_bytes by @WhiredPlanck in https://github.com/tokuhirom/rsmarisa/pull/26
- ci: run tagpr with GITHUB_TOKEN instead of a GitHub App by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/31

## [v0.4.2](https://github.com/tokuhirom/rsmarisa/compare/v0.4.1...v0.4.2) - 2026-06-01
- fix: fix bit-vector word size at 64 bits on all targets by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/23
- feat: add WASM support via optional mmap feature by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/25

## [v0.4.1](https://github.com/tokuhirom/rsmarisa/compare/v0.4.0...v0.4.1) - 2026-06-01
- perf: shrink hot-path overhead in trie lookup by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/21
- perf: optimize hot-path functions and add bench example by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/16
- feat(io): allow Reader/Writer to accept non-'static Read/Write implementations by @WhiredPlanck in https://github.com/tokuhirom/rsmarisa/pull/19

## [v0.4.0](https://github.com/tokuhirom/rsmarisa/compare/v0.3.0...v0.4.0) - 2026-02-07
- perf: optimize hot-path functions for search operations by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/15

## [v0.2.1](https://github.com/tokuhirom/rsmarisa/compare/v0.3.0...v0.2.1) - 2026-02-06

## [v0.2.1](https://github.com/tokuhirom/rsmarisa/compare/v0.2.0...v0.2.1) - 2026-01-27
- docs: update README with memory-mapped I/O feature by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/6
- fix: align library name with package name (marisa -> rsmarisa) by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/8
- docs: document library name change and migration guide by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/9

## [v0.2.0](https://github.com/tokuhirom/rsmarisa/compare/v0.1.0...v0.2.0) - 2026-01-27
- docs: add branch protection and PR workflow information by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/1
- feat: add tagpr for automated release management by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/2
- feat: add memory-mapped I/O support using memmap2 by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/3
- Update tagpr.yml by @tokuhirom in https://github.com/tokuhirom/rsmarisa/pull/4

## [Unreleased]

### Added

- WASM support. `memmap2` is now an optional dependency behind the default-on
  `mmap` feature; building with `--no-default-features` produces a crate with no
  `memmap2` dependency that compiles for `wasm32`. Dictionaries built natively
  (64-bit) are loaded on WASM via `Trie::map()` from a host-provided buffer, and
  verified end-to-end under a WASI runtime. `Trie::mmap()` / `LoudsTrie::mmap()`
  require the `mmap` feature. Builds on the WASM groundwork from @nyanrus's
  exploration in #20.

### Fixed

- Fixed the bit-vector word size at 64 bits on every target instead of following
  the platform pointer width. The previous 32-bit code paths were incomplete
  (missing `select0`/`select1`) and would have produced an on-disk format
  incompatible with dictionaries built on 64-bit machines. The library now
  compiles and reads 64-bit-built dictionaries correctly on 32-bit targets such
  as `wasm32`. No change to behavior or output on 64-bit platforms
  (byte-for-byte identical).

### Changed

- **BREAKING**: Library name changed from `marisa` to `rsmarisa` to align with package name
  - Users must update imports from `use marisa::` to `use rsmarisa::`
  - Eliminates confusion where package name (`rsmarisa`) didn't match import path (`marisa`)
  - Improves discoverability and follows Rust naming conventions
  - All source files, tests, examples, and documentation updated

## [0.1.0] - 2026-01-26

### Added

- Initial release of rsmarisa, a pure Rust port of marisa-trie
- LOUDS (Level-Order Unary Degree Sequence) trie implementation
- Core operations:
  - Lookup: exact string matching
  - Reverse lookup: restore key from ID
  - Common prefix search: find all prefixes of a query string
  - Predictive search: find all keys with a given prefix
- Binary I/O with full C++ marisa-trie compatibility
  - Save and load tries to/from files
  - Byte-for-byte identical output to C++ marisa-trie 0.3.1
- CLI tools with `rsmarisa-` prefix:
  - `rsmarisa-build`: build a dictionary from text input
  - `rsmarisa-lookup`: look up keys in a dictionary
  - `rsmarisa-common-prefix-search`: find prefix matches
  - `rsmarisa-predictive-search`: find keys with given prefix
  - `rsmarisa-reverse-lookup`: restore keys from IDs
  - `rsmarisa-dump`: dump dictionary contents
- Comprehensive test suite with 314 tests
- Examples demonstrating basic usage and file I/O

### Fixed

- Use-after-free bugs in `reverse_lookup()` and `predictive_search()`
  - Fixed memory safety issues where keys pointed to freed temporary buffers
  - Now properly uses agent's state buffer for key storage
- Lookup failures for tries with 7+ keys
  - Fixed ReverseKey substring extraction in tail building
  - Corrected reverse index calculation in `build_current_trie_reverse()`
- Tail entry sort order to match C++ behavior (ascending order)
- Binary compatibility issues ensuring byte-identical output
- Query position synchronization in multi-trie `match_()` operations

### Technical Details

- Rust edition: 2021
- Minimum supported Rust version (MSRV): 1.70
- Based on marisa-trie 0.3.1 (commit: 4ef33cc5)
- License: BSD-2-Clause (same as original)

[0.1.0]: https://github.com/tokuhirom/rsmarisa/releases/tag/v0.1.0
