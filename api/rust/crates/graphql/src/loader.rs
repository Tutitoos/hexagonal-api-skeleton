//! Batches the authors of a response: every `Course.author` of one request is answered by one `AuthorsByIds` query.

use std::collections::HashMap;
use std::sync::Arc;

use application::finding::{AuthorResponse, AuthorsByIds};
use async_graphql::dataloader::Loader;
use kit::{Context as Caller, QueryBus, QueryBusExt};

use crate::presenter::Carried;

/// Built per request: it carries the caller the batched query runs for.
pub(crate) struct AuthorLoader {
    queries: Arc<dyn QueryBus>,
    caller: Caller,
}

impl AuthorLoader {
    pub(crate) fn new(queries: Arc<dyn QueryBus>, caller: Caller) -> Self {
        Self { queries, caller }
    }
}

impl Loader<String> for AuthorLoader {
    type Value = AuthorResponse;
    type Error = Carried;

    // An `async fn` does not match the trait's lifetimes for the returned future, so the future is spelled out.
    #[allow(clippy::manual_async_fn)]
    fn load(&self, keys: &[String]) -> impl Future<Output = Result<HashMap<String, AuthorResponse>, Carried>> + Send {
        async move {
            let authors = self
                .queries
                .ask(&self.caller, AuthorsByIds { ids: keys.to_vec() })
                .await
                .map_err(Carried::use_case)?;
            Ok(authors.into_iter().collect())
        }
    }
}
