#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! Bincode is a crate for encoding and decoding using a tiny binary
//! serialization strategy.  Using it, you can easily go from having
//! an object in memory, quickly serialize it to bytes, and then
//! deserialize it back just as fast!
//!
//! If you're coming from bincode 1, check out our [migration guide](migration_guide/index.html)
//!
//! # Serde
//!
//! Serde is an optional dependency. To use serde, enable the `serde` feature. See
//! [Features](#features) for more information.
//!
//! # Features
//!
//! |Name  |Default?|Affects MSRV?|Supported types for Encode/Decode|Enabled methods                                                  |Other|
//! |------|--------|-------------|-----------------------------------------|-----------------------------------------------------------------|-----|
//! |std   | Yes    | No          |`HashMap` and `HashSet`|`decode_from_std_read` and `encode_into_std_write`|
//! |alloc | Yes    | No          |All common containers in alloc, like `Vec`, `String`, `Box`|`encode_to_vec`|
//! |atomic| Yes    | No          |All `Atomic*` integer types, e.g. `AtomicUsize`, and `AtomicBool`||
//! |derive| Yes    | No          |||Enables the `BorrowDecode`, `Decode` and `Encode` derive macros|
//! |serde | No     | Yes (MSRV reliant on serde)|`Compat` and `BorrowCompat`, which will work for all types that implement serde's traits|serde-specific encode/decode functions in the [serde] module|Note: There are several [known issues](serde/index.html#known-issues) when using serde and bincode|
//!
//! # Which functions to use
//!
//! Bincode has a couple of pairs of functions that are used in different situations.
//!
//! |Situation|Encode|Decode|
//! |---|---|---
//! |You're working with [`fs::File`] or [`net::TcpStream`]|[`encode_into_std_write`]|[`decode_from_std_read`]|
//! |you're working with in-memory buffers|[`encode_to_vec`]|[`decode_from_slice`]|
//! |You want to use a custom [Reader] and [Writer]|[`encode_into_writer`]|[`decode_from_reader`]|
//! |You're working with pre-allocated buffers or on embedded targets|[`encode_into_slice`]|[`decode_from_slice`]|
//!
//! **Note:** If you're using `serde`, use `bincode::serde::...` instead of `bincode::...`
//!
//! # Example
//!
//! ```rust
//! let mut slice = [0u8; 100];
//!
//! // You can encode any type that implements `Encode`.
//! // You can automatically implement this trait on custom types with the `derive` feature.
//! let input = (
//!     0u8,
//!     10u32,
//!     10000i128,
//!     'a',
//!     [0u8, 1u8, 2u8, 3u8]
//! );
//!
//! let length = bincode::encode_into_slice(
//!     input,
//!     &mut slice,
//!     bincode::config::standard()
//! ).unwrap();
//!
//! let slice = &slice[..length];
//! println!("Bytes written: {:?}", slice);
//!
//! // Decoding works the same as encoding.
//! // The trait used is `Decode`, and can also be automatically implemented with the `derive` feature.
//! let decoded: (u8, u32, i128, char, [u8; 4]) = bincode::decode_from_slice(slice, bincode::config::standard()).unwrap().0;
//!
//! assert_eq!(decoded, input);
//! ```
//!
//! [`fs::File`]: std::fs::File
//! [`net::TcpStream`]: std::net::TcpStream

#![doc(html_root_url = "https://docs.rs/bincode/4.0.0")]
#![crate_name = "bincode"]
#![crate_type = "rlib"]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(any(feature = "std", test))]
extern crate std;

mod atomic;
mod features;
mod tuples;
pub(crate) mod utils;
pub(crate) mod varint;

/// Native variable-width integer wire format.
struct VarintWire;

/// Copy byte ranges already split at the same request length by the slice adapters.
#[inline]
fn copy_byte_range(destination: &mut [u8], source: &[u8]) {
  let (destination_blocks, destination_tail) = destination.as_chunks_mut::<64>();
  let (source_blocks, source_tail) = source.as_chunks::<64>();
  for (out_block, in_block) in destination_blocks.iter_mut().zip(source_blocks) {
    *out_block = *in_block;
  }
  for (out_byte, byte) in destination_tail.iter_mut().zip(source_tail) {
    *out_byte = *byte;
  }
}

use de::Decoder as _;
use de::DecoderImpl;
use de::read::Reader;
use de::read::SliceReader;
use enc::EncoderImpl;
use enc::write::SliceWriter;
use enc::write::Writer;
use error::DecodeError;
use error::EncodeError;
#[cfg(any(feature = "alloc", feature = "std", feature = "derive", feature = "serde"))]
pub use features::*;

pub mod config;
#[macro_use]
pub mod de;
pub mod enc;
pub mod error;

use config::Config;
pub use de::BorrowDecode;
pub use de::Decode;
pub use enc::Encode;

/// Encode the given value into the given slice. Returns the amount of bytes that have been written.
///
/// See the [config] module for more information on configurations.
///
/// # Errors
/// Returns an encoding error or an error if the destination is too short.
///
/// [config]: config/index.html
pub fn encode_into_slice<E: Encode, C: Config>(payload: E, dst: &mut [u8], config: C) -> Result<usize, EncodeError> {
  let writer = SliceWriter::new(dst);
  let mut encoder = EncoderImpl::<_, C>::new(writer, config);
  payload.encode(&mut encoder)?;
  Ok(encoder.into_writer().bytes_written())
}

/// Encode the given value into a custom [Writer].
///
/// See the [config] module for more information on configurations.
///
/// # Errors
/// Returns the first error encountered by the encoder or writer.
///
/// [config]: config/index.html
pub fn encode_into_writer<E: Encode, W: Writer, C: Config>(payload: E, writer: W, config: C) -> Result<(), EncodeError> {
  let mut encoder = EncoderImpl::<_, C>::new(writer, config);
  payload.encode(&mut encoder)?;
  Ok(())
}

/// Decode an owned value from the beginning of a slice with the default context `()`.
///
/// The returned byte count identifies where the next value starts. Use [`borrow_decode_from_slice`]
/// to return values that borrow from the input.
///
/// # Errors
/// Returns the value decoder's error, including a short input or an exhausted byte limit.
#[allow(
  clippy::single_call_fn,
  reason = "public entry point for owned slice decoding with the default context"
)]
pub fn decode_from_slice<D: Decode<()>, C: Config>(src: &[u8], config: C) -> Result<(D, usize), DecodeError> {
  decode_from_slice_with_context(src, config, ())
}

/// Decode an owned value with caller-provided state and return the consumed byte count.
///
/// The decoder makes `context` available to the value's [`Decode`] implementation.
///
/// # Errors
/// Propagates the contextual decoder's first error.
#[allow(
  clippy::single_call_fn,
  reason = "public entry point for callers supplying an owned decoder context"
)]
pub fn decode_from_slice_with_context<Context, D: Decode<Context>, C: Config>(
  src: &[u8],
  config: C,
  context: Context,
) -> Result<(D, usize), DecodeError> {
  decode_slice(src, config, context, D::decode)
}

/// Decode a value that can borrow from `src` and report the consumed byte count.
///
/// # Errors
/// Returns the borrowing decoder's first error, such as truncated input or invalid UTF-8.
#[allow(
  clippy::single_call_fn,
  reason = "public borrowing slice decoder with the default context"
)]
pub fn borrow_decode_from_slice<'a, D: BorrowDecode<'a, ()>, C: Config>(src: &'a [u8], config: C) -> Result<(D, usize), DecodeError> {
  borrow_decode_from_slice_with_context(src, config, ())
}

/// Decode from a slice with caller-provided context and preserve borrows into the input.
///
/// The returned byte count identifies the decoded prefix.
///
/// # Errors
/// Returns the error from the contextual [`BorrowDecode`] implementation.
#[allow(
  clippy::single_call_fn,
  reason = "public borrowing slice decoder for callers supplying their own context"
)]
pub fn borrow_decode_from_slice_with_context<'a, Context, D: BorrowDecode<'a, Context>, C: Config>(
  src: &'a [u8],
  config: C,
  context: Context,
) -> Result<(D, usize), DecodeError> {
  decode_slice(src, config, context, D::borrow_decode)
}

/// Decode against a slice and report the offset using the same reader that served the bytes.
fn decode_slice<'a, Context, D, C: Config>(
  src: &'a [u8],
  config: C,
  context: Context,
  read_value: impl FnOnce(&mut DecoderImpl<SliceReader<'a>, C, Context>) -> Result<D, DecodeError>,
) -> Result<(D, usize), DecodeError> {
  let reader = SliceReader::new(src);
  let mut decoder = DecoderImpl::new(reader, config, context);
  let payload = read_value(&mut decoder)?;
  // The slice reader can only retain or shorten the original input.
  Ok((payload, src.len().wrapping_sub(decoder.reader().slice.len())))
}

/// Attempt to decode a given type `D` from the given [Reader].
///
/// See the [config] module for more information on configurations.
///
/// # Errors
/// Returns the first reader, byte limit, or value validation error.
///
/// [config]: config/index.html
pub fn decode_from_reader<D: Decode<()>, R: Reader, C: Config>(reader: R, config: C) -> Result<D, DecodeError> {
  let mut decoder = DecoderImpl::<_, C, ()>::new(reader, config, ());
  D::decode(&mut decoder)
}

// TODO: Currently our doctests fail when trying to include the specs because the specs depend on
// `derive` and `alloc`. But we want to have the specs in the docs always
#[cfg(all(feature = "alloc", feature = "derive", doc))]
pub mod spec {
  #![doc = include_str!("../docs/spec.md")]
}

#[cfg(doc)]
pub mod migration_guide {
  #![doc = include_str!("../docs/migration_guide.md")]
}

// Test the examples in readme.md
#[cfg(all(feature = "alloc", feature = "derive", doctest))]
mod readme {
  #![doc = include_str!("../README.md")]
}
