use virtue::prelude::*;

use super::attribute::FieldAttributes;
use super::codec::encode_field;
use crate::Codec;

/// Emit serialization of struct fields in declaration order.
#[allow(
  clippy::single_call_fn,
  reason = "keeps struct field accesses and their ordering at the struct code-generation boundary"
)]
pub(in crate::generation) fn encode(crate_name: &str, members: Option<&Fields>, stream: &mut StreamBuilder) -> Result<()> {
  if let Some(fields) = members {
    for field in fields.names() {
      let attributes = field.attributes().get_attribute::<FieldAttributes>()?.unwrap_or_default();
      encode_field(crate_name, &attributes, stream, |argument| argument.push_parsed(format!("&self.{field}")).map(drop))?;
    }
  }
  stream.push_parsed("core::result::Result::Ok(())").map(drop)
}

/// Generate a struct initializer using the selected field decode mode.
#[allow(
  clippy::single_call_fn,
  reason = "owns the struct constructor shared by generated owned and borrowed implementations"
)]
pub(in crate::generation) fn decode(
  codec: Codec,
  crate_name: &str,
  context: &str,
  fields: Option<&Fields>,
  stream: &mut StreamBuilder,
) -> Result<()> {
  stream
    .push_parsed("core::result::Result::Ok")?
    .group(Delimiter::Parenthesis, |result| {
      result
        .ident_str("Self")
        .group(Delimiter::Brace, |body| codec.decode_fields(crate_name, context, fields, body))
        .map(drop)
    })
    .map(drop)
}
