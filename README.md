<!-- Do not edit; generated file. -->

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

## API documentation

Run `cargo doc --package bincode --all-features --open` in this checkout for the API of the selected version. The [migration guide](docs/migration_guide.md) covers the Bincode 1 compatibility functions and the native codec.

## Bincode in the Wild

* [google/tarpc](https://github.com/google/tarpc): Bincode is used to serialize and deserialize networked RPC messages.
* [servo/webrender](https://github.com/servo/webrender): Bincode records WebRender API calls for record/replay-style graphics debugging.
* [servo/ipc-channel](https://github.com/servo/ipc-channel): IPC-Channel uses Bincode to send structs between processes using a channel-like API.
* [ajeetdsouza/zoxide](https://github.com/ajeetdsouza/zoxide): zoxide uses Bincode to store a database of directories and their access frequencies on disk.

## Example

```rust
use bincode::{config, Decode, Encode};

#[derive(Encode, Decode, PartialEq, Debug)]
struct Entity {
    x: f32,
    y: f32,
}

#[derive(Encode, Decode, PartialEq, Debug)]
struct World(Vec<Entity>);

fn main() {
    let config = config::standard();

    let world = World(vec![Entity { x: 0.0, y: 4.0 }, Entity { x: 10.0, y: 20.5 }]);

    let encoded: Vec<u8> = bincode::encode_to_vec(&world, config).unwrap();

    // The length of the vector is encoded as a varint u64, which in this case gets collapsed to a single byte
    // See the documentation on varint for more info for that.
    // The 4 floats are encoded in 4 bytes each.
    assert_eq!(encoded.len(), 1 + 4 * 4);

    let (decoded, len): (World, usize) = bincode::decode_from_slice(&encoded[..], config).unwrap();

    assert_eq!(world, decoded);
    assert_eq!(len, encoded.len()); // read all bytes
}
```

## Specification

The [wire format specification](docs/spec.md) describes the representation of values and the configuration choices that affect it.

## FAQ

### Is Bincode suitable for storage?

The encoding format is stable, provided the same configuration is used.
This should ensure that later versions can still read data produced by a previous versions of the library if no major version change
has occurred.

Bincode's compatibility surfaces preserve the bincode 1 wire format when the same configuration is used.

Bincode is invariant over byte-order, making an exchange between different
architectures possible. It is also rather space efficient, as it stores no
metadata like struct field names in the output format and writes long streams of
binary data without needing any potentially size-increasing encoding.

As a result, Bincode is suitable for storing data. Be aware that it does not
implement any sort of data versioning scheme or file headers, as these
features are outside the scope of this crate.

### Is Bincode suitable for untrusted inputs?

Bincode attempts to protect against hostile data. There is a maximum size
configuration available (`Configuration::with_limit`), but not enabled in the
default configuration. Enabling it causes pre-allocation size to be limited to
prevent against memory exhaustion attacks.

Deserializing any incoming data will not cause undefined behavior or memory
issues, assuming that the deserialization code for the struct is safe itself.

Bincode can be used for untrusted inputs in the sense that it will not create a
security issues in your application, provided the configuration is changed to enable a
maximum size limit. Malicious inputs will fail upon deserialization.

### What is Bincode's MSRV (minimum supported Rust version)?

Bincode 4.0 requires Rust `1.100`. Increases to the minimum supported Rust version count as breaking changes, subject to the feature-specific requirements documented in the crate root.

### Why does bincode not respect `#[repr(u8)]`?

Bincode will encode enum variants as a `u32`. If you're worried about storage size, we can recommend enabling `Configuration::with_variable_int_encoding()`. This option is enabled by default with the `standard` configuration. In this case enum variants will almost always be encoded as a `u8`.

The [wire format](docs/spec.md) defines the encoded discriminant independently of the enum's in-memory representation.

If you really want to use bincode to encode/decode a different protocol, consider implementing `Encode` and `Decode` yourself. `bincode-derive` will output the generated implementation in `target/generated/bincode/<name>_Encode.rs` and `target/generated/bincode/<name>_Decode.rs` which should get you started.
