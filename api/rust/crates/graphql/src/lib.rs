//! The GraphQL adapter: a schema-first API over the application's commands and queries.
//!
//! Public surface:
//! - `create_handler(GraphqlConfig) -> GraphqlHandler`: `Arc<dyn Fn(axum::extract::Request, kit::Context) -> BoxFuture<Response>>`
//!   with the body limit, depth and complexity limits, timeout, introspection rules and the one error presenter built in
//! - `GraphqlConfig::new(commands, queries, local)`: the buses, the local flag, and defaults (depth 8, complexity 300,
//!   1 MiB bodies, 10 s timeout); its fields are public for overrides and extra `extensions`
//! - `sdl() -> String`: the schema as SDL, pinned by `schema.graphql`
//! - `graphiql_page(endpoint) -> String`: the `GraphiQL` page the composition root serves in the local env only
//! - `extensions`: re-export of `async_graphql::extensions` for implementing `ExtensionFactory`

mod handler;
mod loader;
mod presenter;
mod schema;

pub use async_graphql::extensions;
pub use handler::{GraphqlConfig, GraphqlHandler, create_handler, graphiql_page};
pub use schema::sdl;
