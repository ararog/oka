# oka

[![Crates.io downloads](https://img.shields.io/crates/d/oka)](https://crates.io/crates/oka) [![crates.io](https://img.shields.io/crates/v/oka?style=flat-square)](https://crates.io/crates/oka) [![Build Status](https://github.com/ararog/oka/actions/workflows/rust.yml/badge.svg?event=push)](https://github.com/ararog/oka/actions/workflows/rust.yml) ![Crates.io MSRV](https://img.shields.io/crates/msrv/oka) [![Documentation](https://docs.rs/oka/badge.svg)](https://docs.rs/oka/latest/oka) [![MIT licensed](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/ararog/oka/blob/main/LICENSE.md)  [![codecov](https://codecov.io/gh/ararog/oka/graph/badge.svg?token=T0HSBAPVSI)](https://codecov.io/gh/ararog/oka)

oka is a L1 and L2 caching library for rust async applications.

## Features

- L1 and L2 cache
- L1 backends: Moka
- L2 backends: Filesystem, Redis, Memcache and Mock

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
oka = "0.1.0"
```

### Feature Flags

Choose the appropriate runtime feature for your project:

- `runtime-tokio` (default): Use with Tokio runtime
- `runtime-smol`: Use with smol runtime
- `fs`: Filesystem cache
- `memcache`: Memcache support
- `mock`: Mocking support
- `moka`: Moka support
- `redis`: Redis suuport

## Getting Started

## Integration Tests

The Redis and Memcached integration tests are ignored by default because they require running services. Run them with a service URL:

```sh
OKA_REDIS_URL=redis://127.0.0.1:6379 cargo test --test redis_backend -- --ignored
OKA_MEMCACHE_URL=127.0.0.1:11211 cargo test --test memcache_backend -- --ignored
```

## License

Licensed under either of

- Apache License, Version 2.0
  (LICENSE-APACHE or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license
  (LICENSE-MIT or <https://opensource.org/licenses/MIT>)

at your option.

## Author

Rogerio Pereira Araujo <rogerio.araujo@gmail.com>
