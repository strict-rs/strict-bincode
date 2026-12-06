### Core Traits (no_std, no alloc)

- **`Encode`** (`src/enc.rs`) - Serialization trait. Types implement `encode<E: Encoder>()`.
- **`Decode<Context>`** (`src/de.rs`) - Deserialization for owned types. Generic over a `Context` type parameter for arena allocators etc.
- **`BorrowDecode<'de, Context>`** (`src/de.rs`) - Deserialization for borrowed types (`&str`, `&[u8]`).
