//! The one type decrypted material is allowed to live in.
//!
//! Spec 0001 makes this a property of the type system rather than a rule people
//! remember: anything that came out of the bundled GPG process is carried in
//! [`SecretBytes`], whose `Debug` is redacted, which has no `Display` at all,
//! and whose memory is wiped when it drops. Reading the bytes is an explicit
//! call ([`SecretBytes::expose`]), so every place that handles plaintext is
//! greppable.

use std::fmt;

use secrecy::{ExposeSecret, SecretBox};

/// Bytes that may be secret, wiped from memory on drop.
///
/// Byte oriented on purpose (spec 0001, subprocess text contract): child process
/// output is never decoded into a `String` on the way in, because a Windows
/// console code page and a UTF-8 store entry disagree and the round trip has to
/// stay byte for byte.
pub struct SecretBytes(SecretBox<Vec<u8>>);

impl SecretBytes {
    /// Take ownership of bytes that must not leak. The buffer is wiped when
    /// this value drops.
    ///
    /// Ownership matters: whatever built the `Vec` may have reallocated while
    /// filling it, and only the buffer handed over here can be wiped. Anything
    /// reading a secret from a pipe should read into one buffer and pass it
    /// straight in.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(SecretBox::new(Box::new(bytes)))
    }

    /// An empty secret, for a process that produced no output.
    #[must_use]
    pub fn empty() -> Self {
        Self::new(Vec::new())
    }

    /// Read the bytes. Every caller of this is a place plaintext is handled.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        self.0.expose_secret()
    }

    /// How many bytes are held. Safe to log: a length is not a secret.
    #[must_use]
    pub fn len(&self) -> usize {
        self.expose().len()
    }

    /// Whether there is nothing here.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Compare against known bytes without either side reaching a log or a
    /// panic message. Used by the read back confirmation every write owes.
    ///
    /// Not constant time: both sides of this comparison are values this process
    /// already holds in plaintext, so there is no timing channel to close.
    #[must_use]
    pub fn matches(&self, other: &[u8]) -> bool {
        self.expose() == other
    }
}

impl From<Vec<u8>> for SecretBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self::new(bytes)
    }
}

impl fmt::Debug for SecretBytes {
    /// Redacted, so a secret cannot reach a log through a derived `Debug` on
    /// some struct three layers up that happens to hold one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretBytes({} bytes, redacted)", self.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_prints_the_bytes() {
        let secret = SecretBytes::new(b"correct horse battery staple".to_vec());
        let printed = format!("{secret:?}");
        assert!(
            !printed.contains("horse"),
            "secret leaked through Debug: {printed}"
        );
        assert!(printed.contains("redacted"));
    }

    #[test]
    fn exposing_returns_the_original_bytes() {
        let secret = SecretBytes::new(vec![0x00, 0xff, 0x41]);
        assert_eq!(secret.expose(), &[0x00, 0xff, 0x41]);
    }

    #[test]
    fn matches_compares_against_known_bytes() {
        let secret = SecretBytes::new(b"hunter2".to_vec());
        assert!(secret.matches(b"hunter2"));
        assert!(!secret.matches(b"hunter3"));
    }
}
