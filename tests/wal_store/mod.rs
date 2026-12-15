use bytes::Bytes;
use std::sync::Arc;
use tokio::sync::Barrier;
use tokio::task::JoinHandle;
use uuid::Uuid;
use walgit::wal_store::StoreError::PreconditionFailed;
use walgit::wal_store::{ETag, StoreError, WalStore};

pub async fn put_if_absent_on_absent_key_returns_an_etag_and_stores_body<S: WalStore>(
    store: &S,
    prefix: &str,
) {
    let key = build_key(&prefix);
    assert!(
        store
            .get(&key)
            .await
            .expect("get returned an error")
            .is_none()
    );

    let body = Bytes::from("Test body");
    let response = store.put_if_absent(&key, body.clone()).await;
    let put_etag = response.expect("put_if_absent returned an error");

    let response = store.get(&key).await;
    let (bytes, get_etag) = response
        .expect("get returned an error")
        .expect("response empty");
    assert_eq!(bytes, body);
    assert_eq!(put_etag, get_etag);
}

pub async fn put_if_absent_writes_entry_if_key_is_absent<S: WalStore>(store: &S, prefix: &str) {
    let key = build_key(&prefix);
    assert!(store.get(&key).await.unwrap().is_none());

    let expected_body = Bytes::from_static(b"bar");
    store
        .put_if_absent(&key, expected_body.clone())
        .await
        .unwrap();
    let (body, _etag) = store.get(&key).await.unwrap().unwrap();
    assert_eq!(expected_body, body);
}

pub async fn put_if_absent_fails_with_precondition_error<Store: WalStore>(
    store: &Store,
    prefix: &str,
) {
    let key = build_key(&prefix);
    let expected_body = Bytes::from_static(b"bar");
    let expected_etag = store.put(&key, expected_body.clone()).await.unwrap();
    let err = store
        .put_if_absent(&key, Bytes::from_static(b"baz"))
        .await
        .unwrap_err();
    assert_eq!(StoreError::PreconditionFailed, err);

    let (bytes, etag) = store.get(&key).await.unwrap().unwrap();
    assert_eq!(expected_body, bytes);
    assert_eq!(expected_etag, etag);
}

pub async fn put_if_match_writes_entry_if_etags_match<Store: WalStore>(
    store: &Store,
    prefix: &str,
) {
    let key = build_key(&prefix);
    let etag = store.put(&key, Bytes::from_static(b"bar")).await.unwrap();
    let body = Bytes::from("baz");
    let new_etag = store.put_if_match(&key, &etag, body).await.unwrap();
    assert_ne!(etag, new_etag);
    let (_b, e) = store
        .get(&key)
        .await
        .unwrap()
        .expect("get returned an error");
    assert_eq!(e, new_etag)
}

pub async fn put_if_match_when_key_missing_returns_precondition_failed<Store: WalStore>(
    store: &Store,
    prefix: &str,
) {
    let key = build_key(&prefix);
    let etag = store.put(&key, Bytes::from_static(b"bar")).await.unwrap();
    let key_for_missing = build_key(&prefix);
    let err = store
        .put_if_match(
            &format!("{}", key_for_missing),
            &etag,
            Bytes::from_static(b"baz"),
        )
        .await
        .unwrap_err();
    assert_eq!(StoreError::PreconditionFailed, err);

    // Body should not be updated when PreconditionFailed
    assert!(
        store
            .get(&key_for_missing)
            .await
            .expect("get returned an error")
            .is_none()
    );
}

pub async fn put_if_match_when_provided_etag_differs_returns_precondition_failed<
    Store: WalStore,
>(
    store: &Store,
    prefix: &str,
) {
    let key = build_key(&prefix);
    let stale_etag = store.put(&key, Bytes::from_static(b"bar")).await.unwrap();
    store.put(&key, Bytes::from_static(b"baz")).await.unwrap();
    let err = store
        .put_if_match(&key, &stale_etag, Bytes::from_static(b"bat"))
        .await
        .err()
        .unwrap();
    assert_eq!(StoreError::PreconditionFailed, err);

    // Body should not be updated when PreconditionFailed
    let (body, _) = store
        .get(&key)
        .await
        .expect("get returned an error")
        .expect("response empty");
    assert_eq!(Bytes::from_static(b"baz"), body);
}

pub async fn put_if_match_with_multiple_writers_against_same_etag_base_only_one_succeeds<
    Store: WalStore,
>(
    store: Arc<Store>,
    prefix: &str,
) {
    let concurrency = 4;
    let mut results: Vec<JoinHandle<Result<(ETag, Bytes), StoreError>>> = vec![];
    let barrier = Arc::new(Barrier::new(concurrency));
    let key = build_key(&prefix);
    let body = Bytes::from_static(b"bar");
    let base_etag = store.put(&key, body.clone()).await.unwrap();
    for i in 0..concurrency {
        let barrier = barrier.clone();
        let key = key.clone();
        let body_str = format!("{}-baz", i);
        let body = Bytes::from(body_str);
        let etag = base_etag.clone();
        let store = Arc::clone(&store);
        let result = tokio::spawn(async move {
            barrier.wait().await;
            store
                .put_if_match(&key, &etag, body.clone())
                .await
                .map(|etag| (etag, body))
        });
        results.push(result);
    }
    let mut oks = 0;
    let mut errs = 0;
    let mut winner: Option<(ETag, Bytes)> = None;
    for result in results {
        match result.await.unwrap() {
            Ok((expected_etag, expected_body)) => {
                oks += 1;
                winner = Some((expected_etag, expected_body));
            }
            Err(err) => {
                assert_eq!(PreconditionFailed, err);
                errs += 1;
            }
        }
    }
    let (bytes, etag) = store.get(&key).await.unwrap().unwrap();
    let winner = winner.unwrap();
    assert_eq!(winner.0, etag);
    assert_eq!(winner.1, bytes);

    assert_eq!(1, oks);
    assert_eq!(3, errs);
}

pub async fn get_returns_an_entry_if_it_exists<Store: WalStore>(store: &Store, prefix: &str) {
    let key = build_key(&prefix);
    let expected_body = Bytes::from("bar");
    store.put(&key, expected_body.clone()).await.unwrap();
    let (body, _etag) = store.get(&key).await.unwrap().unwrap();
    assert_eq!(expected_body, body);
}

fn build_key(prefix: &str) -> String {
    format!("{}/{}", prefix, Uuid::new_v4())
}
