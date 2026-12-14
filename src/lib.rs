#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

#[cfg(all(feature = "redis", not(feature = "runtime-tokio")))]
compile_error!("Redis backend is only supported with Tokio");

use serde::{Serialize, de::DeserializeOwned};
use std::marker::PhantomData;
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
use std::sync::Arc;
use std::{pin::Pin, time::Duration};
use thiserror::Error;

/// Backend module
pub mod backend;
#[cfg(test)]
mod tests;

/// Type alias for result
pub type CacheResult<T> = Result<T, CacheError>;
/// Type alias for boxed future result
pub type CacheFutureResult<'a, T> = Pin<Box<dyn Future<Output = CacheResult<T>> + Send + 'a>>;

#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
/// Typed lias for Shared data
pub type Shared<T> = Arc<T>;

#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
/// Trait bounds alias for L2 cache backend
pub trait SharedValue: Send + Sync {}

#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
/// Trait bounds alias for L2 cache backend
pub trait SharedL1CacheBackend: L1CacheBackend + Send + Sync {}

#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
impl<T> SharedL1CacheBackend for T where T: L1CacheBackend + Send + Sync {}

#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
/// Trait bounds alias for L2 cache backend
pub trait SharedL2CacheBackend: L2CacheBackend + Send + Sync {}

#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
impl<T> SharedL2CacheBackend for T where T: L2CacheBackend + Send + Sync {}

#[derive(Error, Debug)]
/// CacheError type and its variants
pub enum CacheError {
    #[error("Backend error: {0}")]
    /// Variant for backend errors
    Backend(String),
    #[error("Serialization error: {0}")]
    /// Variant for serialization errors
    Serialization(String),
}

impl CacheError {
    /// Create a backend error
    pub fn backend(error: impl ToString) -> CacheError {
        CacheError::Backend(error.to_string())
    }

    /// Create a serialization error
    pub fn serialization(error: impl ToString) -> CacheError {
        CacheError::Serialization(error.to_string())
    }
}

/// L1CacheBackend definition
pub trait L1CacheBackend: CacheBackend {}

/// L2CacheBackend definition
pub trait L2CacheBackend: CacheBackend {}

/// L2 Baackend trait
pub trait CacheBackend {
    /// Get a entry
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>>;
    /// Set a entry
    fn set<'a>(&'a self, key: &'a str, value: &'a [u8], ttl: Duration)
    -> CacheFutureResult<'a, ()>;
    /// Delete a entry
    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()>;
}

/// OkaCache is our main type
pub struct Cache<V> {
    l1: Shared<dyn SharedL1CacheBackend>,
    l2: Shared<dyn SharedL2CacheBackend>,
    l2_ttl: Duration,
    _marker: PhantomData<V>,
}

impl<V> Cache<V>
where
    V: Clone + SharedValue + Serialize + DeserializeOwned + 'static,
{
    /// Crate a enw Cache
    pub fn new(
        l1: Shared<dyn SharedL1CacheBackend>,
        l2: Shared<dyn SharedL2CacheBackend>,
        l2_ttl: Duration,
    ) -> Self {
        Self { l1, l2, l2_ttl, _marker: PhantomData }
    }

    /// Retrieve a value from the cache
    pub fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<V>> {
        let future = async move {
            if let Some(raw) = self
                .l1
                .get(key)
                .await?
            {
                let val: V = postcard::from_bytes(&raw).map_err(CacheError::serialization)?;

                return Ok(Some(val));
            }

            if let Some(raw) = self
                .l2
                .get(key)
                .await?
            {
                self.l1
                    .set(key, &raw, Duration::from_secs(0))
                    .await?;

                let val: V = postcard::from_bytes(&raw).map_err(CacheError::serialization)?;

                return Ok(Some(val));
            }

            Ok(None)
        };

        Box::pin(future)
    }

    /// Set a value on cache
    pub fn set<'a>(&'a self, key: &'a str, value: V) -> CacheFutureResult<'a, ()> {
        let future = async move {
            let raw: Vec<u8> = postcard::to_stdvec(&value).map_err(CacheError::serialization)?;
            self.l2
                .set(key, &raw, self.l2_ttl)
                .await?;
            self.l1
                .set(key, &raw, Duration::from_secs(0))
                .await?;
            Ok(())
        };

        Box::pin(future)
    }

    /// Invalidate an entry
    pub fn invalidate<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        let future = async move {
            self.l1
                .delete(key)
                .await?;
            self.l2
                .delete(key)
                .await?;
            Ok(())
        };

        Box::pin(future)
    }
}
