use virtue::prelude::*;

use super::attribute::FieldAttributes;
use super::codec::encode_field;
use crate::Codec;

/// Prefix for generated identifiers bound to tuple-variant fields.
const TUPLE_FIELD_PREFIX: &str = "field_";

/// Generate a match whose arms encode each variant's discriminant and fields.
#[allow(
  clippy::single_call_fn,
  reason = "owns enum-specific encode dispatch without nesting it in the shared trait generator"
)]
pub(in crate::generation) fn encode(crate_name: &str, variants: &[EnumVariant], stream: &mut StreamBuilder) -> Result<()> {
  if variants.is_empty() {
    return stream.push_parsed("match *self {}").map(drop);
  }
  stream
    .push_parsed("match self")?
    .group(Delimiter::Brace, |arms| {
      for (index, variant) in variants.iter().enumerate() {
        encode_variant(crate_name, index, variant, arms)?;
      }
      Ok(())
    })
    .map(drop)
}

/// Bind a variant's fields, then write the ordinal followed by the fields.
#[allow(
  clippy::single_call_fn,
  reason = "owns a complete enum arm including the pattern bindings and their ordered wire payload"
)]
fn encode_variant(crate_name: &str, index: usize, variant: &EnumVariant, arm: &mut StreamBuilder) -> Result<()> {
  push_variant_path(variant, arm);
  if let Some(fields) = variant.fields.as_ref() {
    arm
      .group(fields.delimiter(), |pattern| {
        for field in fields.names() {
          let _emitted = pattern.push(field.to_token_tree_with_prefix(TUPLE_FIELD_PREFIX)).punct(',');
        }
        Ok(())
      })
      .map(drop)?;
  }
  let _emitted = arm
    .puncts("=>")
    .group(Delimiter::Brace, |body| {
      body
        .push_parsed(format!("<u32 as {crate_name}::Encode>::encode(&{index}u32, encoder)?;"))
        .map(drop)?;
      encode_variant_fields(crate_name, variant.fields.as_ref(), body)?;
      body.push_parsed("core::result::Result::Ok(())").map(drop)
    })?
    .punct(',');
  Ok(())
}

/// Serialize directly from the bindings already established by the arm pattern.
#[allow(
  clippy::single_call_fn,
  reason = "preserves the pattern binding's macro hygiene at each field's codec invocation"
)]
fn encode_variant_fields(crate_name: &str, members: Option<&Fields>, stream: &mut StreamBuilder) -> Result<()> {
  let Some(fields) = members else { return Ok(()) };
  for field in fields.names() {
    let attributes = field.attributes().get_attribute::<FieldAttributes>()?.unwrap_or_default();
    encode_field(crate_name, &attributes, stream, |argument| {
      let _emitted = argument.push(field.to_token_tree_with_prefix(TUPLE_FIELD_PREFIX));
      Ok(())
    })?;
  }
  Ok(())
}

/// Generate discriminant dispatch and the appropriate enum decode error.
#[allow(
  clippy::single_call_fn,
  reason = "owns the enum decode wire contract shared by borrowed and owned trait generation"
)]
pub(in crate::generation) fn decode(
  codec: Codec,
  crate_name: &str,
  context: &str,
  name: &str,
  variants: &[EnumVariant],
  stream: &mut StreamBuilder,
) -> Result<()> {
  if variants.is_empty() {
    return stream
      .push_parsed(format!(
        "core::result::Result::Err({crate_name}::error::DecodeError::EmptyEnum {{ type_name: core::any::type_name::<Self>() }})"
      ))
      .map(drop);
  }
  stream
    .push_parsed(format!("let variant_index = <u32 as {crate_name}::Decode::<__D::Context>>::decode(decoder)?; match variant_index"))?
    .group(Delimiter::Brace, |arms| {
      for (index, variant) in variants.iter().enumerate() {
        let _emitted = arms
          .push_parsed(format!("{index}u32 => core::result::Result::Ok"))?
          .group(Delimiter::Parenthesis, |result| {
            push_variant_path(variant, result);
            result
              .group(Delimiter::Brace, |body| codec.decode_fields(crate_name, context, variant.fields.as_ref(), body))
              .map(drop)
          })?
          .punct(',');
      }
      invalid_variant(crate_name, name, variants, arms)
    })
    .map(drop)
}

/// Emit `Self::Variant` for either a pattern or a constructor.
fn push_variant_path(variant: &EnumVariant, stream: &mut StreamBuilder) {
  let _emitted = stream.ident_str("Self").puncts("::").ident(variant.name.clone());
}

/// Emit the same allowed wire ordinals in both owned and borrowing decode errors.
#[allow(
  clippy::single_call_fn,
  reason = "constructs the shared typed diagnostics for out-of-range variant indices"
)]
fn invalid_variant(crate_name: &str, name: &str, variants: &[EnumVariant], arm: &mut StreamBuilder) -> Result<()> {
  let allowed_type = format!("{crate_name}::error::AllowedEnumVariants");
  let allowed = if variants.iter().any(|variant| variant.value.is_some()) {
    let indices = (0..variants.len())
      .map(|index| index.to_string())
      .collect::<Vec<_>>()
      .join(", ");
    format!("&{allowed_type}::Allowed(&[{indices}])")
  } else {
    let max = variants.len().saturating_sub(1);
    format!("&{allowed_type}::Range {{ min: 0, max: {max} }}")
  };
  arm
    .push_parsed("variant => core::result::Result::Err")?
    .group(Delimiter::Parenthesis, |result| {
      result
        .push_parsed(format!("{crate_name}::error::DecodeError::UnexpectedVariant"))?
        .group(Delimiter::Brace, |body| {
          body
            .push_parsed("found: variant, type_name:")?
            .lit_str(name)
            .push_parsed(format!(", allowed: {allowed}"))
            .map(drop)
        })
        .map(drop)
    })
    .map(drop)
}
