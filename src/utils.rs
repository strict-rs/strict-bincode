//! Shared private operations for the codec, including the sealed-trait marker.

/// Keeps Bincode's encoder and decoder interfaces tied to implementations in this crate.
pub trait Sealed {}

impl<T> Sealed for &mut T where T: Sealed {}
