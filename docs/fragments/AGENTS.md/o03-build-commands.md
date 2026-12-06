## Build Commands

```sh
cargo build                          # build with default features (std, derive, serde)
cargo build --no-default-features    # build no_std core only
cargo clippy --workspace --all-targets  # lint the entire workspace
cargo +nightly fmt --all --check     # check formatting (edition 2024 requires nightly fmt)
cargo test --workspace               # run all tests
cargo test --test basic_types        # run a single test file
cargo test --test issues             # run the issues regression tests
cargo bench --bench varint           # run a specific benchmark (varint, inline, string)
```

Tests in `tests/basic_types/` use `observe_roundtrip` to retain each fixture, encoded prefix, and decode result across all four byte-order and integer-encoding combinations. They exercise the Serde codec alongside the native codec when the feature is enabled.
