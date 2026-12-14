#![cfg(all(feature = "redis", feature = "runtime-tokio"))]

mod common;

use oka::backend::RedisBackend;

#[test]
#[ignore = "requires Redis; set OKA_REDIS_URL to run"]
fn redis_backend_round_trips_values_and_deletes_entries() {
    let url = std::env::var("OKA_REDIS_URL").expect("set OKA_REDIS_URL to a Redis connection URL");

    let result = common::run(async {
        let backend = RedisBackend::new(&url)
            .await
            .map_err(|error| error.to_string())?;
        let key = common::unique_key("redis");
        common::exercise_backend(&backend, &key).await
    });

    assert!(result.is_ok(), "{}", result.unwrap_err());
}
