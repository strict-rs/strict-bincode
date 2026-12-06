use virtue::prelude::*;

use super::attribute::ContainerAttributes;
use super::attribute::FieldAttributes;
use super::attribute::TextOption;
use super::derive_enum;
use super::derive_struct;
use crate::Codec;

impl Codec {
  /// Parse the input once and emit every trait selected by the derive entry point.
  pub(crate) fn derive(self, input: TokenStream) -> Result<TokenStream> {
    let parse = Parse::new(input)?;
    let (mut generator, raw_attributes, body) = parse.into_generator();
    let attributes = raw_attributes.get_attribute::<ContainerAttributes>()?.unwrap_or_default();
    self.generate(&mut generator, &attributes, &body)?;
    if self == Self::Decode {
      Self::BorrowDecode.generate(&mut generator, &attributes, &body)?;
    }
    let _exported = generator.export_to_file("bincode", self.trait_name());
    generator.finish()
  }

  /// Name used for trait paths and generated output files.
  pub(in crate::generation) const fn trait_name(self) -> &'static str {
    match self {
      Self::Encode => "Encode",
      Self::Decode => "Decode",
      Self::BorrowDecode => "BorrowDecode",
    }
  }

  /// Method implemented by this codec's native trait.
  const fn method(self) -> &'static str {
    match self {
      Self::Encode => "encode",
      Self::Decode => "decode",
      Self::BorrowDecode => "borrow_decode",
    }
  }

  /// Choose trait-specific bounds before falling back to shared bounds.
  fn bounds(self, attributes: &ContainerAttributes) -> Option<&TextOption> {
    let specific = match self {
      Self::Encode => &attributes.encode_bounds,
      Self::Decode => &attributes.decode_bounds,
      Self::BorrowDecode => &attributes.borrow_decode_bounds,
    };
    specific.as_ref().or(attributes.bounds.as_ref())
  }

  /// Emit a trait implementation with one shared custom-bound and lifetime policy.
  pub(in crate::generation) fn generate(self, generator: &mut Generator, attributes: &ContainerAttributes, shape: &Body) -> Result<()> {
    let crate_name = attributes.crate_name.as_str();
    let definition = format!("{crate_name}::{}", self.trait_name());
    let type_name = generator.target_name().to_string();
    let context = attributes
      .decode_context
      .as_ref()
      .map_or("__Context", |option| option.text.as_str());
    let mut implementation = match self {
      Self::Encode => generator.impl_for(definition.clone()),
      Self::Decode => generator.impl_for(definition.clone()).with_trait_generics([context]),
      Self::BorrowDecode => generator
        .impl_for_with_lifetimes(definition.clone(), ["__de"])
        .with_trait_generics([context]),
    };
    if self != Self::Encode && attributes.decode_context.is_none() {
      implementation = implementation.with_impl_generics(["__Context"]);
    }
    implementation
      .modify_generic_constraints(|generics, constraints| {
        if let Some(bounds) = self.bounds(attributes) {
          constraints.clear();
          return constraints
            .push_parsed_constraint(&bounds.text)
            .map_err(|error| error.with_span(bounds.literal.span()))
            .map(drop);
        }
        let bound = match self {
          Self::Encode => definition,
          Self::Decode => format!("{definition}<{context}>"),
          Self::BorrowDecode => format!("{definition}<'__de, {context}>"),
        };
        for parameter in generics.iter_generics() {
          constraints.push_constraint(parameter, bound.clone())?;
        }
        if self != Self::BorrowDecode {
          return Ok(());
        }
        for lifetime in generics.iter_lifetimes() {
          constraints.push_parsed_constraint(format!("'__de: '{}", lifetime.ident))?;
        }
        Ok(())
      })
      .map(drop)?;

    let method = implementation.generate_fn(self.method());
    match self {
      Self::Encode => method
        .with_generic_deps("__E", [format!("{crate_name}::enc::Encoder")])
        .with_self_arg(FnSelfArg::RefSelf)
        .with_arg("encoder", "&mut __E")
        .with_return_type(format!("core::result::Result<(), {crate_name}::error::EncodeError>"))
        .body(|stream| match *shape {
          Body::Struct(ref body) => derive_struct::encode(crate_name, body.fields.as_ref(), stream),
          Body::Enum(ref body) => derive_enum::encode(crate_name, &body.variants, stream),
        }),
      Self::Decode | Self::BorrowDecode => {
        let decoder = if self == Self::BorrowDecode {
          format!("{crate_name}::de::BorrowDecoder<'__de, Context = {context}>")
        } else {
          format!("{crate_name}::de::Decoder<Context = {context}>")
        };
        method
          .with_generic_deps("__D", [decoder])
          .with_arg("decoder", "&mut __D")
          .with_return_type(format!("core::result::Result<Self, {crate_name}::error::DecodeError>"))
          .body(|stream| match *shape {
            Body::Struct(ref body) => derive_struct::decode(self, crate_name, context, body.fields.as_ref(), stream),
            Body::Enum(ref body) => derive_enum::decode(self, crate_name, context, &type_name, &body.variants, stream),
          })
      }
    }
    .map(drop)
  }

  /// Emit field initializers in source order for either a struct or an enum variant.
  pub(in crate::generation) fn decode_fields(
    self,
    crate_name: &str,
    context: &str,
    members: Option<&Fields>,
    stream: &mut StreamBuilder,
  ) -> Result<()> {
    let Some(fields) = members else { return Ok(()) };
    let trait_path = match self {
      Self::Encode | Self::Decode => format!("{crate_name}::Decode::<{context}>"),
      Self::BorrowDecode => format!("{crate_name}::BorrowDecode::<'_, {context}>"),
    };
    let compat = if self == Self::BorrowDecode {
      "BorrowCompat"
    } else {
      "Compat"
    };
    let method = self.method();
    for field in fields.names() {
      let attributes = field.attributes().get_attribute::<FieldAttributes>()?.unwrap_or_default();
      let expression = if attributes.with_serde {
        format!("<{crate_name}::serde::{compat}<_> as {trait_path}>::{method}(decoder)?.0")
      } else {
        format!("{trait_path}::{method}(decoder)?")
      };
      stream.push_parsed(format!("{field}: {expression},")).map(drop)?;
    }
    Ok(())
  }
}

/// Emit one field's serialization with its native or Serde codec.
pub(in crate::generation) fn encode_field(
  crate_name: &str,
  attributes: &FieldAttributes,
  stream: &mut StreamBuilder,
  push_accessor: impl FnOnce(&mut StreamBuilder) -> Result<()>,
) -> Result<()> {
  let _emitted = stream
    .push_parsed(format!("{crate_name}::Encode::encode"))?
    .group(Delimiter::Parenthesis, |arguments| {
      if attributes.with_serde {
        arguments
          .push_parsed(format!("&{crate_name}::serde::Compat"))?
          .group(Delimiter::Parenthesis, push_accessor)
          .map(drop)?;
      } else {
        push_accessor(arguments)?;
      }
      arguments.push_parsed(", encoder").map(drop)
    })?
    .puncts("?;");
  Ok(())
}
