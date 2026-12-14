use crate::{CacheBackend, CacheError, CacheFutureResult, CacheResult, L2CacheBackend};
use mcmc_rs::Connection;
use std::time::Duration;

/// Memcache cache backend
pub struct MemcacheBackend {
    conn: Connection,
}

unsafe impl Send for MemcacheBackend {}
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
unsafe impl Sync for MemcacheBackend {}

impl MemcacheBackend {
    /// Create a new MemcacheBackend
    pub async fn new(url: &str) -> CacheResult<Self> {
        let conn = Connection::tcp_connect(url)
            .await
            .map_err(CacheError::backend)?;
        Ok(Self { conn })
    }
}

impl L2CacheBackend for MemcacheBackend {}

impl CacheBackend for MemcacheBackend {
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>> {
        let future = async move {
            let item = self
                .conn
                .get(key)
                .await
                .map_err(CacheError::backend)?;

            let option = if let Some(item) = item { Some(item.data_block) } else { None };

            Ok(option)
        };

        Box::pin(future)
    }

    fn set<'a>(
        &'a self,
        key: &'a str,
        value: &'a [u8],
        ttl: Duration,
    ) -> CacheFutureResult<'a, ()> {
        let future = async move {
            self.conn
                .set(key, 7, ttl.as_secs() as i64, true, value)
                .await
                .map_err(CacheError::backend)?;
            Ok(())
        };

        Box::pin(future)
    }

    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        let future = async move {
            self.conn
                .delete(key, true)
                .await
                .map_err(CacheError::backend)?;
            Ok(())
        };

        Box::pin(future)
    }
}
