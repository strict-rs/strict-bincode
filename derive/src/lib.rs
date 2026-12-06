//! Derive implementations for Bincode's native encode and decode traits.

/// Parse derive attributes and emit native trait implementations.
mod generation;

use virtue::prelude::Error;
use virtue::prelude::TokenStream;

/// The native trait requested by a derive invocation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Codec {
  /// Serialize into a native encoder.
  Encode,
  /// Decode owned values.
  Decode,
  /// Decode values that can borrow from the input.
  BorrowDecode,
}

#[proc_macro_derive(Encode, attributes(bincode))]
/// Emit the native `Encode` implementation for a struct or enum.
#[allow(
  clippy::single_call_fn,
  reason = "the compiler calls this entry point for the Encode derive"
)]
pub fn derive_encode(input: TokenStream) -> TokenStream {
  Codec::Encode.derive(input).unwrap_or_else(Error::into_token_stream)
}

#[proc_macro_derive(Decode, attributes(bincode))]
/// Emit both the owned `Decode` and borrowed `BorrowDecode` implementations.
#[allow(
  clippy::single_call_fn,
  reason = "the compiler calls this entry point for the Decode derive"
)]
pub fn derive_decode(input: TokenStream) -> TokenStream {
  Codec::Decode.derive(input).unwrap_or_else(Error::into_token_stream)
}

#[proc_macro_derive(BorrowDecode, attributes(bincode))]
/// Emit a `BorrowDecode` implementation that can borrow from the input.
#[allow(
  clippy::single_call_fn,
  reason = "the compiler calls this entry point for the BorrowDecode derive"
)]
pub fn derive_borrow_decode(input: TokenStream) -> TokenStream {
  Codec::BorrowDecode.derive(input).unwrap_or_else(Error::into_token_stream)
}
