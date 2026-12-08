use  bytes::Bytes;
use uuid::Uuid;
use walgit::wal_store::WalStore;

// TODO: Flesh out rest of test cases

pub async fn put_if_absent_on_absent_key_returns_an_etag_and_stores_body<S: WalStore>(store : &S, prefix: &str) {
    let key = build_key(&prefix);
    let response = store.get(&key).await.expect("get returned an error");
    assert!(response.is_none(), "get should return None");

    let body = Bytes::from("Test body");
    let response = store.put_if_absent(&key, body.clone()).await;
    let put_etag = response.expect("put_if_absent returned an error");

    let response = store.get(&key).await;
    let (bytes, get_etag) = response.expect("get returned an error").expect("response empty");
    assert_eq!(bytes, body);
    assert_eq!(put_etag, get_etag);
}

fn build_key(prefix: &str) -> String {
    format!("{}/{}", prefix, Uuid::new_v4())
}