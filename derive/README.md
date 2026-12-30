<!-- Do not edit; generated file. -->

# Bincode derive macros

Enable the `derive` feature on `bincode` to use `Encode`, `Decode`, and `BorrowDecode`. The default feature set already enables it. The codec selects the matching `bincode_derive` version on `cargo-upgrade`.

```toml
[dependencies]
bincode = { version = "4.0.2", registry = "cargo-upgrade", default-features = false, features = ["derive"] }
```

Use `Decode` for owned data. It emits both the owned and borrowed implementations. Use `BorrowDecode` directly when a type borrows from the input buffer.

## Follow a derive

The compiler enters the selected macro in `src/lib.rs`. The shared implementation in `src/generation/codec.rs` parses the input with `virtue`, interprets the options from `src/generation/attribute.rs`, and sends the body to `derive_struct.rs` or `derive_enum.rs`. The parser retains spans so an invalid option points back to the offending token.

Inspect generated implementations under `target/generated/bincode/`. Run `just test-all` from the `upgrade` checkout, which includes the private test crate. The repository's `tests/derive_diagnostics.rs` exercises both accepted attributes and rejected inputs through the compiler. The runtime tests also cover renamed crate paths and decoding into borrowed values.
