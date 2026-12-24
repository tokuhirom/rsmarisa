//! Agent for trie operations.
//!
//! Ported from:
//! - include/marisa/agent.h
//! - lib/marisa/agent.cc

use crate::grimoire::trie::state::State;
use crate::key::Key;
use crate::query::Query;
use std::io;

/// Where the string of the result key is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum KeySource {
    /// No result.
    #[default]
    Empty,
    /// The first `n` bytes of the query.
    QueryPrefix(usize),
    /// The key buffer in the state.
    StateBuf,
}

/// Agent holds a query, the search state, and the result key.
///
/// An agent can be reused for any number of searches.
///
/// Note: Original C++ keeps raw pointers to the caller's query string and to
/// its own buffers. The Rust version copies the query into a buffer that is
/// reused between searches, and [`Agent::key()`] borrows from the agent, so no
/// pointer can dangle.
#[derive(Clone, Default)]
pub struct Agent {
    /// Query string.
    query: Vec<u8>,
    /// Query ID for reverse lookup.
    query_id: usize,
    /// Where the result key string is stored.
    key_source: KeySource,
    /// ID of the result key.
    key_id: usize,
    /// Internal state for search operations.
    state: Option<Box<State>>,
}

impl Agent {
    /// Creates a new agent.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the query.
    pub fn query(&self) -> Query<'_> {
        let mut query = Query::new();
        query.set_bytes(&self.query);
        query.set_id(self.query_id);
        query
    }

    /// Returns the key found by the last successful search.
    ///
    /// Setting a new query string invalidates the key, and then its string is
    /// empty.
    #[inline]
    pub fn key(&self) -> Key<'_> {
        let mut key = Key::new();
        key.set_bytes(match self.key_source {
            KeySource::Empty => &[],
            KeySource::QueryPrefix(length) => &self.query[..length],
            KeySource::StateBuf => self.state.as_ref().map_or(&[], |state| state.key_buf()),
        });
        key.set_id(self.key_id);
        key
    }

    /// Sets the query to a string.
    ///
    /// The string is copied into the agent. This resets the search state.
    pub fn set_query_str(&mut self, s: &str) {
        self.set_query_bytes(s.as_bytes());
    }

    /// Sets the query to a byte slice.
    ///
    /// The bytes are copied into the agent. This resets the search state.
    pub fn set_query_bytes(&mut self, bytes: &[u8]) {
        if let Some(ref mut state) = self.state {
            state.reset();
        }
        self.key_source = KeySource::Empty;
        self.query.clear();
        self.query.extend_from_slice(bytes);
    }

    /// Sets the query to a key ID for reverse lookup.
    ///
    /// This resets the search state.
    pub fn set_query_id(&mut self, key_id: usize) {
        if let Some(ref mut state) = self.state {
            state.reset();
        }
        self.query_id = key_id;
    }

    /// Returns a mutable reference to the state if it exists.
    pub(crate) fn state_mut(&mut self) -> Option<&mut State> {
        self.state.as_deref_mut()
    }

    /// Returns the query bytes together with a mutable reference to the state.
    ///
    /// # Panics
    ///
    /// Panics if the state has not been initialized.
    #[inline]
    pub(crate) fn query_bytes_and_state_mut(&mut self) -> (&[u8], &mut State) {
        // Borrow each field directly so the compiler treats them as disjoint.
        let state = self
            .state
            .as_deref_mut()
            .expect("Agent must have state initialized");
        (&self.query, state)
    }

    /// Sets the result key ID.
    pub(crate) fn set_key_id(&mut self, id: usize) {
        self.key_id = id;
    }

    /// Makes the state's key buffer the result key string.
    pub(crate) fn set_key_from_state_buf(&mut self) {
        self.key_source = KeySource::StateBuf;
    }

    /// Makes the whole query the result key string.
    pub(crate) fn set_key_from_query(&mut self) {
        self.key_source = KeySource::QueryPrefix(self.query.len());
    }

    /// Makes a prefix of the query the result key string.
    pub(crate) fn set_key_from_query_prefix(&mut self, length: usize) {
        assert!(length <= self.query.len(), "Prefix length out of bounds");
        self.key_source = KeySource::QueryPrefix(length);
    }

    /// Returns true if the agent has state initialized.
    pub fn has_state(&self) -> bool {
        self.state.is_some()
    }

    /// Initializes the agent's state.
    ///
    /// # Errors
    ///
    /// Returns an error if the state is already initialized.
    pub fn init_state(&mut self) -> io::Result<()> {
        if self.state.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "State already initialized",
            ));
        }
        self.state = Some(Box::new(State::new()));
        Ok(())
    }

    /// Clears the agent to initial state.
    pub fn clear(&mut self) {
        *self = Agent::new();
    }

    /// Swaps with another agent.
    pub fn swap(&mut self, other: &mut Agent) {
        std::mem::swap(self, other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grimoire::trie::state::StatusCode;

    #[test]
    fn test_agent_new() {
        let agent = Agent::new();
        assert_eq!(agent.query().length(), 0);
        assert_eq!(agent.key().length(), 0);
        assert!(!agent.has_state());
    }

    #[test]
    fn test_agent_default() {
        let agent = Agent::default();
        assert_eq!(agent.query().length(), 0);
    }

    #[test]
    fn test_agent_set_query_str() {
        let mut agent = Agent::new();
        agent.set_query_str("hello");

        assert_eq!(agent.query().as_str(), "hello");
        assert_eq!(agent.query().length(), 5);
    }

    #[test]
    fn test_agent_set_query_bytes() {
        let mut agent = Agent::new();
        agent.set_query_bytes(b"world");

        assert_eq!(agent.query().as_bytes(), b"world");
        assert_eq!(agent.query().length(), 5);
    }

    #[test]
    fn test_agent_set_query_id() {
        let mut agent = Agent::new();
        agent.set_query_id(42);

        assert_eq!(agent.query().id(), 42);
    }

    #[test]
    fn test_agent_set_key_id() {
        let mut agent = Agent::new();
        agent.set_key_id(100);

        assert_eq!(agent.key().id(), 100);
    }

    #[test]
    fn test_agent_init_state() {
        let mut agent = Agent::new();
        assert!(!agent.has_state());

        agent.init_state().unwrap();
        assert!(agent.has_state());
    }

    #[test]
    fn test_agent_init_state_already_exists() {
        let mut agent = Agent::new();
        agent.init_state().unwrap();

        let result = agent.init_state();
        assert!(result.is_err());
    }

    #[test]
    fn test_agent_state_reset_on_set_query() {
        let mut agent = Agent::new();
        agent.init_state().unwrap();

        {
            let state = agent.state_mut().unwrap();
            state.set_status_code(StatusCode::EndOfPredictiveSearch);
        }

        // Setting query should reset state status code
        agent.set_query_str("new query");

        let state = agent.state_mut().unwrap();
        assert_eq!(state.status_code(), StatusCode::ReadyToAll);
    }

    #[test]
    fn test_agent_clear() {
        let mut agent = Agent::new();
        agent.set_query_str("test");
        agent.set_key_id(10);
        agent.init_state().unwrap();

        agent.clear();

        assert_eq!(agent.query().length(), 0);
        assert_eq!(agent.key().length(), 0);
        assert!(!agent.has_state());
    }

    #[test]
    fn test_agent_swap() {
        let s1 = "query1";
        let s2 = "query2";

        let mut a1 = Agent::new();
        a1.set_query_str(s1);
        a1.set_key_id(1);

        let mut a2 = Agent::new();
        a2.set_query_str(s2);
        a2.set_key_id(2);
        a2.init_state().unwrap();

        a1.swap(&mut a2);

        assert_eq!(a1.query().as_str(), "query2");
        assert_eq!(a1.key().id(), 2);
        assert!(a1.has_state());

        assert_eq!(a2.query().as_str(), "query1");
        assert_eq!(a2.key().id(), 1);
        assert!(!a2.has_state());
    }

    #[test]
    fn test_agent_clone() {
        let mut agent = Agent::new();
        agent.set_query_str("original");
        agent.set_key_id(42);
        agent.init_state().unwrap();

        let cloned = agent.clone();

        assert_eq!(cloned.query().as_str(), "original");
        assert_eq!(cloned.key().id(), 42);
        assert!(cloned.has_state());
    }

    // Rust-specific: the agent owns its query
    #[test]
    fn test_agent_query_outlives_source() {
        let mut agent = Agent::new();
        {
            let s = String::from("temporary");
            agent.set_query_str(&s);
        }
        assert_eq!(agent.query().as_str(), "temporary");
    }

    // Rust-specific: a new query invalidates the previous result
    #[test]
    fn test_agent_new_query_clears_key() {
        let mut agent = Agent::new();
        agent.set_query_str("long query");
        agent.set_key_from_query();
        assert_eq!(agent.key().as_str(), "long query");

        agent.set_query_str("x");
        assert_eq!(agent.key().as_str(), "");
    }

    // Rust-specific: a clone has its own buffers
    #[test]
    fn test_agent_clone_is_independent() {
        let mut agent = Agent::new();
        agent.init_state().unwrap();
        agent.state_mut().unwrap().key_buf_mut().extend(b"found");
        agent.set_key_from_state_buf();

        let cloned = agent.clone();
        drop(agent);
        assert_eq!(cloned.key().as_str(), "found");
    }
}
