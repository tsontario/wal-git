use super::{ETag, StoreError, WalStore};
use crate::wal_store::StoreError::PreconditionFailed;
use bytes::Bytes;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

#[derive(Debug, Clone)]
pub struct Entry {
    etag: ETag,
    body: Bytes,
}

impl Entry {
    pub fn new(etag: ETag, body: Bytes) -> Self {
        Self { etag, body }
    }
}

pub struct FakeWalStore {
    map: Mutex<HashMap<String, Entry>>,
}

impl FakeWalStore {
    pub fn new() -> Self {
        Self {
            map: Mutex::new(HashMap::new()),
        }
    }

    fn map_with_lock(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.map.lock().expect("FakeWalStore::mutex poisoned")
    }
}

impl WalStore for FakeWalStore {
    async fn put(&self, key: &str, body: Bytes) -> Result<ETag, StoreError> {
        let mut map = self.map_with_lock();
        Ok(write(&mut map, key, body))
    }

    async fn put_if_absent(&self, key: &str, body: Bytes) -> Result<ETag, StoreError> {
        let mut map = self.map_with_lock();
        if map.contains_key(key) {
            return Err(PreconditionFailed);
        }
        Ok(write(&mut map, key, body))
    }

    // A missing key deliberately returns PreconditionFailed. For an empty key, use put_if_absent instead
    async fn put_if_match(&self, key: &str, etag: &ETag, body: Bytes) -> Result<ETag, StoreError> {
        let mut map = self.map_with_lock();
        match map.get(key) {
            Some(entry) if &entry.etag == etag => Ok(write(&mut map, key, body)),
            _ => Err(PreconditionFailed),
        }
    }

    async fn get(&self, key: &str) -> Result<Option<(Bytes, ETag)>, StoreError> {
        let map = self.map_with_lock();
        if let Some(entry) = map.get(key) {
            Ok(Some((entry.body.clone(), entry.etag.clone())))
        } else {
            Ok(None)
        }
    }
}

fn write(map: &mut HashMap<String, Entry>, key: &str, body: Bytes) -> ETag {
    let etag = build_etag(&body);
    let entry = Entry::new(etag.clone(), body);
    map.insert(String::from(key), entry);
    etag
}

fn build_etag(body: &Bytes) -> ETag {
    let digest = md5::compute(body);
    ETag(format!("{:x}", digest))
}
