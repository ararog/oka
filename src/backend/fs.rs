use crate::{CacheBackend, CacheError, CacheFutureResult, CacheResult, L2CacheBackend};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::fs;

#[derive(Serialize, Deserialize)]
struct DiskCacheEntry<'a> {
    expires_at_unix: u64,
    payload: &'a [u8],
}

/// FileSystemBackend
pub struct FileSystemBackend {
    base_dir: PathBuf,
}

unsafe impl Send for FileSystemBackend {}
unsafe impl Sync for FileSystemBackend {}

impl FileSystemBackend {
    /// Create a new FileSystemBackend
    pub async fn new(base_dir: impl Into<PathBuf>) -> CacheResult<Self> {
        let base_dir = base_dir.into();
        fs::create_dir_all(&base_dir)
            .await
            .map_err(CacheError::backend)?;
        Ok(Self { base_dir })
    }

    /// Return base directory path
    ///
    /// # Returns
    ///
    /// * `&PathBuf` - The base directory path
    pub fn base_dir(&self) -> &PathBuf {
        &self.base_dir
    }

    /// Return mutable base directory path
    ///
    /// # Returns
    ///
    /// * `&mut PathBuf` - The mutable base directory path
    pub fn base_dir_mut(&mut self) -> &mut PathBuf {
        &mut self.base_dir
    }

    fn key_to_path(&self, key: &str) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(key.as_bytes());
        let hash = hex::encode(hasher.finalize());
        self.base_dir
            .join(format!("{hash}.cache"))
    }

    fn now_unix() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

impl L2CacheBackend for FileSystemBackend {}

impl CacheBackend for FileSystemBackend {
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>> {
        let future = async move {
            let path = self.key_to_path(key);
            let data = match fs::read(&path).await {
                Ok(content) => content,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(CacheError::backend(e)),
            };

            let entry: DiskCacheEntry =
                postcard::from_bytes(&data).map_err(CacheError::serialization)?;

            if Self::now_unix() >= entry.expires_at_unix {
                // Lazy cleanup of expired file
                let _ = fs::remove_file(&path).await;
                return Ok(None);
            }

            Ok(Some(
                entry
                    .payload
                    .to_vec(),
            ))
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
            let path = self.key_to_path(key);
            let temp_path = path.with_extension("tmp");

            let entry = DiskCacheEntry {
                expires_at_unix: Self::now_unix() + ttl.as_secs(),
                payload: value,
            };

            let serialized = postcard::to_stdvec(&entry).map_err(CacheError::serialization)?;

            // Write to temp file first, then atomically rename to avoid partial reads
            fs::write(&temp_path, serialized)
                .await
                .map_err(CacheError::backend)?;

            fs::rename(&temp_path, &path)
                .await
                .map_err(CacheError::backend)?;

            Ok(())
        };

        Box::pin(future)
    }

    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        let future = async move {
            let path = self.key_to_path(key);
            match fs::remove_file(path).await {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(CacheError::backend(e)),
            }
        };

        Box::pin(future)
    }
}
