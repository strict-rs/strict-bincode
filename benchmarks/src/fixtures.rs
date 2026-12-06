//! Wire inputs shared by Criterion and the paired native comparison.

/// Eight little-endian fixed-width integers.
pub const FIXED_SMALL: [[u8; 4]; 8] = [42_u32.to_le_bytes(); 8];

/// Sixty-four little-endian fixed-width integers.
pub const FIXED_LARGE: [[u8; 4]; 64] = [42_u32.to_le_bytes(); 64];

/// Sixty-four three-byte variable-width integers.
pub const VARINTS: [[u8; 3]; 64] = [[251, 8, 1]; 64];

/// Sixty-four one-byte variable-width integers.
pub const SINGLE_BYTE_VARINTS: [u8; 64] = [42; 64];

/// Sixteen strings with one-byte length prefixes.
pub const STRINGS: [[u8; 4]; 16] = [[3, b'a', b'b', b'c']; 16];

/// Sixteen strings with little-endian fixed-width length prefixes.
pub const FIXED_STRINGS: [[u8; 11]; 16] = [[3, 0, 0, 0, 0, 0, 0, 0, b'a', b'b', b'c']; 16];

/// A string array with its last element missing.
pub const SHORT_STRINGS: [[u8; 4]; 15] = [[3, b'a', b'b', b'c']; 15];

/// A fixed byte array large enough to exercise bulk copies.
pub const BULK_BYTES: [u8; 4096] = [42; 4096];
