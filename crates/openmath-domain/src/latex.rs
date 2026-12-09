use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Normalized, non-empty LaTeX equation text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LatexSource(String);

impl LatexSource {
    /// Validates and normalizes line endings (`\r\n` -> `\n`) for a LaTeX equation.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let normalized = raw.replace("\r\n", "\n").trim().to_string();
        if normalized.is_empty() {
            return Err(DomainError::EmptyEquation);
        }
        Ok(Self(normalized))
    }

    /// Returns the normalized LaTeX string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_input() {
        assert_eq!(LatexSource::parse("   \r\n\t "), Err(DomainError::EmptyEquation));
    }

    #[test]
    fn normalizes_crlf_and_trims() -> Result<(), DomainError> {
        let src = LatexSource::parse("  a + b \r\n = c  ")?;
        assert_eq!(src.as_str(), "a + b \n = c");
        Ok(())
    }
}
