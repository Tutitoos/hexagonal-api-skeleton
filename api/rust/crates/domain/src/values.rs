use uuid::Uuid;

use crate::errors::DomainError;

/// Accepts the hyphenated UUID form and returns it lowercased.
fn lowercase_uuid(value: &str) -> Option<String> {
    (value.len() == 36 && Uuid::parse_str(value).is_ok()).then(|| value.to_ascii_lowercase())
}

/// Trims the value and rejects what is left empty.
fn trimmed_non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseId(String);

impl CourseId {
    /// # Errors
    /// `DomainError::InvalidCourseId` when `value` is not a UUID.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        lowercase_uuid(value).map(Self).ok_or(DomainError::InvalidCourseId)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseName(String);

impl CourseName {
    /// # Errors
    /// `DomainError::EmptyCourseName` when `value` is blank.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        trimmed_non_empty(value).map(Self).ok_or(DomainError::EmptyCourseName)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseDuration(String);

impl CourseDuration {
    /// # Errors
    /// `DomainError::EmptyCourseDuration` when `value` is blank.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        trimmed_non_empty(value)
            .map(Self)
            .ok_or(DomainError::EmptyCourseDuration)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorId(String);

impl AuthorId {
    /// # Errors
    /// `DomainError::InvalidAuthorId` when `value` is not a UUID.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        lowercase_uuid(value).map(Self).ok_or(DomainError::InvalidAuthorId)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorName(String);

impl AuthorName {
    /// # Errors
    /// `DomainError::EmptyAuthorName` when `value` is blank.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        trimmed_non_empty(value).map(Self).ok_or(DomainError::EmptyAuthorName)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "33333333-3333-4333-8333-333333333333";

    #[test]
    fn course_id_is_normalised_to_lowercase() {
        assert_eq!(
            CourseId::parse(&ID.to_uppercase()).map(|id| id.as_str().to_owned()),
            Ok(ID.to_owned())
        );
    }

    #[test]
    fn course_id_rejects_non_uuid_values() {
        for value in [
            "abc",
            "",
            "33333333-3333-4333-8333-33333333333",
            "x'; drop table courses;--",
        ] {
            assert_eq!(
                CourseId::parse(value),
                Err(DomainError::InvalidCourseId),
                "value {value:?}"
            );
        }
    }

    #[test]
    fn author_id_rejects_non_uuid_values() {
        assert_eq!(AuthorId::parse("nope"), Err(DomainError::InvalidAuthorId));
    }

    #[test]
    fn names_are_trimmed_and_blank_names_are_rejected() {
        assert_eq!(
            CourseName::parse("  Hexagonal  ").map(|n| n.as_str().to_owned()),
            Ok("Hexagonal".to_owned())
        );
        assert_eq!(CourseName::parse(" \t "), Err(DomainError::EmptyCourseName));
        assert_eq!(CourseDuration::parse(""), Err(DomainError::EmptyCourseDuration));
        assert_eq!(AuthorName::parse("   "), Err(DomainError::EmptyAuthorName));
    }
}
