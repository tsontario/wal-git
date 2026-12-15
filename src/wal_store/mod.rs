use bytes::Bytes;

pub mod fake;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ETag(String);

#[derive(Debug, Clone, PartialEq)]
pub enum StoreError {
    PreconditionFailed,
    Failed(String),
    UnknownOutcome,
}

pub trait WalStore: Send + Sync + 'static {
    fn put(&self, key: &str, body: Bytes) -> impl Future<Output = Result<ETag, StoreError>> + Send;
    fn put_if_absent(
        &self,
        key: &str,
        body: Bytes,
    ) -> impl Future<Output = Result<ETag, StoreError>> + Send;
    fn put_if_match(
        &self,
        key: &str,
        etag: &ETag,
        body: Bytes,
    ) -> impl Future<Output = Result<ETag, StoreError>> + Send;
    fn get(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<(Bytes, ETag)>, StoreError>> + Send;
}
