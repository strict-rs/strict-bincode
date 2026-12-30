## Workspace Structure

- **`bincode`** (root) - Main crate: encode/decode traits, config, varint, error types, feature-gated modules
- **`derive/`** (`bincode_derive`) - Proc-macro crate providing `#[derive(Encode, Decode, BorrowDecode)]`, built on the `virtue` proc-macro framework
- **`compatibility/`** (`bincode_compatibility`) - Internal crate that tests backward compatibility with randomized roundtrips
- **`test-support/`** (`bincode-test-support`) - Keep this private development dependency versionless. The workspace imports it as `strict_test_support` so the codec and derive share assertion code with the `strict` branch. Only this crate declares the assertion and compiler test dependencies from `cargo-strict`. Enable its `diagnostics` feature for the codec's compiler tests.
- **`fuzz/`** (`bincode-fuzz`) - Fuzz targets (not a workspace member; separate `cargo fuzz` workflow)
