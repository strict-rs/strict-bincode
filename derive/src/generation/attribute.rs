use virtue::prelude::*;
use virtue::utils::ParsedAttribute;
use virtue::utils::parse_tagged_attribute;

/// One text option and its original span.
pub(in crate::generation) struct TextOption {
  /// Text inside the attribute's quotes.
  pub(in crate::generation) text:    String,
  /// Original token used for diagnostic spans.
  pub(in crate::generation) literal: Literal,
}

/// Container options that apply to generated trait implementations.
pub(in crate::generation) struct ContainerAttributes {
  /// Path to the Bincode crate used in generated code.
  pub(in crate::generation) crate_name:           String,
  /// Shared replacement for inferred trait bounds.
  pub(in crate::generation) bounds:               Option<TextOption>,
  /// Override for owned decoding bounds.
  pub(in crate::generation) decode_bounds:        Option<TextOption>,
  /// Decoder context type name when the caller selects one.
  pub(in crate::generation) decode_context:       Option<TextOption>,
  /// Override for borrowing decode bounds.
  pub(in crate::generation) borrow_decode_bounds: Option<TextOption>,
  /// Override for encoding bounds.
  pub(in crate::generation) encode_bounds:        Option<TextOption>,
}

impl Default for ContainerAttributes {
  fn default() -> Self {
    Self {
      crate_name:           "::bincode".to_owned(),
      bounds:               None,
      decode_bounds:        None,
      decode_context:       None,
      borrow_decode_bounds: None,
      encode_bounds:        None,
    }
  }
}

/// Run the shared tagged-attribute grammar, then interpret each typed entry.
fn parse_attributes<A: Default>(group: &Group, mut apply: impl FnMut(&mut A, ParsedAttribute) -> Result<()>) -> Result<Option<A>> {
  let Some(attributes) = parse_tagged_attribute(group, "bincode")? else {
    return Ok(None);
  };
  let mut parsed = A::default();
  for attribute in attributes {
    apply(&mut parsed, attribute)?;
  }
  Ok(Some(parsed))
}

/// Keep the literal span so diagnostics for a bound point to the supplied attribute.
fn quoted_text(literal: Literal) -> Result<TextOption> {
  let spelling = literal.to_string();
  let content = string_literal_contents(&spelling).ok_or_else(|| Error::custom_at("Should be a literal str", literal.span()))?;
  Ok(TextOption {
    text: content.to_owned(),
    literal,
  })
}

/// Read the quoted spelling accepted by text-valued derive options.
#[allow(
  clippy::single_call_fn,
  reason = "owns literal spelling validation independently from the compiler's diagnostic span"
)]
fn string_literal_contents(spelling: &str) -> Option<&str> {
  spelling.strip_prefix('"').and_then(|content| content.strip_suffix('"'))
}

impl FromAttribute for ContainerAttributes {
  fn parse(group: &Group) -> Result<Option<Self>> {
    parse_attributes(group, |parsed: &mut Self, attribute| {
      let (key, literal) = match attribute {
        ParsedAttribute::Property(key, literal) => (key, literal),
        ParsedAttribute::Tag(key) => return Err(Error::custom_at("Unknown field attribute", key.span())),
        _ => return Ok(()),
      };
      let option = match key.to_string().as_str() {
        "crate" => {
          parsed.crate_name = quoted_text(literal)?.text;
          return Ok(());
        }
        "bounds" => &mut parsed.bounds,
        "decode_bounds" => &mut parsed.decode_bounds,
        "decode_context" => &mut parsed.decode_context,
        "encode_bounds" => &mut parsed.encode_bounds,
        "borrow_decode_bounds" => &mut parsed.borrow_decode_bounds,
        _ => return Err(Error::custom_at("Unknown field attribute", key.span())),
      };
      *option = Some(quoted_text(literal)?);
      Ok(())
    })
  }
}

#[derive(Default)]
/// Field options that select the codec to generate.
pub(in crate::generation) struct FieldAttributes {
  /// Route this field through the Serde compatibility wrapper.
  pub(in crate::generation) with_serde: bool,
}

impl FromAttribute for FieldAttributes {
  fn parse(group: &Group) -> Result<Option<Self>> {
    parse_attributes(group, |parsed: &mut Self, attribute| {
      match attribute {
        ParsedAttribute::Tag(key) => {
          serde_field_tag(&key.to_string()).ok_or_else(|| Error::custom_at("Unknown field attribute", key.span()))?;
          parsed.with_serde = true;
        }
        ParsedAttribute::Property(key, _) => {
          return Err(Error::custom_at("Unknown field attribute", key.span()));
        }
        _ => {}
      }
      Ok(())
    })
  }
}

/// Recognize the bare directive that selects the Serde codec for a field.
#[allow(
  clippy::single_call_fn,
  reason = "owns the recognized field keyword independently from token interpretation"
)]
fn serde_field_tag(name: &str) -> Option<()> {
  (name == "with_serde").then_some(())
}

/// Check attribute grammar separately from the compiler's diagnostic spans.
#[cfg(test)]
mod tests {
  use strict_test_support::ComparisonFailure;
  use strict_test_support::ensure_eq;

  use super::serde_field_tag;
  use super::string_literal_contents;

  type LiteralComparison = ComparisonFailure<[Option<&'static str>; 5], [Option<&'static str>; 5]>;
  type DirectiveComparison = ComparisonFailure<[Option<()>; 4], [Option<()>; 4]>;

  #[test]
  fn text_options_accept_only_complete_quoted_literals() -> Result<(), Box<LiteralComparison>> {
    ensure_eq(
      [r#""::bincode""#, r#""""#, "42", "\"unterminated", "b\"bytes\""].map(string_literal_contents),
      [Some("::bincode"), Some(""), None, None, None],
      "crate and bound options accept complete string literals",
    )
    .map(drop)
    .map_err(Box::new)
  }

  #[test]
  fn the_serde_field_directive_uses_its_exact_spelling() -> Result<(), DirectiveComparison> {
    ensure_eq(
      ["with_serde", "serde", "WITH_SERDE", "decode_bounds"].map(serde_field_tag),
      [Some(()), None, None, None],
      "field directives accept the Serde selector and reject other keys",
    )
    .map(drop)
  }
}
