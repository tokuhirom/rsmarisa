# Benchmarks

Speed compared to C++ marisa-trie, and what was tried to improve it.

## How to measure

`examples/marisa_benchmark.rs` is a port of `marisa-benchmark` and prints the same table.
It does not read weights, so use a key list without a trailing `\t<number>`.

```bash
cargo run --release --example marisa_benchmark -- -N 3 -n 3 keys.txt
marisa-benchmark -s -N 3 -n 3 keys.txt
```

Shuffle the key list, otherwise neighboring queries hit the same cache lines.
On a shared machine, alternate the programs and take the minimum of several runs.

## Results (2026-12-24)

Xeon 2.60GHz (cloud VM), rustc 1.97.0, g++ 13.3.0, 3 tries, default options.
The keys come from the akaza system dictionary, shuffled.
"C++" is the default CMake build of 38180f6, "C++ native" has `ENABLE_NATIVE_CODE=ON`.

### Build (ms, minimum of 4)

| keys | before | after | C++ | C++ native |
|---|---:|---:|---:|---:|
| 1,141,333 `surface/reading` pairs (45 MB) | 3043 | 1892 | 2372 | 2333 |
| 988,513 readings (23 MB) | 1333 | 884 | 1161 | 1211 |

### Search (ns per query, up to 200,000 queries on the same mapped dictionary)

| dictionary | operation | before | after | C++ |
|---|---|---:|---:|---:|
| 20,000 readings (157 KB) | lookup | 745 | 675 | 743 |
| | reverse lookup | 569 | 548 | 632 |
| | common prefix search | 755 | 675 | 750 |
| | predictive search | 828 | 754 | 813 |
| 988,513 readings (4.1 MB) | lookup | 1234 | 1149 | 1188 |
| | reverse lookup | 895 | 855 | 980 |
| | common prefix search | 1308 | 1183 | 1270 |
| | predictive search | 2144 | 1987 | 2090 |
| 1,141,333 pairs (15 MB) | lookup | 3035 | 2879 | 2965 |
| | reverse lookup | 2287 | 2251 | 2289 |
| | common prefix search | 2941 | 2724 | 3017 |
| | predictive search | 2858 | 2883 | 3065 |

Differences of a few percent are within the noise, in particular for the 15 MB dictionary, where cache misses dominate.
In a separate round, C++ native was about 5-10% faster than "after" at searching.

## What worked

- Build: sort small items that hold the next 8 bytes of each key, instead of reading a byte through each key's pointer per comparison.
- Build: compute the common prefix length of neighboring keys once after sorting, instead of comparing their bytes again for every node.
- Search: pick the relative rank in `rank1()` with a shift instead of a jump.
- Search: borrow the query and the state from the agent once per search, and copy tails as slices.

## What did not work

- Finding the unit in `select0()` / `select1()` without branches: up to 10% slower for reverse lookup in large dictionaries. A predicted branch lets the CPU start loading the next cache line early.
- Compiling `rank1()` / `select0()` / `select1()` a second time with BMI2 and POPCNT, chosen at run time: no measurable difference to detecting BMI2 only for the bit select.
- Reordering the elements in place after the sort, one cycle at a time: slower than copying them out, because each step has to wait for the previous cache miss.
