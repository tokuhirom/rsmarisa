//! Sorting algorithms for trie construction.
//!
//! Ported from: lib/marisa/grimoire/algorithm/sort.h
//!
//! This module implements depth-based string sorting using a hybrid approach
//! of quicksort and insertion sort, optimized for trie construction.

use std::cmp::Ordering;

/// Threshold for switching from quicksort to insertion sort.
const INSERTION_SORT_THRESHOLD: usize = 16;

/// Number of bytes kept in `Item::window`.
const WINDOW: usize = 8;

/// Trait for types that can be sorted by this algorithm.
///
/// Types must support indexed access to bytes and provide a length.
pub trait Sortable {
    /// Returns the byte at the given index, or None if index >= length.
    fn get(&self, index: usize) -> Option<u8>;

    /// Returns the length of the sortable element.
    fn length(&self) -> usize;

    /// Returns the `WINDOW` bytes from `depth` as a big-endian integer.
    ///
    /// Bytes past the end are 0.
    fn window(&self, depth: usize) -> u64 {
        (depth..depth + WINDOW).fold(0, |window, i| {
            (window << 8) | u64::from(self.get(i).unwrap_or(0))
        })
    }
}

/// Implements `Sortable::window()` for a string whose rest is `rest`.
#[inline]
pub(crate) fn window_of(rest: &[u8]) -> u64 {
    match rest.first_chunk::<WINDOW>() {
        Some(chunk) => u64::from_be_bytes(*chunk),
        None => {
            let mut chunk = [0; WINDOW];
            chunk[..rest.len()].copy_from_slice(rest);
            u64::from_be_bytes(chunk)
        }
    }
}

/// Implements `Sortable::window()` for a string that is read from the end, and
/// whose rest is `rest`.
#[inline]
pub(crate) fn reverse_window_of(rest: &[u8]) -> u64 {
    match rest.last_chunk::<WINDOW>() {
        Some(chunk) => u64::from_le_bytes(*chunk),
        None => {
            let mut chunk = [0; WINDOW];
            chunk[WINDOW - rest.len()..].copy_from_slice(rest);
            u64::from_le_bytes(chunk)
        }
    }
}

/// What the sort moves around in place of the elements themselves.
///
// Note: The C++ implementation sorts the elements directly and reads one byte
// through their pointer for every comparison. The strings are scattered over
// memory, so nearly each of these reads is a cache miss. Keeping the next few
// bytes next to each other makes a pass over the elements sequential. The
// comparisons, and so the resulting order, are the same as in C++.
#[derive(Clone, Copy)]
struct Item {
    /// The bytes from the start of the current window.
    window: u64,
    /// Position of the element in the unsorted data.
    index: u32,
    /// Length of the element.
    length: u32,
}

impl Item {
    /// Gets the label (byte value) at `depth`, for a window starting at `base`.
    ///
    /// Returns -1 if depth >= length (end-of-string marker).
    #[inline]
    fn label(&self, depth: usize, base: usize) -> i32 {
        debug_assert!((base..base + WINDOW).contains(&depth));
        if depth < self.length as usize {
            (self.window >> (8 * (WINDOW - 1 - (depth - base)))) as u8 as i32
        } else {
            -1
        }
    }
}

/// Computes the median of three labels for pivot selection.
fn median(x: i32, y: i32, z: i32) -> i32 {
    if x < y {
        if y < z {
            y
        } else if x < z {
            z
        } else {
            x
        }
    } else if x < z {
        x
    } else if y < z {
        z
    } else {
        y
    }
}

/// Compares two items whose first `base` bytes are equal.
#[inline]
fn compare<T: Sortable>(data: &[T], lhs: &Item, rhs: &Item, base: usize) -> Ordering {
    if lhs.window != rhs.window {
        return lhs.window.cmp(&rhs.window);
    }

    let end = base + WINDOW;
    if lhs.length as usize > end && rhs.length as usize > end {
        let (lhs, rhs) = (&data[lhs.index as usize], &data[rhs.index as usize]);
        for i in end..lhs.length().min(rhs.length()) {
            match lhs.get(i).cmp(&rhs.get(i)) {
                Ordering::Equal => {}
                order => return order,
            }
        }
    }
    // One is a prefix of the other
    lhs.length.cmp(&rhs.length)
}

/// Insertion sort for small ranges.
///
/// Returns the number of unique strings.
fn insertion_sort<T: Sortable>(data: &[T], items: &mut [Item], base: usize) -> usize {
    if items.is_empty() {
        return 0;
    }

    let mut count = 1;
    for i in 1..items.len() {
        let mut result = Ordering::Equal;
        for j in (1..=i).rev() {
            result = compare(data, &items[j - 1], &items[j], base);
            if result != Ordering::Greater {
                break;
            }
            items.swap(j - 1, j);
        }
        if result != Ordering::Equal {
            count += 1;
        }
    }
    count
}

/// Depth-based quicksort implementation.
///
/// This is a three-way quicksort optimized for string sorting, using
/// the depth parameter to compare strings character by character.
///
/// Returns the count of unique string prefixes.
///
/// `base` is where the windows of `items` start, at most `depth`.
fn sort_impl<T: Sortable>(
    data: &[T],
    items: &mut [Item],
    mut depth: usize,
    mut base: usize,
) -> usize {
    let mut count = 0;
    let mut l = 0;
    let mut r = items.len();

    while (r - l) > INSERTION_SORT_THRESHOLD {
        if depth == base + WINDOW {
            base = depth;
            for item in &mut items[l..r] {
                item.window = data[item.index as usize].window(base);
            }
        }

        let mut pl = l;
        let mut pr = r;
        let mut pivot_l = l;
        let mut pivot_r = r;

        // Select pivot using median-of-three
        let pivot = median(
            items[l].label(depth, base),
            items[l + (r - l) / 2].label(depth, base),
            items[r - 1].label(depth, base),
        );

        loop {
            // Move pl forward past elements less than or equal to pivot
            while pl < pr {
                let label = items[pl].label(depth, base);
                if label > pivot {
                    break;
                } else if label == pivot {
                    items.swap(pl, pivot_l);
                    pivot_l += 1;
                }
                pl += 1;
            }

            // Move pr backward past elements greater than or equal to pivot
            while pl < pr {
                pr -= 1;
                let label = items[pr].label(depth, base);
                if label < pivot {
                    break;
                } else if label == pivot {
                    pivot_r -= 1;
                    items.swap(pr, pivot_r);
                }
            }

            if pl >= pr {
                break;
            }

            items.swap(pl, pr);
            pl += 1;
        }

        // Move pivot elements to the middle
        while pivot_l > l {
            pivot_l -= 1;
            pl -= 1;
            items.swap(pivot_l, pl);
        }
        while pivot_r < r {
            items.swap(pivot_r, pr);
            pivot_r += 1;
            pr += 1;
        }

        // Recursively sort partitions
        if ((pl - l) > (pr - pl)) || ((r - pr) > (pr - pl)) {
            // Middle partition (equal to pivot)
            if pr - pl == 1 {
                count += 1;
            } else if pr - pl > 1 {
                if pivot == -1 {
                    count += 1;
                } else {
                    count += sort_impl(data, &mut items[pl..pr], depth + 1, base);
                }
            }

            // Choose smaller partition to recurse on
            if (pl - l) < (r - pr) {
                if pl - l == 1 {
                    count += 1;
                } else if pl - l > 1 {
                    count += sort_impl(data, &mut items[l..pl], depth, base);
                }
                l = pr;
            } else {
                if r - pr == 1 {
                    count += 1;
                } else if r - pr > 1 {
                    count += sort_impl(data, &mut items[pr..r], depth, base);
                }
                r = pl;
            }
        } else {
            // Recurse on left partition
            if pl - l == 1 {
                count += 1;
            } else if pl - l > 1 {
                count += sort_impl(data, &mut items[l..pl], depth, base);
            }

            // Recurse on right partition
            if r - pr == 1 {
                count += 1;
            } else if r - pr > 1 {
                count += sort_impl(data, &mut items[pr..r], depth, base);
            }

            // Continue with middle partition
            l = pl;
            r = pr;
            if pr - pl == 1 {
                count += 1;
            } else if pr - pl > 1 {
                if pivot == -1 {
                    l = r;
                    count += 1;
                } else {
                    // Keep sorting the middle partition in this loop
                    depth += 1;
                }
            }
        }
    }

    // Use insertion sort for small ranges
    if r - l > 1 {
        count += insertion_sort(data, &mut items[l..r], base);
    }

    count
}

/// Sorts a slice of sortable elements.
///
/// This function implements a depth-based string sorting algorithm
/// optimized for trie construction. It returns the count of unique
/// string prefixes found during sorting.
///
/// # Arguments
///
/// * `data` - Mutable slice of elements to sort
///
/// # Returns
///
/// The count of unique string prefixes
pub fn sort<T: Sortable + Clone>(data: &mut [T]) -> usize {
    assert!(data.len() <= u32::MAX as usize, "Too many elements");

    let mut items: Vec<Item> = data
        .iter()
        .enumerate()
        .map(|(i, element)| Item {
            window: element.window(0),
            index: i as u32,
            length: element.length() as u32,
        })
        .collect();
    let count = sort_impl(data, &mut items, 0, 0);

    let sorted: Vec<T> = items
        .iter()
        .map(|item| data[item.index as usize].clone())
        .collect();
    data.clone_from_slice(&sorted);

    count
}

#[cfg(test)]
mod tests {
    use super::*;

    // Simple wrapper for testing
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct TestString {
        data: Vec<u8>,
    }

    impl TestString {
        fn new(s: &str) -> Self {
            TestString {
                data: s.as_bytes().to_vec(),
            }
        }
    }

    impl Sortable for TestString {
        fn get(&self, index: usize) -> Option<u8> {
            self.data.get(index).copied()
        }

        fn length(&self) -> usize {
            self.data.len()
        }
    }

    fn items(data: &[TestString], base: usize) -> Vec<Item> {
        data.iter()
            .enumerate()
            .map(|(i, s)| Item {
                window: s.window(base),
                index: i as u32,
                length: s.length() as u32,
            })
            .collect()
    }

    fn compare_str(lhs: &str, rhs: &str, base: usize) -> Ordering {
        let data = [TestString::new(lhs), TestString::new(rhs)];
        let items = items(&data, base);
        compare(&data, &items[0], &items[1], base)
    }

    #[test]
    fn test_label() {
        let data = [TestString::new("hello, world")];
        let item = items(&data, 0)[0];
        assert_eq!(item.label(0, 0), b'h' as i32);
        assert_eq!(item.label(4, 0), b'o' as i32);

        let item = items(&data, 8)[0];
        assert_eq!(item.label(8, 8), b'o' as i32);
        assert_eq!(item.label(11, 8), b'd' as i32);
        assert_eq!(item.label(12, 8), -1);
    }

    #[test]
    fn test_window_of() {
        // Rust-specific: The fast paths must agree with Sortable::window()
        let bytes: Vec<u8> = (1..=20).collect();
        for length in 0..=bytes.len() {
            let forward = TestString {
                data: bytes[..length].to_vec(),
            };
            let mut reverse = forward.clone();
            reverse.data.reverse();
            for depth in 0..=length {
                assert_eq!(
                    window_of(&bytes[depth..length]),
                    forward.window(depth),
                    "length {length}, depth {depth}"
                );
                assert_eq!(
                    reverse_window_of(&bytes[..length - depth]),
                    reverse.window(depth),
                    "length {length}, depth {depth}"
                );
            }
        }
    }

    #[test]
    fn test_median() {
        for (x, y, z) in [(1, 2, 3), (1, 3, 2), (2, 1, 3), (2, 3, 1), (3, 1, 2)] {
            assert_eq!(median(x, y, z), 2);
        }
        assert_eq!(median(3, 2, 1), 2);
        assert_eq!(median(-1, -1, 5), -1);
    }

    #[test]
    fn test_compare() {
        assert_eq!(compare_str("apple", "banana", 0), Ordering::Less);
        assert_eq!(compare_str("banana", "apple", 0), Ordering::Greater);
        assert_eq!(compare_str("apple", "apple", 0), Ordering::Equal);
    }

    #[test]
    fn test_compare_with_base() {
        // Differences inside and after the window
        assert_eq!(compare_str("12345678a", "12345678b", 8), Ordering::Less);
        assert_eq!(compare_str("12345678a", "12345678b", 0), Ordering::Less);
        assert_eq!(compare_str("12345678b", "12345678a", 0), Ordering::Greater);
        assert_eq!(compare_str("123456789", "123456789", 0), Ordering::Equal);
    }

    #[test]
    fn test_compare_prefix() {
        assert_eq!(compare_str("app", "apple", 0), Ordering::Less); // Shorter is less
        assert_eq!(compare_str("apple", "app", 0), Ordering::Greater); // Longer is greater
        assert_eq!(compare_str("12345678", "123456789", 0), Ordering::Less);
        // NUL bytes look like the padding after the end
        assert_eq!(compare_str("a", "a\0", 0), Ordering::Less);
        assert_eq!(compare_str("a\0\0", "a\0", 0), Ordering::Greater);
    }

    #[test]
    fn test_insertion_sort_simple() {
        let data = ["cherry", "apple", "banana", "apple"].map(TestString::new);
        let mut items = items(&data, 0);

        assert_eq!(insertion_sort(&data, &mut items, 0), 3);

        let order: Vec<u32> = items.iter().map(|item| item.index).collect();
        assert_eq!(order, [1, 3, 2, 0]);
    }

    #[test]
    fn test_insertion_sort_empty() {
        let data: [TestString; 0] = [];
        assert_eq!(insertion_sort(&data, &mut [], 0), 0);
    }

    #[test]
    fn test_sort_simple() {
        let mut data = vec![
            TestString::new("cherry"),
            TestString::new("apple"),
            TestString::new("banana"),
            TestString::new("date"),
        ];

        sort(&mut data);

        assert_eq!(data[0].data, b"apple");
        assert_eq!(data[1].data, b"banana");
        assert_eq!(data[2].data, b"cherry");
        assert_eq!(data[3].data, b"date");
    }

    #[test]
    fn test_sort_with_common_prefixes() {
        let mut data = vec![
            TestString::new("test"),
            TestString::new("testing"),
            TestString::new("tester"),
            TestString::new("tea"),
        ];

        sort(&mut data);

        assert_eq!(data[0].data, b"tea");
        assert_eq!(data[1].data, b"test");
        assert_eq!(data[2].data, b"tester");
        assert_eq!(data[3].data, b"testing");
    }

    #[test]
    fn test_sort_duplicates() {
        let mut data = vec![
            TestString::new("apple"),
            TestString::new("banana"),
            TestString::new("apple"),
            TestString::new("banana"),
        ];

        sort(&mut data);

        assert_eq!(data[0].data, b"apple");
        assert_eq!(data[1].data, b"apple");
        assert_eq!(data[2].data, b"banana");
        assert_eq!(data[3].data, b"banana");
    }

    #[test]
    fn test_sort_already_sorted() {
        let mut data = vec![
            TestString::new("apple"),
            TestString::new("banana"),
            TestString::new("cherry"),
        ];

        sort(&mut data);

        assert_eq!(data[0].data, b"apple");
        assert_eq!(data[1].data, b"banana");
        assert_eq!(data[2].data, b"cherry");
    }

    #[test]
    fn test_sort_reverse_sorted() {
        let mut data = vec![
            TestString::new("cherry"),
            TestString::new("banana"),
            TestString::new("apple"),
        ];

        sort(&mut data);

        assert_eq!(data[0].data, b"apple");
        assert_eq!(data[1].data, b"banana");
        assert_eq!(data[2].data, b"cherry");
    }

    #[test]
    fn test_sort_single_element() {
        let mut data = vec![TestString::new("apple")];

        sort(&mut data);

        assert_eq!(data[0].data, b"apple");
    }

    #[test]
    fn test_sort_empty() {
        let mut data: Vec<TestString> = vec![];

        sort(&mut data);

        assert_eq!(data.len(), 0);
    }

    #[test]
    fn test_sort_large_set() {
        let mut data = vec![
            TestString::new("zebra"),
            TestString::new("apple"),
            TestString::new("mango"),
            TestString::new("banana"),
            TestString::new("orange"),
            TestString::new("grape"),
            TestString::new("kiwi"),
            TestString::new("peach"),
            TestString::new("lemon"),
            TestString::new("cherry"),
            TestString::new("date"),
            TestString::new("fig"),
        ];

        sort(&mut data);

        assert_eq!(data[0].data, b"apple");
        assert_eq!(data[1].data, b"banana");
        assert_eq!(data[2].data, b"cherry");
        assert_eq!(data[11].data, b"zebra");
    }

    #[test]
    fn test_sort_count_return() {
        let mut data = vec![
            TestString::new("apple"),
            TestString::new("apple"),
            TestString::new("banana"),
        ];

        let count = sort(&mut data);

        // Should return count of unique prefixes
        assert!(count > 0);
    }

    #[test]
    fn test_sort_count_matches_unique_keys() {
        // Rust-specific: The count decides the cache size, so counting a
        // partition twice makes the output differ from C++ marisa-trie.
        let mut data: Vec<TestString> = (0..3000)
            .map(|i| TestString::new(&format!("key{:04}", i * 7 % 2000)))
            .collect();
        let count = sort(&mut data);

        assert!(data.windows(2).all(|w| w[0].data <= w[1].data));
        data.dedup();
        assert_eq!(count, data.len());
    }

    #[test]
    fn test_sort_long_common_prefixes() {
        // Rust-specific: Partitions that are split several windows deep, with
        // duplicates, prefixes of each other and NUL bytes
        let mut data = Vec::new();
        for i in 0..4000usize {
            let mut string = vec![b'x'; i * 31 % 40];
            string.extend((0..i % 5).map(|j| (i >> (2 * j)) as u8 % 3));
            data.push(TestString { data: string });
        }
        let mut expected: Vec<Vec<u8>> = data.iter().map(|s| s.data.clone()).collect();
        expected.sort();

        let count = sort(&mut data);

        assert!(data.iter().map(|s| &s.data).eq(expected.iter()));
        expected.dedup();
        assert_eq!(count, expected.len());
    }
}
