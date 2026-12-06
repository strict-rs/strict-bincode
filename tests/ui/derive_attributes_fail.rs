#[derive(bincode::Encode)]
#[bincode(crate = 42)]
struct NonStringCratePath;

#[derive(bincode::Encode)]
#[bincode(encode_bound = "T: Copy")]
struct UnknownContainerOption<T>(core::marker::PhantomData<T>);

#[derive(bincode::Decode)]
#[bincode(decode_bounds = "[")]
struct InvalidBoundTokens<T>(core::marker::PhantomData<T>);

#[derive(bincode::Encode)]
struct UnknownFieldFlag {
  #[bincode(serde)]
  sequence: u8,
}

#[derive(bincode::Encode)]
struct FieldFlagWithAssignment {
  #[bincode(with_serde = "true")]
  sequence: u8,
}

#[derive(bincode::Encode)]
#[bincode(with_serde)]
struct FieldFlagOnContainer;

#[derive(bincode::Encode)]
#[bincode(crate = "::bincode" bounds = "T: Copy")]
struct MissingOptionSeparator<T>(core::marker::PhantomData<T>);

fn main() {}
