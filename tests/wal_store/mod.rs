use std::io::Bytes;
use uuid::Uuid;

pub mod wal_store;

async fn put_if_absent_on_absent_key_returns_an_etag<S: WalStore>(store : &S, prefix: &str) {
    let key = build_key(&prefix);
    let response = store.get(key).await.unwrap();
    assert!(response.is_none());

    body = b"Test body";
    let response = store.put_if_absent(key.clone(), body.clone()).await.unwrap();
    assert!(response.is_ok());
    let etag = response.unwrap();

    let response = store.get(key).await.unwrap();
    assert!(response.is_ok());
    assert_eq!(response, etag);
}

fn build_key(prefix: &str) -> &str {
    format!("{}-{}", prefix, uuid::Uuid::new_v4())
}