//! The one error presenter. Every error leaves the adapter as `{ message, extensions.code }`. Internal errors are logged
//! once, here, and the caller only ever reads `internal error`.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use async_graphql::extensions::{Extension, ExtensionContext, ExtensionFactory, NextExecute, NextRequest};
use async_graphql::{ErrorExtensionValues, Response, ServerError};
use async_trait::async_trait;
use errcode::{Code, code_of, public_message};
use kit::BoxError;

/// A failure on its way through async-graphql, which only keeps a source the presenter can downcast.
#[derive(Clone, Debug)]
pub(crate) enum Carried {
    /// A use-case error: `errcode` classifies it.
    UseCase(Arc<dyn Error + Send + Sync>),
}

impl Carried {
    pub(crate) fn use_case(error: BoxError) -> Self {
        Self::UseCase(Arc::from(error))
    }
}

impl fmt::Display for Carried {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UseCase(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl Error for Carried {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::UseCase(error) => {
                let cause: &(dyn Error + 'static) = error.as_ref();
                Some(cause)
            }
        }
    }
}

/// The resolver error that carries `carried` to the presenter.
pub(crate) fn gql(carried: Carried) -> async_graphql::Error {
    async_graphql::Error::new_with_source(carried)
}

/// Classifies every error of a response. The composition root's extensions are registered before it.
pub(crate) struct Presenter;

impl ExtensionFactory for Presenter {
    fn create(&self) -> Arc<dyn Extension> {
        Arc::new(Self)
    }
}

#[async_trait]
impl Extension for Presenter {
    async fn execute(
        &self,
        ctx: &ExtensionContext<'_>,
        operation_name: Option<&str>,
        next: NextExecute<'_>,
    ) -> Response {
        let mut response = next.run(ctx, operation_name).await;
        response.errors.iter_mut().for_each(present_execution);
        response
    }

    // Parse and validation errors never reach `execute`: the caller sent them, so they are bad input.
    async fn request(&self, ctx: &ExtensionContext<'_>, next: NextRequest<'_>) -> Response {
        let mut response = next.run(ctx).await;
        for error in &mut response.errors {
            if !has_code(error) {
                with_code(error, Code::BadUserInput);
            }
        }
        response
    }
}

fn present_execution(error: &mut ServerError) {
    let (code, message, cause) = match error.source::<Carried>() {
        Some(carried) => (code_of(carried), public_message(carried), carried.to_string()),
        // An execution error with no source is a bug or an unexpected null: never the caller's fault.
        None => (Code::Internal, "internal error".to_owned(), error.message.clone()),
    };
    if code == Code::Internal {
        tracing::error!(cause = %cause, "graphql internal error");
    }
    error.message = message;
    with_code(error, code);
}

pub(crate) fn with_code(error: &mut ServerError, code: Code) {
    let mut values = ErrorExtensionValues::default();
    values.set("code", code.as_str());
    error.extensions = Some(values);
}

fn has_code(error: &ServerError) -> bool {
    error
        .extensions
        .as_ref()
        .is_some_and(|values| values.get("code").is_some())
}
