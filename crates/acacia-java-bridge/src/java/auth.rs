//! The per-run login token (docs/DESIGN.md, Security). The mod gets it from the environment it spawns the bridge with
//! and answers the `acacia_bridge:auth` login query with it; anything else on the loopback port is refused.

use anyhow::{Context, bail};

/// The environment variable both sides read; never argv, which any local user can see in `ps`.
pub const TOKEN_ENV: &str = "ACACIA_BRIDGE_TOKEN";
pub const CHANNEL: &str = "acacia_bridge:auth";
const MIN_LEN: usize = 16;

#[derive(Clone)]
pub struct Token(Vec<u8>);

impl Token {
    pub fn from_env() -> anyhow::Result<Self> {
        let value = std::env::var(TOKEN_ENV).with_context(|| format!("{TOKEN_ENV} is not set"))?;
        Self::new(value)
    }

    fn new(value: String) -> anyhow::Result<Self> {
        if value.len() < MIN_LEN {
            bail!("{TOKEN_ENV} must be at least {MIN_LEN} characters");
        }
        Ok(Self(value.into_bytes()))
    }

    #[cfg(test)]
    pub fn from_str_for_test(value: &str) -> Self {
        Self::new(value.into()).unwrap()
    }

    /// Compares without stopping at the first differing byte.
    pub fn accepts(&self, answer: Option<&[u8]>) -> bool {
        let Some(answer) = answer else { return false };
        let diff = answer.iter().zip(&self.0).fold(0u8, |acc, (a, b)| acc | (a ^ b));
        diff == 0 && answer.len() == self.0.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token() -> Token {
        Token::new("0123456789abcdef0123".into()).unwrap()
    }

    #[test]
    fn only_the_exact_token_is_accepted() {
        let t = token();
        assert!(t.accepts(Some(b"0123456789abcdef0123")));
        assert!(!t.accepts(None));
        assert!(!t.accepts(Some(b"")));
        assert!(!t.accepts(Some(b"0123456789abcdef012")));
        assert!(!t.accepts(Some(b"0123456789abcdef01234")));
        assert!(!t.accepts(Some(b"0123456789abcdef0124")));
    }

    #[test]
    fn short_tokens_are_refused() {
        assert!(Token::new("short".into()).is_err());
    }
}
