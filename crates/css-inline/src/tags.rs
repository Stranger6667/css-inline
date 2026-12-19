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
/// Set it with [`InlineOptions::leftover_css`](crate::InlineOptions::leftover_css).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LeftoverCss {
    /// Nothing.
    None,
    /// At-rules, such as `@media` or `@font-face`.
    AtRules,
    /// At-rules and the rules that cannot be inlined, such as `a:hover`.
    NonInlinable,
    /// At-rules and every rule that was not inlined, including rules that match no element.
    All,
}

/// Error for a [`LeftoverCss`] name that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseLeftoverCssError(String);

impl fmt::Display for ParseLeftoverCssError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown leftover CSS `{}`, expected one of: none, at_rules, non_inlinable, all",
            self.0
        )
    }
}

impl std::error::Error for ParseLeftoverCssError {}

impl FromStr for LeftoverCss {
    type Err = ParseLeftoverCssError;

    /// Parse a name, such as `at_rules`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "none" => Ok(LeftoverCss::None),
            "at_rules" => Ok(LeftoverCss::AtRules),
            "non_inlinable" => Ok(LeftoverCss::NonInlinable),
            "all" => Ok(LeftoverCss::All),
            _ => Err(ParseLeftoverCssError(name.to_string())),
        }
    }
}
