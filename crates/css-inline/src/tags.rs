//! What happens to `<style>` and `<link rel="stylesheet">` tags and their CSS.
use std::{fmt, str::FromStr};

/// What happens to `<style>` or `<link rel="stylesheet">` tags and the CSS they bring.
///
/// Set it with [`InlineOptions::style_tags`](crate::InlineOptions::style_tags) and
/// [`InlineOptions::link_tags`](crate::InlineOptions::link_tags).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TagHandling {
    /// Do not inline their CSS and keep the tags as written.
    Keep,
    /// Do not inline their CSS and remove the tags.
    Remove,
    /// Inline their CSS and remove the tags.
    Inline,
    /// Inline their CSS and keep the tags as written.
    InlineKeep,
    /// Inline their CSS and keep only the rules that cannot be inlined, such as `:hover` or
    /// `@media`. A `<link>` tag is replaced by a `<style>` tag with those rules.
    InlineKeepUninlined,
}

impl TagHandling {
    pub(crate) fn inlines(self) -> bool {
        matches!(
            self,
            TagHandling::Inline | TagHandling::InlineKeep | TagHandling::InlineKeepUninlined
        )
    }

    pub(crate) fn keeps_tags(self) -> bool {
        matches!(self, TagHandling::Keep | TagHandling::InlineKeep)
    }
}

/// Error for a [`TagHandling`] name that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseTagHandlingError(String);

impl fmt::Display for ParseTagHandlingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown tag handling `{}`, expected one of: keep, remove, inline, inline_keep, inline_keep_uninlined",
            self.0
        )
    }
}

impl std::error::Error for ParseTagHandlingError {}

impl FromStr for TagHandling {
    type Err = ParseTagHandlingError;

    /// Parse a name, such as `inline_keep_uninlined`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "keep" => Ok(TagHandling::Keep),
            "remove" => Ok(TagHandling::Remove),
            "inline" => Ok(TagHandling::Inline),
            "inline_keep" => Ok(TagHandling::InlineKeep),
            "inline_keep_uninlined" => Ok(TagHandling::InlineKeepUninlined),
            _ => Err(ParseTagHandlingError(name.to_string())),
        }
    }
}

/// Which CSS that was not inlined stays in the output.
///
/// A rule matches no element when its selector, without dynamic pseudo-classes and
/// pseudo-elements such as `:hover`, selects nothing in the document. Selectors that cannot be
/// checked this way are kept.
///
/// Set it with [`InlineOptions::keep_uninlined_css`](crate::InlineOptions::keep_uninlined_css).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeepUninlinedCss {
    /// Nothing.
    None,
    /// At-rules, such as `@media` or `@font-face`, as written.
    AtRules,
    /// At-rules without the rules inside them that match no element.
    UsedAtRules,
    /// At-rules and every rule that was not inlined, such as `a:hover` or rules that match no
    /// element.
    All,
    /// At-rules and every rule that was not inlined, without rules that match no element.
    Used,
}

/// Error for a [`KeepUninlinedCss`] name that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseKeepUninlinedCssError(String);

impl fmt::Display for ParseKeepUninlinedCssError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown keep_uninlined_css value `{}`, expected one of: none, at_rules, used_at_rules, all, used",
            self.0
        )
    }
}

impl std::error::Error for ParseKeepUninlinedCssError {}

impl FromStr for KeepUninlinedCss {
    type Err = ParseKeepUninlinedCssError;

    /// Parse a name, such as `used_at_rules`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "none" => Ok(KeepUninlinedCss::None),
            "at_rules" => Ok(KeepUninlinedCss::AtRules),
            "used_at_rules" => Ok(KeepUninlinedCss::UsedAtRules),
            "all" => Ok(KeepUninlinedCss::All),
            "used" => Ok(KeepUninlinedCss::Used),
            _ => Err(ParseKeepUninlinedCssError(name.to_string())),
        }
    }
}
