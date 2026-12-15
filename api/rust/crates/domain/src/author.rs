use crate::errors::DomainError;
use crate::values::{AuthorId, AuthorName};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    id: AuthorId,
    name: AuthorName,
}

impl Author {
    /// # Errors
    /// `DomainError::InvalidAuthorId` or `DomainError::EmptyAuthorName`, id checked first.
    pub fn create(id: &str, name: &str) -> Result<Self, DomainError> {
        Ok(Self {
            id: AuthorId::parse(id)?,
            name: AuthorName::parse(name)?,
        })
    }

    #[must_use]
    pub fn id(&self) -> &AuthorId {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &AuthorName {
        &self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTHOR: &str = "11111111-1111-4111-8111-111111111111";

    #[test]
    fn create_keeps_the_trimmed_name() {
        assert_eq!(
            Author::create(AUTHOR, "  Ada ").map(|a| a.name().as_str().to_owned()),
            Ok("Ada".to_owned())
        );
    }

    #[test]
    fn create_rejects_a_blank_name_and_a_bad_id() {
        assert_eq!(Author::create(AUTHOR, " "), Err(DomainError::EmptyAuthorName));
        assert_eq!(Author::create("x", "Ada"), Err(DomainError::InvalidAuthorId));
    }
}
