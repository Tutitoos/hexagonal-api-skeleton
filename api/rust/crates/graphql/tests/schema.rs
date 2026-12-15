//! The schema contract: the SDL the adapter exposes is the one committed in `schema.graphql`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[test]
fn the_committed_schema_matches_the_generated_sdl() {
    assert_eq!(graphql::sdl(), include_str!("../schema.graphql"));
}
