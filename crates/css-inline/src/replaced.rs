//! Replaced options resolved to `style_tags`, `link_tags` and `keep_uninlined_css`.
use crate::{InlineOptions, KeepUninlinedCss, TagHandling};

/// What the replaced options and the options that replace them resolve to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Resolved {
    pub(crate) style_tags: TagHandling,
    pub(crate) link_tags: TagHandling,
    pub(crate) keep_uninlined_css: KeepUninlinedCss,
}

#[derive(Debug, Clone, Copy)]
enum Replaced {
    InlineStyleTags,
    KeepStyleTags,
    RemoveInlinedSelectors,
    KeepAtRules,
    LoadRemoteStylesheets,
    KeepLinkTags,
    RemoveUnusedAtRules,
}

impl Replaced {
    const ALL: [Replaced; 7] = [
        Replaced::InlineStyleTags,
        Replaced::KeepStyleTags,
        Replaced::RemoveInlinedSelectors,
        Replaced::KeepAtRules,
        Replaced::LoadRemoteStylesheets,
        Replaced::KeepLinkTags,
        Replaced::RemoveUnusedAtRules,
    ];

    fn name(self) -> &'static str {
        match self {
            Replaced::InlineStyleTags => "inline_style_tags",
            Replaced::KeepStyleTags => "keep_style_tags",
            Replaced::RemoveInlinedSelectors => "remove_inlined_selectors",
            Replaced::KeepAtRules => "keep_at_rules",
            Replaced::LoadRemoteStylesheets => "load_remote_stylesheets",
            Replaced::KeepLinkTags => "keep_link_tags",
            Replaced::RemoveUnusedAtRules => "remove_unused_at_rules",
        }
    }

    fn value(self, options: &InlineOptions<'_>) -> Option<bool> {
        match self {
            Replaced::InlineStyleTags => options.inline_style_tags,
            Replaced::KeepStyleTags => options.keep_style_tags,
            Replaced::RemoveInlinedSelectors => options.remove_inlined_selectors,
            Replaced::KeepAtRules => options.keep_at_rules,
            Replaced::LoadRemoteStylesheets => options.load_remote_stylesheets,
            Replaced::KeepLinkTags => options.keep_link_tags,
            Replaced::RemoveUnusedAtRules => options.remove_unused_at_rules,
        }
    }
}

const KEEP: u8 = 1;
const REMOVE: u8 = 2;
const INLINE: u8 = 4;
const ANY_TAG: u8 = KEEP | REMOVE | INLINE;
const NONE: u8 = 1;
const AT_RULES: u8 = 2;
const USED_AT_RULES: u8 = 4;
const ALL: u8 = 8;
const USED: u8 = 16;
const ANY_KEPT: u8 = NONE | AT_RULES | USED_AT_RULES | ALL | USED;

fn tag_bit(handling: TagHandling) -> u8 {
    match handling {
        TagHandling::Keep => KEEP,
        TagHandling::Remove => REMOVE,
        TagHandling::Inline => INLINE,
    }
}

fn kept_bit(kept: KeepUninlinedCss) -> u8 {
    match kept {
        KeepUninlinedCss::None => NONE,
        KeepUninlinedCss::AtRules => AT_RULES,
        KeepUninlinedCss::UsedAtRules => USED_AT_RULES,
        KeepUninlinedCss::All => ALL,
        KeepUninlinedCss::Used => USED,
    }
}

/// Values of the new options that one replaced option allows.
#[derive(Debug, Clone, Copy)]
struct Allowed {
    style_tags: u8,
    link_tags: u8,
    keep_uninlined_css: u8,
}

impl Allowed {
    fn style_tags(style_tags: u8) -> Self {
        Allowed {
            style_tags,
            link_tags: ANY_TAG,
            keep_uninlined_css: ANY_KEPT,
        }
    }

    fn link_tags(link_tags: u8) -> Self {
        Allowed {
            style_tags: ANY_TAG,
            link_tags,
            keep_uninlined_css: ANY_KEPT,
        }
    }

    fn keep_uninlined_css(keep_uninlined_css: u8) -> Self {
        Allowed {
            style_tags: ANY_TAG,
            link_tags: ANY_TAG,
            keep_uninlined_css,
        }
    }
}

fn allowed(option: Replaced, value: bool, options: &InlineOptions<'_>) -> Allowed {
    let inlines_style_tags = options.inline_style_tags != Some(false);
    // `keep_style_tags` with inlining keeps every rule that was not inlined.
    let keeps_whole_style_tags = options.keep_style_tags == Some(true) && inlines_style_tags;
    let keeps_rules = if keeps_whole_style_tags {
        ALL | USED
    } else {
        0
    };
    match (option, value) {
        (Replaced::InlineStyleTags, true) => Allowed::style_tags(INLINE),
        (Replaced::InlineStyleTags, false) => Allowed::style_tags(KEEP | REMOVE),
        (Replaced::KeepStyleTags, true) => Allowed {
            style_tags: KEEP | INLINE,
            link_tags: ANY_TAG,
            keep_uninlined_css: if keeps_whole_style_tags {
                ALL | USED
            } else {
                ANY_KEPT
            },
        },
        (Replaced::KeepStyleTags, false) => Allowed::style_tags(INLINE | REMOVE),
        (Replaced::RemoveInlinedSelectors, true) => {
            if inlines_style_tags {
                Allowed {
                    style_tags: INLINE,
                    link_tags: ANY_TAG,
                    keep_uninlined_css: ALL | USED,
                }
            } else {
                Allowed::style_tags(ANY_TAG)
            }
        }
        (Replaced::RemoveInlinedSelectors, false) => {
            Allowed::keep_uninlined_css(NONE | AT_RULES | USED_AT_RULES | keeps_rules)
        }
        (Replaced::KeepAtRules, true) => {
            Allowed::keep_uninlined_css(AT_RULES | USED_AT_RULES | ALL | USED)
        }
        (Replaced::KeepAtRules, false) => {
            let keeps_rules = if options.remove_inlined_selectors == Some(true) {
                ALL | USED
            } else {
                keeps_rules
            };
            Allowed::keep_uninlined_css(NONE | keeps_rules)
        }
        (Replaced::LoadRemoteStylesheets, true) => Allowed::link_tags(INLINE),
        (Replaced::LoadRemoteStylesheets, false) => Allowed::link_tags(KEEP | REMOVE),
        (Replaced::KeepLinkTags, true) => Allowed::link_tags(KEEP),
        (Replaced::KeepLinkTags, false) => Allowed::link_tags(INLINE | REMOVE),
        (Replaced::RemoveUnusedAtRules, true) => {
            Allowed::keep_uninlined_css(NONE | USED_AT_RULES | USED)
        }
        (Replaced::RemoveUnusedAtRules, false) => {
            Allowed::keep_uninlined_css(NONE | AT_RULES | ALL)
        }
    }
}

fn conflict(option: Replaced, value: bool, new_option: &str, new_value: &str) -> String {
    let name = option.name();
    format!("`{name}={value}` conflicts with `{new_option}=\"{new_value}\"`; remove `{name}`")
}

/// The `style_tags`, `link_tags` and `keep_uninlined_css` values that give the result of the
/// deprecated options set in [`InlineOptions`], from [`InlineOptions::replacement`]. Options among
/// these three that are set keep their values.
// Public for the bindings.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Replacement {
    /// What happens to `<style>` tags.
    pub style_tags: TagHandling,
    /// What happens to `<link rel="stylesheet">` tags. `None` for `keep_link_tags(true)` without
    /// `load_remote_stylesheets(false)`, which loads the stylesheet and keeps the tag: choose
    /// [`TagHandling::Inline`] to load it and remove the tag, or [`TagHandling::Keep`] to keep the
    /// tag without loading it.
    pub link_tags: Option<TagHandling>,
    /// Which CSS that was not inlined stays in the output.
    pub keep_uninlined_css: KeepUninlinedCss,
    /// `inline_style_tags(false)` with `keep_at_rules(true)` and without `keep_style_tags(true)`
    /// keeps the at-rules of `<style>` tags without inlining their other rules, which no
    /// replacement does: these at-rules are removed. [`TagHandling::Inline`] keeps them and
    /// inlines the other rules.
    pub style_at_rules_without_inlining: bool,
}

/// The values the replaced options give where the new options are not set.
pub(crate) fn replacement(options: &InlineOptions<'_>) -> Replacement {
    let inline_style_tags = options.inline_style_tags.unwrap_or(true);
    let keep_style_tags = options.keep_style_tags.unwrap_or(false);
    let remove_inlined_selectors = options.remove_inlined_selectors.unwrap_or(false);
    let keep_at_rules = options.keep_at_rules.unwrap_or(false);
    let load_remote_stylesheets = options.load_remote_stylesheets.unwrap_or(true);
    let keep_link_tags = options.keep_link_tags.unwrap_or(false);
    let remove_unused_at_rules = options.remove_unused_at_rules.unwrap_or(false);
    let style_tags = match (inline_style_tags, keep_style_tags) {
        (true, _) => TagHandling::Inline,
        (false, true) => TagHandling::Keep,
        (false, false) => TagHandling::Remove,
    };
    let link_tags = match (load_remote_stylesheets, keep_link_tags) {
        (true, false) => Some(TagHandling::Inline),
        (false, true) => Some(TagHandling::Keep),
        (false, false) => Some(TagHandling::Remove),
        // Either value drops loading or the tag; the caller chooses.
        (true, true) => None,
    };
    let keep_uninlined_css = if inline_style_tags && (remove_inlined_selectors || keep_style_tags) {
        if remove_unused_at_rules {
            KeepUninlinedCss::Used
        } else {
            KeepUninlinedCss::All
        }
    } else if keep_at_rules {
        if remove_unused_at_rules {
            KeepUninlinedCss::UsedAtRules
        } else {
            KeepUninlinedCss::AtRules
        }
    } else {
        KeepUninlinedCss::None
    };
    Replacement {
        style_tags: options.style_tags.unwrap_or(style_tags),
        link_tags: options.link_tags.or(link_tags),
        keep_uninlined_css: options.keep_uninlined_css.unwrap_or(keep_uninlined_css),
        style_at_rules_without_inlining: !inline_style_tags && !keep_style_tags && keep_at_rules,
    }
}

/// The values the replaced options give where the new options are not set; an error when
/// `link_tags` has no value.
fn from_replaced(options: &InlineOptions<'_>) -> Result<Resolved, String> {
    let replacement = replacement(options);
    let link_tags = replacement.link_tags.ok_or_else(|| {
        "`keep_link_tags=true` without `load_remote_stylesheets=false` needs `link_tags`: \"inline\" loads the stylesheet and removes the `<link>`, \"keep\" keeps the `<link>` without loading it".to_string()
    })?;
    Ok(Resolved {
        style_tags: replacement.style_tags,
        link_tags,
        keep_uninlined_css: replacement.keep_uninlined_css,
    })
}

/// Resolve the replaced options once one of `style_tags`, `link_tags` or `keep_uninlined_css`
/// is set; `None` when none is.
pub(crate) fn resolve(options: &InlineOptions<'_>) -> Result<Option<Resolved>, String> {
    if options.style_tags.is_none()
        && options.link_tags.is_none()
        && options.keep_uninlined_css.is_none()
    {
        return Ok(None);
    }
    let passed = Replaced::ALL
        .into_iter()
        .filter_map(|option| option.value(options).map(|value| (option, value)));
    for (option, value) in passed.clone() {
        if let Some(style_tags) = options.style_tags {
            if allowed(option, value, options).style_tags & tag_bit(style_tags) == 0 {
                return Err(conflict(option, value, "style_tags", style_tags.name()));
            }
        }
    }
    for (option, value) in passed.clone() {
        if let Some(link_tags) = options.link_tags {
            if allowed(option, value, options).link_tags & tag_bit(link_tags) == 0 {
                return Err(conflict(option, value, "link_tags", link_tags.name()));
            }
        }
    }
    for (option, value) in passed {
        if let Some(kept) = options.keep_uninlined_css {
            if allowed(option, value, options).keep_uninlined_css & kept_bit(kept) == 0 {
                return Err(conflict(option, value, "keep_uninlined_css", kept.name()));
            }
        }
    }
    from_replaced(options).map(Some)
}
