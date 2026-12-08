use bytes::Bytes;
use super::{WalStore, ETag, StoreError};

pub struct FakeWalStore {

}

impl WalStore for FakeWalStore {
    async fn put(&self, key: &str, body: Bytes) -> Result<ETag, StoreError> {
        todo!()
    }

    async fn put_if_absent(&self, key: &str, body: Bytes) -> Result<ETag, StoreError> {
        todo!()
    }

    async fn put_if_match(
        &self,
        key: &str,
        etag: &ETag,
        body: Bytes,
    ) -> Result<ETag, StoreError> {
        todo!()
    }

    async fn get(&self, key: &str) -> Result<Option<(Bytes, ETag)>, StoreError> {
        todo!()
    }
}