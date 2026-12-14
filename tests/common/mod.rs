use oka::CacheBackend;
use std::{
    future::Future,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

static NEXT_KEY: AtomicU64 = AtomicU64::new(0);

pub fn unique_key(backend: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT_KEY.fetch_add(1, Ordering::Relaxed);

    format!("oka:{backend}:{}:{timestamp}:{sequence}", std::process::id())
}

pub fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio runtime should initialize")
        .block_on(future)
}

pub async fn exercise_backend(backend: &impl CacheBackend, key: &str) -> Result<(), String> {
    let result = exercise_operations(backend, key).await;
    let cleanup = backend
        .delete(key)
        .await
        .map_err(|error| format!("cleanup failed: {error}"));

    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(error),
        (Ok(()), Err(error)) => Err(error),
        (Err(error), Err(cleanup_error)) => Err(format!("{error}; {cleanup_error}")),
    }
}

async fn exercise_operations(backend: &impl CacheBackend, key: &str) -> Result<(), String> {
    if backend
        .get(key)
        .await
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("new test key unexpectedly existed".to_owned());
    }

    let first = b"oka integration value";
    backend
        .set(key, first, Duration::from_secs(60))
        .await
        .map_err(|error| error.to_string())?;
    if backend
        .get(key)
        .await
        .map_err(|error| error.to_string())?
        .as_deref()
        != Some(first)
    {
        return Err("backend did not return the value it stored".to_owned());
    }

    let updated = b"updated integration value";
    backend
        .set(key, updated, Duration::from_secs(60))
        .await
        .map_err(|error| error.to_string())?;
    if backend
        .get(key)
        .await
        .map_err(|error| error.to_string())?
        .as_deref()
        != Some(updated)
    {
        return Err("backend did not return the updated value".to_owned());
    }

    backend
        .delete(key)
        .await
        .map_err(|error| error.to_string())?;
    if backend
        .get(key)
        .await
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err("backend returned an entry after deletion".to_owned());
    }

    Ok(())
}
