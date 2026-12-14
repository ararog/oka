#![cfg(all(feature = "memcache", feature = "runtime-tokio"))]

mod common;

use oka::backend::MemcacheBackend;

#[test]
#[ignore = "requires Memcached; set OKA_MEMCACHE_URL to host:port to run"]
fn memcache_backend_round_trips_values_and_deletes_entries() {
    let url =
        std::env::var("OKA_MEMCACHE_URL").expect("set OKA_MEMCACHE_URL to a Memcached host:port");

    let result = common::run(async {
        let backend = MemcacheBackend::new(&url)
            .await
            .map_err(|error| error.to_string())?;
        let key = common::unique_key("memcache");
        common::exercise_backend(&backend, &key).await
    });

    assert!(result.is_ok(), "{}", result.unwrap_err());
}
