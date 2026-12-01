use crate::{CacheBackend, CacheFutureResult, L1CacheBackend};
use moka::future::Cache;
use std::time::Duration;

/// MokaBackend
pub struct MokaBackend {
    inner: Cache<String, Vec<u8>>,
}

unsafe impl Send for MokaBackend {}
unsafe impl Sync for MokaBackend {}

impl L1CacheBackend for MokaBackend {}

impl MokaBackend {
    /// Create a new MokaBackend
    pub fn new(max_capacity: u64, ttl: Duration) -> Self {
        let cache = Cache::builder()
            .max_capacity(max_capacity)
            .time_to_live(ttl)
            .build();
        Self { inner: cache }
    }

    /// Return inner cache
    ///
    /// # Returns
    ///
    /// * `&Cache<String, Vec<u8>>` - The inner cache
    pub fn inner(&self) -> &Cache<String, Vec<u8>> {
        &self.inner
    }

    /// Return mutable inner cache
    ///
    /// # Returns
    ///
    /// * `&mut Cache<String, Vec<u8>>` - The mutable inner cache
    pub fn inner_mut(&mut self) -> &mut Cache<String, Vec<u8>> {
        &mut self.inner
    }
}

impl CacheBackend for MokaBackend {
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>> {
        let future = async move {
            Ok(self
                .inner
                .get(key)
                .await)
        };

        Box::pin(future)
    }

    fn set<'a>(
        &'a self,
        key: &'a str,
        value: &'a [u8],
        _ttl: Duration,
    ) -> CacheFutureResult<'a, ()> {
        let future = async move {
            self.inner
                .insert(key.to_owned(), value.to_vec())
                .await;
            Ok(())
        };

        Box::pin(future)
    }

    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        let future = async move {
            self.inner
                .invalidate(key)
                .await;
            Ok(())
        };

        Box::pin(future)
    }
}
