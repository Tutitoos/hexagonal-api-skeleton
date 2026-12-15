#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use application::AppError;
use application::registering::{AuthorService, RegisterAuthorCommand, RegisterAuthorHandler};
use domain::{AuthorRepository, DomainError};
use kit::{AuthError, CommandHandler, Context};
use testkit::{ADMIN_ID, AUTHOR_ID, FakeAuthorRepository, as_user};

fn command() -> RegisterAuthorCommand {
    RegisterAuthorCommand {
        id: AUTHOR_ID.to_owned(),
        name: "Ada".to_owned(),
    }
}

fn handler(repo: &Arc<FakeAuthorRepository>) -> RegisterAuthorHandler {
    RegisterAuthorHandler::new(AuthorService::new(Arc::clone(repo) as Arc<dyn AuthorRepository>))
}

#[tokio::test]
async fn anonymous_caller_is_unauthenticated_and_the_repository_is_not_reached() {
    let repo = Arc::new(FakeAuthorRepository::default());
    let error = handler(&repo)
        .handle(&Context::anonymous(), command())
        .await
        .expect_err("denied");
    assert!(matches!(
        error.downcast_ref::<AppError>(),
        Some(AppError::Auth(AuthError::Unauthenticated))
    ));
    assert!(repo.saved.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn an_author_and_a_caller_without_role_are_forbidden() {
    for roles in [&["author"][..], &[][..]] {
        let repo = Arc::new(FakeAuthorRepository::default());
        let error = handler(&repo)
            .handle(&as_user(AUTHOR_ID, roles), command())
            .await
            .expect_err("denied");
        assert!(matches!(
            error.downcast_ref::<AppError>(),
            Some(AppError::Auth(AuthError::Forbidden))
        ));
        assert!(repo.saved.lock().expect("lock").is_empty());
    }
}

#[tokio::test]
async fn an_admin_registers_the_author() {
    let repo = Arc::new(FakeAuthorRepository::default());
    handler(&repo)
        .handle(&as_user(ADMIN_ID, &["admin"]), command())
        .await
        .expect("registered");
    assert_eq!(repo.saved.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn validation_runs_after_the_policy_and_before_the_repository() {
    let repo = Arc::new(FakeAuthorRepository::default());
    let bad = RegisterAuthorCommand {
        name: " ".to_owned(),
        ..command()
    };
    let error = handler(&repo)
        .handle(&as_user(ADMIN_ID, &["admin"]), bad)
        .await
        .expect_err("invalid");
    assert!(matches!(
        error.downcast_ref::<AppError>(),
        Some(AppError::Domain(DomainError::EmptyAuthorName))
    ));
    assert!(repo.saved.lock().expect("lock").is_empty());
}
