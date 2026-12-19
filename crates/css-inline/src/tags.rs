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
    /// Inline their CSS and remove the tags. A `<style>` tag stays with the CSS kept by
    /// [`InlineOptions::keep_uninlined_css`](crate::InlineOptions::keep_uninlined_css).
    Inline,
}

impl TagHandling {
    pub(crate) fn name(self) -> &'static str {
        match self {
            TagHandling::Keep => "keep",
            TagHandling::Remove => "remove",
            TagHandling::Inline => "inline",
        }
    }
}

impl fmt::Display for TagHandling {
    /// The name, such as `inline`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Error for a [`TagHandling`] name that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseTagHandlingError(String);

impl fmt::Display for ParseTagHandlingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown tag handling `{}`, expected one of: keep, remove, inline",
            self.0
        )
    }
}

impl std::error::Error for ParseTagHandlingError {}

impl FromStr for TagHandling {
    type Err = ParseTagHandlingError;

    /// Parse a name, such as `inline`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "keep" => Ok(TagHandling::Keep),
            "remove" => Ok(TagHandling::Remove),
            "inline" => Ok(TagHandling::Inline),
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

impl KeepUninlinedCss {
    pub(crate) fn name(self) -> &'static str {
        match self {
            KeepUninlinedCss::None => "none",
            KeepUninlinedCss::AtRules => "at_rules",
            KeepUninlinedCss::UsedAtRules => "used_at_rules",
            KeepUninlinedCss::All => "all",
            KeepUninlinedCss::Used => "used",
        }
    }
}

impl fmt::Display for KeepUninlinedCss {
    /// The name, such as `used_at_rules`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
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
