//! Keyset for collecting keys to build a trie.
//!
//! Ported from:
//! - include/marisa/keyset.h
//! - lib/marisa/keyset.cc

use crate::key::Key;
use std::io;

/// Block sizes for memory allocation.
const BASE_BLOCK_SIZE: usize = 4096;
const EXTRA_BLOCK_SIZE: usize = 1024;

/// Block number that marks a string stored in `Keyset::extra_blocks`.
const EXTRA_BLOCK: u32 = u32::MAX;

/// Location of a key string in a keyset, with the key's ID or weight.
#[derive(Clone, Copy, Default)]
struct Entry {
    /// Index in `base_blocks`, or `EXTRA_BLOCK`.
    block: u32,
    /// Offset in the base block, or the index in `extra_blocks`.
    offset: u32,
    /// Length of the key string.
    length: u32,
    /// ID, or the bits of the weight (a union in the original C++).
    id_or_weight: u32,
}

/// Keyset collects keys for trie construction.
///
/// Key strings are copied into blocks to minimize allocations.
///
/// Note: Original C++ stores `Key` objects that point into the blocks. The Rust
/// version stores the location of each string and creates a [`Key`] on access.
#[derive(Default)]
pub struct Keyset {
    /// Blocks of base size for normal string storage.
    base_blocks: Vec<Box<[u8; BASE_BLOCK_SIZE]>>,
    /// Blocks for strings larger than EXTRA_BLOCK_SIZE.
    extra_blocks: Vec<Box<[u8]>>,
    /// Location and ID or weight of each key.
    entries: Vec<Entry>,
    /// Current write position in the current base block.
    ptr_offset: usize,
    /// Available space remaining in current base block.
    avail: usize,
    /// Total length of all key strings.
    total_length: usize,
}

impl Keyset {
    /// Creates a new empty keyset.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a key to the keyset, with its ID or weight.
    pub fn push_back_key(&mut self, key: Key<'_>) {
        // A key's length always fits in u32
        self.push_entry(key.as_bytes(), None, key.id() as u32);
    }

    /// Adds a key with an end marker character.
    pub fn push_back_key_with_marker(&mut self, key: Key<'_>, end_marker: u8) {
        self.push_entry(key.as_bytes(), Some(end_marker), key.id() as u32);
    }

    /// Adds a string to the keyset with default weight of 1.0.
    pub fn push_back_str(&mut self, s: &str) -> io::Result<()> {
        self.push_back_bytes(s.as_bytes(), 1.0)
    }

    /// Adds bytes to the keyset with specified weight.
    pub fn push_back_bytes(&mut self, bytes: &[u8], weight: f32) -> io::Result<()> {
        if bytes.len() > u32::MAX as usize {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Key too long"));
        }

        self.push_entry(bytes, None, weight.to_bits());
        Ok(())
    }

    /// Returns the key at the specified index.
    ///
    /// # Panics
    ///
    /// Panics if index is out of bounds.
    pub fn get(&self, i: usize) -> Key<'_> {
        assert!(i < self.entries.len(), "Index out of bounds");
        let entry = self.entries[i];
        let offset = entry.offset as usize;
        let length = entry.length as usize;
        let mut key = Key::new();
        key.set_bytes(if entry.block == EXTRA_BLOCK {
            &self.extra_blocks[offset][..length]
        } else {
            &self.base_blocks[entry.block as usize][offset..offset + length]
        });
        key.set_id(entry.id_or_weight as usize);
        key
    }

    /// Sets the ID of the key at the specified index. This overwrites the weight.
    ///
    /// # Panics
    ///
    /// Panics if index is out of bounds or the ID is larger than `u32::MAX`.
    pub fn set_id(&mut self, i: usize, id: usize) {
        assert!(i < self.entries.len(), "Index out of bounds");
        assert!(id <= u32::MAX as usize, "ID too large");
        self.entries[i].id_or_weight = id as u32;
    }

    /// Sets the weight of the key at the specified index. This overwrites the ID.
    ///
    /// # Panics
    ///
    /// Panics if index is out of bounds.
    pub fn set_weight(&mut self, i: usize, weight: f32) {
        assert!(i < self.entries.len(), "Index out of bounds");
        self.entries[i].id_or_weight = weight.to_bits();
    }

    /// Returns the number of keys in the keyset.
    pub fn num_keys(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if the keyset is empty.
    pub fn empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the number of keys (alias for num_keys).
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// Returns the total length of all key strings.
    pub fn total_length(&self) -> usize {
        self.total_length
    }

    /// Resets the keyset to reuse allocated memory.
    pub fn reset(&mut self) {
        self.ptr_offset = 0;
        self.avail = 0;
        self.entries.clear();
        self.total_length = 0;
        // Keep allocated blocks for reuse
    }

    /// Clears all data and frees memory.
    pub fn clear(&mut self) {
        *self = Keyset::new();
    }

    /// Swaps with another keyset.
    pub fn swap(&mut self, other: &mut Keyset) {
        std::mem::swap(self, other);
    }

    /// Copies a string into the blocks and records its location.
    fn push_entry(&mut self, bytes: &[u8], end_marker: Option<u8>, id_or_weight: u32) {
        let size = bytes.len() + usize::from(end_marker.is_some());
        let (block, offset) = if size > EXTRA_BLOCK_SIZE {
            // For large strings, use an extra block
            let mut data = Vec::with_capacity(size);
            data.extend_from_slice(bytes);
            data.extend(end_marker);
            self.extra_blocks.push(data.into_boxed_slice());
            (EXTRA_BLOCK, self.extra_blocks.len() - 1)
        } else {
            // Need a new base block?
            if self.base_blocks.is_empty() || size > self.avail {
                self.append_base_block();
            }

            let block_idx = self.base_blocks.len() - 1;
            let offset = self.ptr_offset;
            let space = &mut self.base_blocks[block_idx][offset..offset + size];
            space[..bytes.len()].copy_from_slice(bytes);
            if let Some(marker) = end_marker {
                space[bytes.len()] = marker;
            }

            self.ptr_offset += size;
            self.avail -= size;
            (block_idx as u32, offset)
        };

        self.entries.push(Entry {
            block,
            offset: offset as u32,
            length: bytes.len() as u32,
            id_or_weight,
        });
        self.total_length += bytes.len();
    }

    /// Appends a new base block for string storage.
    fn append_base_block(&mut self) {
        self.base_blocks.push(Box::new([0u8; BASE_BLOCK_SIZE]));
        self.ptr_offset = 0;
        self.avail = BASE_BLOCK_SIZE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keyset_new() {
        let keyset = Keyset::new();
        assert_eq!(keyset.size(), 0);
        assert_eq!(keyset.total_length(), 0);
        assert!(keyset.empty());
    }

    #[test]
    fn test_keyset_default() {
        let keyset = Keyset::default();
        assert_eq!(keyset.size(), 0);
    }

    #[test]
    fn test_keyset_push_back_str() {
        let mut keyset = Keyset::new();

        keyset.push_back_str("hello").unwrap();
        keyset.push_back_str("world").unwrap();

        assert_eq!(keyset.size(), 2);
        assert_eq!(keyset.total_length(), 10);
        assert_eq!(keyset.get(0).as_str(), "hello");
        assert_eq!(keyset.get(1).as_str(), "world");
    }

    #[test]
    fn test_keyset_push_back_bytes() {
        let mut keyset = Keyset::new();

        keyset.push_back_bytes(b"test", 2.5).unwrap();

        assert_eq!(keyset.size(), 1);
        assert_eq!(keyset.get(0).as_bytes(), b"test");
        assert!((keyset.get(0).weight() - 2.5).abs() < 0.001);
    }

    #[test]
    fn test_keyset_push_back_key() {
        let mut keyset = Keyset::new();
        let s = "example";

        let mut key = Key::new();
        key.set_str(s);
        key.set_id(42);

        keyset.push_back_key(key);

        assert_eq!(keyset.size(), 1);
        assert_eq!(keyset.get(0).as_str(), "example");
        assert_eq!(keyset.get(0).id(), 42);
    }

    #[test]
    fn test_keyset_push_back_key_with_marker() {
        let mut keyset = Keyset::new();
        let s = "test";

        let mut key = Key::new();
        key.set_str(s);
        key.set_id(10);

        keyset.push_back_key_with_marker(key, b'\0');

        assert_eq!(keyset.size(), 1);
        assert_eq!(keyset.get(0).as_str(), "test");
        // End marker is not included in the key length
    }

    #[test]
    fn test_keyset_set_id() {
        let mut keyset = Keyset::new();
        keyset.push_back_str("hello").unwrap();

        keyset.set_id(0, 99);
        assert_eq!(keyset.get(0).id(), 99);
    }

    #[test]
    fn test_keyset_reset() {
        let mut keyset = Keyset::new();
        keyset.push_back_str("hello").unwrap();
        keyset.push_back_str("world").unwrap();

        assert_eq!(keyset.size(), 2);

        keyset.reset();

        assert_eq!(keyset.size(), 0);
        assert_eq!(keyset.total_length(), 0);
    }

    #[test]
    fn test_keyset_clear() {
        let mut keyset = Keyset::new();
        keyset.push_back_str("hello").unwrap();

        keyset.clear();

        assert_eq!(keyset.size(), 0);
        assert_eq!(keyset.total_length(), 0);
    }

    #[test]
    fn test_keyset_swap() {
        let mut ks1 = Keyset::new();
        ks1.push_back_str("one").unwrap();

        let mut ks2 = Keyset::new();
        ks2.push_back_str("two").unwrap();
        ks2.push_back_str("three").unwrap();

        ks1.swap(&mut ks2);

        assert_eq!(ks1.size(), 2);
        assert_eq!(ks1.get(0).as_str(), "two");
        assert_eq!(ks2.size(), 1);
        assert_eq!(ks2.get(0).as_str(), "one");
    }

    #[test]
    fn test_keyset_many_keys() {
        let mut keyset = Keyset::new();

        // Push enough keys to trigger multiple blocks
        for i in 0..1000 {
            keyset.push_back_str(&format!("key{}", i)).unwrap();
        }

        assert_eq!(keyset.size(), 1000);

        // Verify some keys
        assert_eq!(keyset.get(0).as_str(), "key0");
        assert_eq!(keyset.get(500).as_str(), "key500");
        assert_eq!(keyset.get(999).as_str(), "key999");
    }

    #[test]
    fn test_keyset_large_string() {
        let mut keyset = Keyset::new();

        // String larger than EXTRA_BLOCK_SIZE
        let large_str = "x".repeat(2000);
        keyset.push_back_str(&large_str).unwrap();

        assert_eq!(keyset.size(), 1);
        assert_eq!(keyset.get(0).as_str(), large_str);
    }

    #[test]
    #[should_panic(expected = "Index out of bounds")]
    fn test_keyset_get_out_of_bounds() {
        let keyset = Keyset::new();
        keyset.get(0);
    }

    #[test]
    fn test_keyset_empty() {
        let mut keyset = Keyset::new();
        assert!(keyset.empty());

        keyset.push_back_str("test").unwrap();
        assert!(!keyset.empty());
    }
}
