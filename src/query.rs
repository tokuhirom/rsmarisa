//! Query type for trie searches.
//!
//! Ported from: include/marisa/query.h

/// Query represents a search query with a string and optional ID.
///
/// A query can contain either:
/// - A string to search for, borrowed for `'a`
/// - An ID to reverse lookup
///
/// Note: Original C++ stores a raw pointer and leaves its lifetime to the
/// caller. The Rust version borrows the string.
#[derive(Clone, Copy, Debug, Default)]
pub struct Query<'a> {
    /// Query string data.
    bytes: &'a [u8],
    /// Query ID for reverse lookup.
    id: usize,
}

impl<'a> Query<'a> {
    /// Creates a new empty query.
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

    /// Sets the query string from a string slice.
    pub fn set_str(&mut self, s: &'a str) {
        self.bytes = s.as_bytes();
    }

    /// Sets the query string from a byte slice.
    pub fn set_bytes(&mut self, bytes: &'a [u8]) {
        self.bytes = bytes;
    }

    /// Sets the query ID for reverse lookup.
    pub fn set_id(&mut self, id: usize) {
        self.id = id;
    }

    /// Returns the query string as bytes.
    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the query string as a string slice.
    ///
    /// # Panics
    ///
    /// Panics if the bytes are not valid UTF-8.
    pub fn as_str(&self) -> &'a str {
        std::str::from_utf8(self.bytes).expect("Invalid UTF-8 in query")
    }

    /// Returns the length of the query string.
    pub fn length(&self) -> usize {
        self.bytes.len()
    }

    /// Returns the query ID.
    pub fn id(&self) -> usize {
        self.id
    }

    /// Clears the query.
    pub fn clear(&mut self) {
        *self = Query::new();
    }

    /// Swaps with another query.
    pub fn swap(&mut self, other: &mut Self) {
        std::mem::swap(self, other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_query_new() {
        let query = Query::new();
        assert_eq!(query.length(), 0);
        assert_eq!(query.id(), 0);
        assert_eq!(query.as_bytes(), &[]);
    }

    #[test]
    fn test_query_default() {
        let query = Query::default();
        assert_eq!(query.length(), 0);
    }

    #[test]
    fn test_query_set_str() {
        let s = "hello";
        let mut query = Query::new();
        query.set_str(s);

        assert_eq!(query.length(), 5);
        assert_eq!(query.as_str(), "hello");
        assert_eq!(query.as_bytes(), b"hello");
    }

    #[test]
    fn test_query_set_bytes() {
        let bytes = b"world";
        let mut query = Query::new();
        query.set_bytes(bytes);

        assert_eq!(query.length(), 5);
        assert_eq!(query.as_bytes(), b"world");
    }

    #[test]
    fn test_query_set_empty_bytes() {
        let mut query = Query::new();
        query.set_str("test");
        query.set_bytes(&[]);

        assert_eq!(query.length(), 0);
        assert_eq!(query.as_bytes(), &[]);
    }

    #[test]
    fn test_query_get() {
        let s = "test";
        let mut query = Query::new();
        query.set_str(s);

        assert_eq!(query.get(0), b't');
        assert_eq!(query.get(1), b'e');
        assert_eq!(query.get(2), b's');
        assert_eq!(query.get(3), b't');
    }

    #[test]
    #[should_panic(expected = "Index out of bounds")]
    fn test_query_get_out_of_bounds() {
        let s = "test";
        let mut query = Query::new();
        query.set_str(s);
        query.get(4);
    }

    #[test]
    fn test_query_set_id() {
        let mut query = Query::new();
        query.set_id(42);
        assert_eq!(query.id(), 42);
    }

    #[test]
    fn test_query_clear() {
        let mut query = Query::new();
        query.set_str("test");
        query.set_id(10);

        query.clear();

        assert_eq!(query.length(), 0);
        assert_eq!(query.id(), 0);
        assert_eq!(query.as_bytes(), &[]);
    }

    #[test]
    fn test_query_swap() {
        let s1 = "hello";
        let s2 = "world";

        let mut q1 = Query::new();
        q1.set_str(s1);
        q1.set_id(1);

        let mut q2 = Query::new();
        q2.set_str(s2);
        q2.set_id(2);

        q1.swap(&mut q2);

        assert_eq!(q1.as_str(), "world");
        assert_eq!(q1.id(), 2);
        assert_eq!(q2.as_str(), "hello");
        assert_eq!(q2.id(), 1);
    }

    #[test]
    fn test_query_with_unicode() {
        let s = "こんにちは";
        let mut query = Query::new();
        query.set_str(s);

        assert_eq!(query.length(), s.len());
        assert_eq!(query.as_str(), "こんにちは");
    }
}
