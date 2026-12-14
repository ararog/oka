#[cfg(feature = "fs")]
mod fs;
#[cfg(feature = "memcache")]
mod memcache;
#[cfg(feature = "mock")]
mod mock;
#[cfg(feature = "moka")]
mod moka;
#[cfg(feature = "redis")]
mod redis;

#[cfg(feature = "fs")]
pub use fs::FileSystemBackend;
#[cfg(feature = "memcache")]
pub use memcache::MemcacheBackend;
#[cfg(feature = "mock")]
pub use mock::MockBackend;
#[cfg(feature = "moka")]
pub use moka::MokaBackend;
#[cfg(feature = "redis")]
pub use redis::RedisBackend;
