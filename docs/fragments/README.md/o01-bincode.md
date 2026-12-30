# Bincode
<img align="right" src="./logo.svg" />

[MIT license](LICENSE.md)

Bincode 4 encodes Rust values into bytes and decodes them from slices or streams. Use `encode_to_vec` and `decode_from_slice` for in-memory data. The reader and writer APIs also work with files, network streams, and compression libraries such as [flate2](https://github.com/rust-lang/flate2-rs).

Configure the `cargo-upgrade` registry in Cargo and declare the codec in your manifest.

```toml
[dependencies]
bincode = { version = "4.0.2", registry = "cargo-upgrade" }
```

The default features enable `std`, `serde`, and `derive`. Cargo selects the matching `bincode_derive` release automatically. Set `default-features = false` for a core-only build and enable `alloc` if you need owned collections without `std`.

Run the full test suite with `just test-all` from the `upgrade` checkout. The suite uses a private test crate that Cargo omits from the published packages.
