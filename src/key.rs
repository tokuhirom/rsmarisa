//! Key type for trie operations.
//!
//! Ported from: include/marisa/key.h
//!
//! This is the public API Key type, distinct from grimoire::trie::Key
//! which is used internally.

use std::fmt;

/// Key represents a dictionary key with its string and metadata.
///
/// A key contains:
/// - A string, borrowed for `'a`
/// - Either an ID or a weight, sharing the same storage
///
/// Note: Original C++ stores a raw pointer and leaves its lifetime to the
/// caller. The Rust version borrows the string, so the compiler rejects a key
/// that outlives its data.
#[derive(Clone, Copy, Default)]
pub struct Key<'a> {
    /// Key string data.
    bytes: &'a [u8],
    /// ID, or the bits of the weight (a union in the original C++).
    id_or_weight: u32,
}

impl fmt::Debug for Key<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key")
            .field("bytes", &self.bytes)
            .field("id_or_weight", &self.id_or_weight)
            .finish()
    }
}

impl<'a> Key<'a> {
    /// Creates a new empty key.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the byte at the specified index.
    ///
    /// # Panics
    ///
    /// Panics if index is out of bounds.
    pub fn get(&self, i: usize) -> u8 {
        assert!(i < self.bytes.len(), "Index out of bounds");
        self.bytes[i]
    }

    /// Sets the key string from a string slice.
    pub fn set_str(&mut self, s: &'a str) {
        self.set_bytes(s.as_bytes());
    }

    /// Sets the key string from a byte slice.
    ///
    /// # Panics
    ///
    /// Panics if the slice is longer than `u32::MAX`.
    pub fn set_bytes(&mut self, bytes: &'a [u8]) {
        assert!(bytes.len() <= u32::MAX as usize, "Bytes too long");
        self.bytes = bytes;
    }

    /// Sets the key ID. This overwrites the weight.
    ///
    /// # Panics
    ///
    /// Panics if the ID is larger than `u32::MAX`.
    pub fn set_id(&mut self, id: usize) {
        assert!(id <= u32::MAX as usize, "ID too large");
        self.id_or_weight = id as u32;
    }

    /// Sets the key weight. This overwrites the ID.
    pub fn set_weight(&mut self, weight: f32) {
        self.id_or_weight = weight.to_bits();
    }

    /// Returns the key string as bytes.
    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the key string as a string slice.
    ///
    /// # Panics
    ///
    /// Panics if the bytes are not valid UTF-8.
    pub fn as_str(&self) -> &'a str {
        std::str::from_utf8(self.bytes).expect("Invalid UTF-8 in key")
    }

    /// Returns the length of the key string.
    pub fn length(&self) -> usize {
        self.bytes.len()
    }

    /// Returns the key ID.
    pub fn id(&self) -> usize {
        self.id_or_weight as usize
    }

    /// Returns the key weight.
    pub fn weight(&self) -> f32 {
        f32::from_bits(self.id_or_weight)
    }

    /// Clears the key.
    pub fn clear(&mut self) {
        *self = Key::new();
    }

    /// Swaps with another key.
    pub fn swap(&mut self, other: &mut Self) {
        std::mem::swap(self, other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_new() {
        let key = Key::new();
        assert_eq!(key.length(), 0);
        assert_eq!(key.id(), 0);
        assert_eq!(key.as_bytes(), &[]);
    }

    #[test]
    fn test_key_default() {
        let key = Key::default();
        assert_eq!(key.length(), 0);
    }

    #[test]
    fn test_key_set_str() {
        let s = "hello";
        let mut key = Key::new();
        key.set_str(s);

        assert_eq!(key.length(), 5);
        assert_eq!(key.as_str(), "hello");
        assert_eq!(key.as_bytes(), b"hello");
    }

    #[test]
    fn test_key_set_bytes() {
        let bytes = b"world";
        let mut key = Key::new();
        key.set_bytes(bytes);

        assert_eq!(key.length(), 5);
        assert_eq!(key.as_bytes(), b"world");
    }

    #[test]
    fn test_key_set_empty_bytes() {
        let mut key = Key::new();
        key.set_str("test");
        key.set_bytes(&[]);

        assert_eq!(key.length(), 0);
        assert_eq!(key.as_bytes(), &[]);
    }

    #[test]
    fn test_key_get() {
        let s = "test";
        let mut key = Key::new();
        key.set_str(s);

        assert_eq!(key.get(0), b't');
        assert_eq!(key.get(1), b'e');
        assert_eq!(key.get(2), b's');
        assert_eq!(key.get(3), b't');
    }

    #[test]
    #[should_panic(expected = "Index out of bounds")]
    fn test_key_get_out_of_bounds() {
        let s = "test";
        let mut key = Key::new();
        key.set_str(s);
        key.get(4);
    }

    #[test]
    fn test_key_set_id() {
        let mut key = Key::new();
        key.set_id(42);
        assert_eq!(key.id(), 42);
    }

    #[test]
    fn test_key_set_weight() {
        let mut key = Key::new();
        key.set_weight(3.15);
        assert!((key.weight() - 3.15).abs() < 0.001);
    }

    #[test]
    fn test_key_id_weight_union() {
        let mut key = Key::new();

        // Set as ID
        key.set_id(100);
        assert_eq!(key.id(), 100);

        // Overwrite with weight
        key.set_weight(2.5);
        assert!((key.weight() - 2.5).abs() < 0.001);
    }

    #[test]
    fn test_key_clear() {
        let mut key = Key::new();
        key.set_str("test");
        key.set_id(10);

        key.clear();

        assert_eq!(key.length(), 0);
        assert_eq!(key.id(), 0);
        assert_eq!(key.as_bytes(), &[]);
    }

    #[test]
    fn test_key_swap() {
        let s1 = "hello";
        let s2 = "world";

        let mut k1 = Key::new();
        k1.set_str(s1);
        k1.set_id(1);

        let mut k2 = Key::new();
        k2.set_str(s2);
        k2.set_id(2);

        k1.swap(&mut k2);

        assert_eq!(k1.as_str(), "world");
        assert_eq!(k1.id(), 2);
        assert_eq!(k2.as_str(), "hello");
        assert_eq!(k2.id(), 1);
    }

    #[test]
    fn test_key_with_unicode() {
        let s = "こんにちは";
        let mut key = Key::new();
        key.set_str(s);

        assert_eq!(key.length(), s.len());
        assert_eq!(key.as_str(), "こんにちは");
    }

    // Note: Cannot safely test set_str with length > u32::MAX
    // as creating such a string would require invalid operations.
}
