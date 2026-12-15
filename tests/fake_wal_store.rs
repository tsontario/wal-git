use crate::wal_store::*;
use std::sync::Arc;
use walgit::wal_store::fake::FakeWalStore;

mod wal_store;

#[tokio::test]
async fn test_put_if_absent_on_absent_key_returns_an_etag_and_stores_body() {
    let store = FakeWalStore::new();
    put_if_absent_on_absent_key_returns_an_etag_and_stores_body(&store, "").await;
}

#[tokio::test]
async fn test_put_if_absent_writes_entry_if_key_is_absent() {
    let store = FakeWalStore::new();
    put_if_absent_writes_entry_if_key_is_absent(&store, "").await;
}

#[tokio::test]
async fn test_put_if_absent_fails_with_precondition_error() {
    let store = FakeWalStore::new();
    put_if_absent_fails_with_precondition_error(&store, "").await;
}

#[tokio::test]
async fn test_put_if_match_writes_entry_if_etags_match() {
    let store = FakeWalStore::new();
    put_if_match_writes_entry_if_etags_match(&store, "").await;
}

#[tokio::test]
async fn test_put_if_match_when_provided_etag_differs_returns_precondition_failed() {
    let store = FakeWalStore::new();
    put_if_match_when_provided_etag_differs_returns_precondition_failed(&store, "").await;
}

#[tokio::test]
async fn test_put_if_match_when_key_missing_returns_precondition_failed() {
    let store = FakeWalStore::new();
    put_if_match_when_key_missing_returns_precondition_failed(&store, "").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_put_if_match_with_multiple_writers_against_same_etag_base_only_one_succeeds() {
    let store = FakeWalStore::new();
    put_if_match_with_multiple_writers_against_same_etag_base_only_one_succeeds(
        Arc::new(store),
        "",
    )
    .await;
}

#[tokio::test]
async fn test_get_returns_an_entry_if_it_exists() {
    let store = FakeWalStore::new();
    get_returns_an_entry_if_it_exists(&store, "").await;
}
