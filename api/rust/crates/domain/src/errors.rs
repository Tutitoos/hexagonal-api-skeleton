use kit::BoxError;
use thiserror::Error;

/// The three categories every error maps to. The transport layer maps each to one client code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    InvalidArgument,
    NotFound,
    AlreadyExists,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("invalid course id")]
    InvalidCourseId,
    #[error("course name can not be empty")]
    EmptyCourseName,
    #[error("course duration can not be empty")]
    EmptyCourseDuration,
    #[error("invalid author id")]
    InvalidAuthorId,
    #[error("author name can not be empty")]
    EmptyAuthorName,
    #[error("course not found")]
    CourseNotFound,
    #[error("author not found")]
    AuthorNotFound,
    #[error("course already exists")]
    CourseAlreadyExists,
    #[error("author already exists")]
    AuthorAlreadyExists,
}

impl DomainError {
    #[must_use]
    pub const fn category(&self) -> ErrorCategory {
        match self {
            Self::InvalidCourseId
            | Self::EmptyCourseName
            | Self::EmptyCourseDuration
            | Self::InvalidAuthorId
            | Self::EmptyAuthorName => ErrorCategory::InvalidArgument,
            Self::CourseNotFound | Self::AuthorNotFound => ErrorCategory::NotFound,
            Self::CourseAlreadyExists | Self::AuthorAlreadyExists => ErrorCategory::AlreadyExists,
        }
    }
}

/// What a write port returns: a business rule that the store enforced, or an infrastructure failure.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("storage failure: {0}")]
    Infrastructure(BoxError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_errors_are_invalid_arguments() {
        assert_eq!(DomainError::EmptyCourseName.category(), ErrorCategory::InvalidArgument);
        assert_eq!(DomainError::InvalidAuthorId.category(), ErrorCategory::InvalidArgument);
    }

    #[test]
    fn missing_and_duplicate_records_keep_their_own_categories() {
        assert_eq!(DomainError::CourseNotFound.category(), ErrorCategory::NotFound);
        assert_eq!(
            DomainError::AuthorAlreadyExists.category(),
            ErrorCategory::AlreadyExists
        );
        assert_eq!(DomainError::AuthorAlreadyExists.to_string(), "author already exists");
    }
}
