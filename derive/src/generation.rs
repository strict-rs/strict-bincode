/// Parsing and interpretation of `#[bincode(...)]` options.
mod attribute;
/// Shared trait, bound, and field code generation.
mod codec;
/// Enum patterns and discriminants in generated codecs.
mod derive_enum;
/// Struct field generation for generated codecs.
mod derive_struct;
