use crate::{CacheBackend, CacheError, CacheFutureResult, CacheResult, L2CacheBackend};
use rustis::{
    client::Client,
    commands::{SetExpiration, StringCommands},
    resp::BulkString,
};
use std::time::Duration;

/// Redis cache backend
pub struct RedisBackend {
    conn: Client,
}

unsafe impl Send for RedisBackend {}
unsafe impl Sync for RedisBackend {}

impl RedisBackend {
    /// Create a new RedisBackend
    pub async fn new(url: &str) -> CacheResult<Self> {
        let conn = Client::connect(url)
            .await
            .map_err(CacheError::backend)?;
        Ok(Self { conn })
    }
}

impl L2CacheBackend for RedisBackend {}

impl CacheBackend for RedisBackend {
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>> {
        let future = async move {
            let value: Option<BulkString> = self
                .conn
                .get(key)
                .await
                .map_err(CacheError::backend)?;

            Ok(value.map(Vec::from))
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
                .set_with_options(
                    key,
                    BulkString::new(value),
                    None,
                    Some(SetExpiration::Ex(ttl.as_secs())),
                )
                .await
                .map_err(CacheError::backend)?;
            Ok(())
        };

        Box::pin(future)
    }

    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        let future = async move {
            self.conn
                .delex(key, None)
                .await
                .map_err(CacheError::backend)?;

            Ok(())
        };

        Box::pin(future)
    }
}
