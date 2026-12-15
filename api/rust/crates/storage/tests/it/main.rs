//! Integration tests against a real PostgreSQL (testcontainers). Set `SHORT` to skip them; `DOCKER_HOST` picks the daemon.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod db;
mod migrate;
mod reader;
mod relay;
mod repository;
mod transactor;
