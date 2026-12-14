use crate::{
    Cache, CacheBackend, CacheError, CacheFutureResult, CacheResult, L1CacheBackend,
    L2CacheBackend, SharedValue,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};

fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio runtime should initialize")
        .block_on(future)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct TestValue {
    count: u32,
    label: String,
}

impl SharedValue for TestValue {}

fn value(count: u32, label: &str) -> TestValue {
    TestValue { count, label: label.to_owned() }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum FailurePoint {
    Get,
    Set,
    Delete,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Call {
    Get(String),
    Set(String, Duration),
    Delete(String),
}

#[derive(Default)]
struct BackendState {
    values: HashMap<String, Vec<u8>>,
    calls: Vec<Call>,
    failures: HashMap<FailurePoint, String>,
}

#[derive(Default)]
struct MemoryBackend {
    state: Mutex<BackendState>,
}

impl MemoryBackend {
    fn seed(&self, key: &str, value: Vec<u8>) {
        self.state
            .lock()
            .expect("test backend mutex should not be poisoned")
            .values
            .insert(key.to_owned(), value);
    }

    fn fail(&self, point: FailurePoint, message: &str) {
        self.state
            .lock()
            .expect("test backend mutex should not be poisoned")
            .failures
            .insert(point, message.to_owned());
    }

    fn calls(&self) -> Vec<Call> {
        self.state
            .lock()
            .expect("test backend mutex should not be poisoned")
            .calls
            .clone()
    }

    fn value(&self, key: &str) -> Option<Vec<u8>> {
        self.state
            .lock()
            .expect("test backend mutex should not be poisoned")
            .values
            .get(key)
            .cloned()
    }

    fn get_value(&self, key: &str) -> CacheResult<Option<Vec<u8>>> {
        let mut state = self
            .state
            .lock()
            .expect("test backend mutex should not be poisoned");
        state
            .calls
            .push(Call::Get(key.to_owned()));

        if let Some(message) = state
            .failures
            .get(&FailurePoint::Get)
        {
            return Err(CacheError::backend(message));
        }

        Ok(state
            .values
            .get(key)
            .cloned())
    }

    fn set_value(&self, key: &str, value: &[u8], ttl: Duration) -> CacheResult<()> {
        let mut state = self
            .state
            .lock()
            .expect("test backend mutex should not be poisoned");
        state
            .calls
            .push(Call::Set(key.to_owned(), ttl));

        if let Some(message) = state
            .failures
            .get(&FailurePoint::Set)
        {
            return Err(CacheError::backend(message));
        }

        state
            .values
            .insert(key.to_owned(), value.to_vec());
        Ok(())
    }

    fn delete_value(&self, key: &str) -> CacheResult<()> {
        let mut state = self
            .state
            .lock()
            .expect("test backend mutex should not be poisoned");
        state
            .calls
            .push(Call::Delete(key.to_owned()));

        if let Some(message) = state
            .failures
            .get(&FailurePoint::Delete)
        {
            return Err(CacheError::backend(message));
        }

        state
            .values
            .remove(key);
        Ok(())
    }
}

impl L1CacheBackend for MemoryBackend {}
impl L2CacheBackend for MemoryBackend {}

impl CacheBackend for MemoryBackend {
    fn get<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, Option<Vec<u8>>> {
        Box::pin(async move { self.get_value(key) })
    }

    fn set<'a>(
        &'a self,
        key: &'a str,
        value: &'a [u8],
        ttl: Duration,
    ) -> CacheFutureResult<'a, ()> {
        Box::pin(async move { self.set_value(key, value, ttl) })
    }

    fn delete<'a>(&'a self, key: &'a str) -> CacheFutureResult<'a, ()> {
        Box::pin(async move { self.delete_value(key) })
    }
}

fn test_cache(ttl: Duration) -> (Cache<TestValue>, Arc<MemoryBackend>, Arc<MemoryBackend>) {
    let l1 = Arc::new(MemoryBackend::default());
    let l2 = Arc::new(MemoryBackend::default());
    let cache = Cache::new(l1.clone(), l2.clone(), ttl);
    (cache, l1, l2)
}

#[test]
fn cache_error_constructors_preserve_messages() {
    assert_eq!(CacheError::backend("offline").to_string(), "Backend error: offline");
    assert_eq!(
        CacheError::serialization("invalid bytes").to_string(),
        "Serialization error: invalid bytes"
    );
}

#[test]
fn cache_get_prefers_l1() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    let expected = value(7, "from L1");
    l1.seed("key", postcard::to_stdvec(&expected).unwrap());
    l2.seed("key", postcard::to_stdvec(&value(9, "from L2")).unwrap());

    let actual = run(cache.get("key")).unwrap();

    assert_eq!(actual, Some(expected));
    assert_eq!(l1.calls(), vec![Call::Get("key".to_owned())]);
    assert!(
        l2.calls()
            .is_empty()
    );
}

#[test]
fn cache_get_promotes_l2_hit_to_l1_without_expiration() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    let expected = value(5, "from L2");
    let raw = postcard::to_stdvec(&expected).unwrap();
    l2.seed("key", raw.clone());

    assert_eq!(run(cache.get("key")).unwrap(), Some(expected));
    assert_eq!(
        l1.calls(),
        vec![Call::Get("key".to_owned()), Call::Set("key".to_owned(), Duration::ZERO)]
    );
    assert_eq!(l1.value("key"), Some(raw));
    assert_eq!(l2.calls(), vec![Call::Get("key".to_owned())]);
}

#[test]
fn cache_get_returns_none_when_both_tiers_miss() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));

    assert_eq!(run(cache.get("missing")).unwrap(), None);
    assert_eq!(l1.calls(), vec![Call::Get("missing".to_owned())]);
    assert_eq!(l2.calls(), vec![Call::Get("missing".to_owned())]);
}

#[test]
fn cache_get_reports_serialization_errors_without_falling_back() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l1.seed("key", vec![0xff]);
    l2.seed("key", postcard::to_stdvec(&value(1, "valid")).unwrap());

    let result = run(cache.get("key"));

    assert!(matches!(result, Err(CacheError::Serialization(_))));
    assert_eq!(l1.calls(), vec![Call::Get("key".to_owned())]);
    assert!(
        l2.calls()
            .is_empty()
    );
}

#[test]
fn cache_get_propagates_backend_errors_and_stops() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l1.fail(FailurePoint::Get, "L1 unavailable");

    let result = run(cache.get("key"));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L1 unavailable"));
    assert_eq!(l1.calls(), vec![Call::Get("key".to_owned())]);
    assert!(
        l2.calls()
            .is_empty()
    );
}

#[test]
fn cache_get_propagates_l2_errors_after_an_l1_miss() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l2.fail(FailurePoint::Get, "L2 unavailable");

    let result = run(cache.get("key"));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L2 unavailable"));
    assert_eq!(l1.calls(), vec![Call::Get("key".to_owned())]);
    assert_eq!(l2.calls(), vec![Call::Get("key".to_owned())]);
}

#[test]
fn cache_get_propagates_l1_error_when_promoting_l2_hit() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l1.fail(FailurePoint::Set, "L1 unavailable");
    l2.seed("key", postcard::to_stdvec(&value(3, "value")).unwrap());

    let result = run(cache.get("key"));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L1 unavailable"));
    assert_eq!(
        l1.calls(),
        vec![Call::Get("key".to_owned()), Call::Set("key".to_owned(), Duration::ZERO)]
    );
    assert_eq!(l2.calls(), vec![Call::Get("key".to_owned())]);
}

#[test]
fn cache_get_reports_serialization_errors_for_l2_values() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l2.seed("key", vec![0xff]);

    let result = run(cache.get("key"));

    assert!(matches!(result, Err(CacheError::Serialization(_))));
    assert_eq!(
        l1.calls(),
        vec![Call::Get("key".to_owned()), Call::Set("key".to_owned(), Duration::ZERO)]
    );
    assert_eq!(l2.calls(), vec![Call::Get("key".to_owned())]);
}

#[test]
fn cache_set_serializes_and_writes_l2_then_l1_with_their_ttls() {
    let ttl = Duration::from_secs(90);
    let (cache, l1, l2) = test_cache(ttl);
    let expected = value(12, "cached");

    run(cache.set("key", expected.clone())).unwrap();

    let raw = l2
        .value("key")
        .expect("L2 should receive the value");
    assert_eq!(postcard::from_bytes::<TestValue>(&raw).unwrap(), expected);
    assert_eq!(l1.value("key"), Some(raw));
    assert_eq!(l2.calls(), vec![Call::Set("key".to_owned(), ttl)]);
    assert_eq!(l1.calls(), vec![Call::Set("key".to_owned(), Duration::ZERO)]);
}

#[test]
fn cache_set_propagates_l2_error_without_writing_l1() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l2.fail(FailurePoint::Set, "L2 unavailable");

    let result = run(cache.set("key", value(1, "value")));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L2 unavailable"));
    assert_eq!(l2.calls(), vec![Call::Set("key".to_owned(), Duration::from_secs(30))]);
    assert!(
        l1.calls()
            .is_empty()
    );
}

#[test]
fn cache_set_propagates_l1_error_after_writing_l2() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l1.fail(FailurePoint::Set, "L1 unavailable");

    let result = run(cache.set("key", value(2, "value")));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L1 unavailable"));
    assert_eq!(l2.calls(), vec![Call::Set("key".to_owned(), Duration::from_secs(30))]);
    assert_eq!(l1.calls(), vec![Call::Set("key".to_owned(), Duration::ZERO)]);
    assert!(
        l2.value("key")
            .is_some()
    );
    assert_eq!(l1.value("key"), None);
}

#[test]
fn cache_invalidate_deletes_both_tiers() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));

    run(cache.invalidate("key")).unwrap();

    assert_eq!(l1.calls(), vec![Call::Delete("key".to_owned())]);
    assert_eq!(l2.calls(), vec![Call::Delete("key".to_owned())]);
}

#[test]
fn cache_invalidate_propagates_l2_error_after_deleting_l1() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l2.fail(FailurePoint::Delete, "L2 unavailable");

    let result = run(cache.invalidate("key"));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L2 unavailable"));
    assert_eq!(l1.calls(), vec![Call::Delete("key".to_owned())]);
    assert_eq!(l2.calls(), vec![Call::Delete("key".to_owned())]);
}

#[test]
fn cache_invalidate_propagates_l1_error_without_deleting_l2() {
    let (cache, l1, l2) = test_cache(Duration::from_secs(30));
    l1.fail(FailurePoint::Delete, "L1 unavailable");

    let result = run(cache.invalidate("key"));

    assert!(matches!(result, Err(CacheError::Backend(message)) if message == "L1 unavailable"));
    assert_eq!(l1.calls(), vec![Call::Delete("key".to_owned())]);
    assert!(
        l2.calls()
            .is_empty()
    );
}

#[cfg(feature = "fs")]
mod filesystem_backend {
    use super::*;
    use crate::{CacheBackend, backend::FileSystemBackend};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!("oka-test-{}-{id}", std::process::id())))
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn filesystem_backend_creates_directory_and_supports_get_set_delete() {
        let directory = TempDirectory::new();
        let backend = run(FileSystemBackend::new(&directory.0)).unwrap();

        assert_eq!(backend.base_dir(), &directory.0);
        assert_eq!(run(backend.get("missing")).unwrap(), None);

        run(backend.set("key", b"first", Duration::from_secs(60))).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), Some(b"first".to_vec()));

        run(backend.set("key", b"updated", Duration::from_secs(60))).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), Some(b"updated".to_vec()));

        run(backend.delete("key")).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), None);
        run(backend.delete("key")).unwrap();
    }

    #[test]
    fn filesystem_backend_lazily_removes_expired_entries() {
        let directory = TempDirectory::new();
        let backend = run(FileSystemBackend::new(&directory.0)).unwrap();
        run(backend.set("expired", b"data", Duration::ZERO)).unwrap();

        assert_eq!(run(backend.get("expired")).unwrap(), None);
        assert_eq!(
            fs::read_dir(&directory.0)
                .unwrap()
                .count(),
            0
        );
    }

    #[test]
    fn filesystem_backend_reports_corrupt_entry_as_serialization_error() {
        use sha2::{Digest, Sha256};

        let directory = TempDirectory::new();
        let backend = run(FileSystemBackend::new(&directory.0)).unwrap();
        let key_hash = hex::encode(Sha256::digest(b"corrupt"));
        fs::write(
            directory
                .0
                .join(format!("{key_hash}.cache")),
            [0xff],
        )
        .unwrap();

        let result = run(backend.get("corrupt"));

        assert!(matches!(result, Err(CacheError::Serialization(_))));
    }
}

#[cfg(feature = "mock")]
mod mock_backend {
    use super::*;
    use crate::{CacheBackend, backend::MockBackend};

    #[test]
    fn mock_backend_stores_expires_and_deletes_entries() {
        let backend = MockBackend::default();

        assert_eq!(run(backend.get("missing")).unwrap(), None);
        run(backend.set("key", b"first", Duration::from_secs(30))).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), Some(b"first".to_vec()));

        run(backend.set("key", b"updated", Duration::from_secs(30))).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), Some(b"updated".to_vec()));

        run(backend.delete("key")).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), None);
        run(backend.delete("key")).unwrap();
    }

    #[test]
    fn mock_backend_does_not_return_zero_ttl_entries() {
        let backend = MockBackend::default();
        run(backend.set("expired", b"data", Duration::ZERO)).unwrap();

        assert_eq!(run(backend.get("expired")).unwrap(), None);
    }
}

#[cfg(feature = "moka")]
mod moka_backend {
    use super::*;
    use crate::{CacheBackend, backend::MokaBackend};

    #[test]
    fn moka_backend_stores_and_deletes_entries() {
        let backend = MokaBackend::new(100, Duration::from_secs(60));

        assert_eq!(run(backend.get("missing")).unwrap(), None);
        run(backend.set("key", b"data", Duration::ZERO)).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), Some(b"data".to_vec()));

        run(backend.delete("key")).unwrap();
        assert_eq!(run(backend.get("key")).unwrap(), None);
    }
}
