use crate::{CacheBackend, CacheError, CacheFutureResult, CacheResult, L2CacheBackend};
use redis::{AsyncCommands, aio::ConnectionManager};
use std::time::Duration;

/// Valkey cache backend
pub struct RedisBackend {
    conn: ConnectionManager,
}

unsafe impl Send for RedisBackend {}
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
unsafe impl Sync for RedisBackend {}

impl RedisBackend {
    /// Create a new VakleyBackend
    pub async fn new(url: &str) -> CacheResult<Self> {
        let client = redis::Client::open(url).map_err(CacheError::backend)?;
        let conn = ConnectionManager::new(client)
            .await
            .map_err(CacheError::backend)?;
        Ok(Self { conn })
    }
}

impl L2CacheBackend for RedisBackend {}

impl CacheBackend for RedisBackend {
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>> {
        let future = async move {
            let mut conn = self.conn.clone();
            conn.get(key)
                .await
                .map_err(CacheError::backend)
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
            let mut conn = self.conn.clone();
            conn.set_ex::<_, _, ()>(key, value, ttl.as_secs())
                .await
                .map_err(CacheError::backend)
        };

        Box::pin(future)
    }

    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        let future = async move {
            let mut conn = self.conn.clone();
            conn.del::<_, ()>(key)
                .await
                .map_err(CacheError::backend)
        };

        Box::pin(future)
    }
}
