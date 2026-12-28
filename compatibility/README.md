<!-- Do not edit; generated file. -->

# Bincode compatibility tests

Run `cargo test -p bincode_compatibility` from the repository root. The private compatibility crate uses the local codec. Each `test_same` trial compares the bytes from the Bincode 1 compatibility functions, native encoding, and Serde encoding. The trial also checks that each decoder restores the original value and that decoders reporting a byte count consume the complete input.

## Add a case

1. Add a module to `compatibility/src/` and register it alphabetically in `compatibility/src/lib.rs`. For a borrowed example, retain the project link, attribution, and applicable license alongside the fixture.
2. Follow `compatibility/src/membership.rs` for a randomized fixture. Derive `serde::Serialize`, `serde::Deserialize`, `bincode::Encode`, `bincode::Decode`, `Debug`, and `PartialEq`. Keep the fixture self-contained so each field supports all three codecs.
3. Pass the fixture to `crate::test_same`. For randomized inputs, use `rand::rng()`, the shared `crate::gen_string` helper where applicable, and `try_for_each` so the first failure retains its input and trial outcomes.

The matrix covers both byte orders with both fixed and variable integer encoding. Compare the three encoders within each configuration. Switching the byte order or integer encoding can change the expected bytes.
