//! The single error → code classification. GraphQL, MCP and the telemetry decorators all call `code_of`,
//! so a client and an operator always see the same category.
//!
//! Public surface:
//! - `Code::{BadUserInput, NotFound, Conflict, Unauthenticated, Forbidden, Internal}` and `Code::as_str()`
//! - `code_of(&(dyn Error + 'static)) -> Code`: walks the source chain; unknown errors are `Internal`
//! - `public_message(&(dyn Error + 'static)) -> String`: business messages as they are, `"internal error"` otherwise

use std::error::Error;

use application::AppError;
use domain::{DomainError, ErrorCategory};
use kit::AuthError;

/// Stable, low-cardinality categories: they appear in `extensions.code` and as metric attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    BadUserInput,
    NotFound,
    Conflict,
    Unauthenticated,
    Forbidden,
    Internal,
}

impl Code {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BadUserInput => "BAD_USER_INPUT",
            Self::NotFound => "NOT_FOUND",
            Self::Conflict => "CONFLICT",
            Self::Unauthenticated => "UNAUTHENTICATED",
            Self::Forbidden => "FORBIDDEN",
            Self::Internal => "INTERNAL",
        }
    }
}

fn classify_domain(error: &DomainError) -> Code {
    match error.category() {
        ErrorCategory::InvalidArgument => Code::BadUserInput,
        ErrorCategory::NotFound => Code::NotFound,
        ErrorCategory::AlreadyExists => Code::Conflict,
    }
}

fn classify_auth(error: &AuthError) -> Code {
    match error {
        AuthError::Unauthenticated => Code::Unauthenticated,
        AuthError::Forbidden => Code::Forbidden,
    }
}

/// The category of `error`. The first `AppError`, `DomainError` or `AuthError` on its source chain decides.
#[must_use]
pub fn code_of(error: &(dyn Error + 'static)) -> Code {
    let mut current = Some(error);
    while let Some(err) = current {
        if let Some(app) = err.downcast_ref::<AppError>() {
            return match app {
                AppError::Domain(domain) => classify_domain(domain),
                AppError::Auth(auth) => classify_auth(auth),
                AppError::InvalidInput(_) => Code::BadUserInput,
                AppError::Internal(_) => Code::Internal,
            };
        }
        if let Some(domain) = err.downcast_ref::<DomainError>() {
            return classify_domain(domain);
        }
        if let Some(auth) = err.downcast_ref::<AuthError>() {
            return classify_auth(auth);
        }
        current = err.source();
    }
    Code::Internal
}

/// The message a client may read. Infrastructure details never leave the server.
#[must_use]
pub fn public_message(error: &(dyn Error + 'static)) -> String {
    match code_of(error) {
        Code::Internal => "internal error".to_owned(),
        _ => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use domain::StoreError;

    use super::*;

    fn boxed(error: impl Error + Send + Sync + 'static) -> kit::BoxError {
        Box::new(error)
    }

    #[test]
    fn each_business_error_maps_to_its_category() {
        assert_eq!(code_of(&DomainError::EmptyCourseName), Code::BadUserInput);
        assert_eq!(code_of(&DomainError::CourseNotFound), Code::NotFound);
        assert_eq!(code_of(&DomainError::AuthorAlreadyExists), Code::Conflict);
        assert_eq!(code_of(&AuthError::Unauthenticated), Code::Unauthenticated);
        assert_eq!(code_of(&AuthError::Forbidden), Code::Forbidden);
    }

    #[test]
    fn errors_boxed_by_a_bus_or_a_transaction_keep_their_category() {
        let through_bus = boxed(AppError::Domain(DomainError::CourseNotFound));
        assert_eq!(code_of(through_bus.as_ref()), Code::NotFound);
        let through_store = boxed(AppError::from(StoreError::Domain(DomainError::CourseAlreadyExists)));
        assert_eq!(code_of(through_store.as_ref()), Code::Conflict);
        assert_eq!(
            code_of(boxed(AppError::InvalidInput("first must be".into())).as_ref()),
            Code::BadUserInput
        );
    }

    #[test]
    fn unknown_and_infrastructure_errors_are_internal() {
        assert_eq!(
            code_of(boxed(std::io::Error::other("connection refused")).as_ref()),
            Code::Internal
        );
        assert_eq!(code_of(&AppError::Internal("db down".into())), Code::Internal);
    }

    #[test]
    fn business_messages_are_shown_and_infrastructure_messages_are_hidden() {
        assert_eq!(public_message(&DomainError::CourseNotFound), "course not found");
        let leaked = boxed(std::io::Error::other("password authentication failed for user app"));
        assert_eq!(public_message(leaked.as_ref()), "internal error");
    }

    #[test]
    fn code_strings_are_the_wire_values() {
        assert_eq!(Code::BadUserInput.as_str(), "BAD_USER_INPUT");
        assert_eq!(Code::Internal.as_str(), "INTERNAL");
    }
}
