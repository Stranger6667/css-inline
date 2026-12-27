# Changelog

## [Unreleased]

## [1.0.3] - 2026-12-27

## [1.0.2] - 2026-12-24

### Fixed

- Stylesheets not inlined from `<link>` tags with `rel` in mixed case, such as `rel="StyleSheet"`, or with whitespace around `href`.
- `bgcolor` set from a `background-color` that a later `background` overrides with `css_to_attributes: true` in `inline_options`.
- `align="center"` set from a `margin` that a later `margin-left` or `margin-right` overrides with `css_to_attributes: true` in `inline_options`.

## [1.0.1] - 2026-12-22

### Fixed

- An `!important` shorthand, such as `margin`, losing to an `!important` `margin-top` from a later `@layer`.
- A later shorthand, such as `margin`, losing to an earlier `margin-top` when the shorthand is declared more than once.
- A later shorthand, such as `margin`, losing to an earlier `margin-top` on elements with many declarations.
- An `!important` shorthand, such as `margin`, losing to a later `margin-top` with `keep_important: false` in `inline_options`.
- An `!important` shorthand, such as `margin`, losing to `margin-top` in a `style` attribute with `keep_important: false` in `inline_options`.
- An `!important` `margin-top` losing to an `!important` `margin` when a `style` attribute also sets `margin`.

## [1.0.0] - 2026-12-20

### Changed

- **BREAKING**: `base_url` or `cache` in `inline_options` to an `ArgumentError`, as the gem loads linked stylesheets itself. Remove them from `inline_options`.

### Removed

- **BREAKING**: `inline_style_tags`, `keep_style_tags`, `remove_inlined_selectors`, `keep_at_rules`, `remove_unused_at_rules`, `keep_link_tags` and `load_remote_stylesheets` in `inline_options`. Use `style_tags`, `link_tags` and `keep_uninlined_css`.

## [0.29.1] - 2026-12-19

### Fixed

- Template code in `<style>` tags, and CSS after a comment in an `<svg>` `<style>`, lost with the default `keep_uninlined_css: "at_rules"` or any value other than `"none"`.
- Extra `;` and `}` in kept rules whose last value is left open at the end of their stylesheet, such as by an unterminated string, with `keep_uninlined_css` set to `"all"` or `"used"`, or with `remove_inlined_selectors`.

## [0.29.0] - 2026-12-19

### Added

- `link_tags` (`"inline"`, `"keep"` or `"remove"`) and `style_tags` in `inline_options`, replacing the deprecated `keep_link_tags` and `keep_style_tags`.
- `keep_uninlined_css` in `inline_options` to choose which CSS that was not inlined stays in the output, such as `@media` or `:hover` rules.

### Changed

- Default `keep_at_rules: true` to `keep_uninlined_css: "at_rules"`: a `<style>` block keeps its `@media` rules in place, and those of linked stylesheets go into a `<style>` block at the end of `<head>`. Set `keep_uninlined_css` in `inline_options` to choose another value.
- `keep_style_tags: true` to keep in its `<style>` block only the rules that were not inlined, as `keep_uninlined_css: "all"` does.
- `keep_link_tags: true` without `link_tags` to an `ArgumentError`, as no value both keeps a `<link>` and inlines its stylesheet. Set `link_tags: "keep"` to keep the tag or `link_tags: "inline"` to inline the stylesheet.

### Deprecated

- `inline_style_tags`, `keep_style_tags`, `remove_inlined_selectors`, `keep_at_rules`, `remove_unused_at_rules`, `keep_link_tags` and `load_remote_stylesheets` in `inline_options` in favor of `style_tags`, `link_tags` and `keep_uninlined_css`.

## [0.28.0] - 2026-12-14

### Changed

- **BREAKING**: `CSSInline::Rails::CSSHelper::UnknownStrategy`, a `CSSInline::Rails::Error` subclass, instead of `ArgumentError` on an unknown strategy name.
- **BREAKING**: `CSSInline::InlineError` instead of `ArgumentError` for inlining failures, from `css_inline`. Rescue `CSSInline::InlineError` instead of `ArgumentError`.

### Performance

- Up to 3x faster inlining of emails that share stylesheets and URL options.

## [0.27.1] - 2026-12-09

## [0.27.0] - 2026-12-07

### Added

- Absolute URLs in emails from `action_mailer.default_url_options` by default.

## [0.26.0] - 2026-12-06

## [0.25.0] - 2026-12-03

### Added

- ActionMailer interceptor that inlines CSS into outgoing HTML mail with `css_inline`.

[Unreleased]: https://github.com/Stranger6667/css-inline/compare/ruby-v1.0.3...HEAD
[1.0.3]: https://github.com/Stranger6667/css-inline/compare/ruby-v1.0.2...ruby-v1.0.3
[1.0.2]: https://github.com/Stranger6667/css-inline/compare/ruby-v1.0.1...ruby-v1.0.2
[1.0.1]: https://github.com/Stranger6667/css-inline/compare/ruby-v1.0.0...ruby-v1.0.1
[1.0.0]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.29.1...ruby-v1.0.0
[0.29.1]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.29.0...ruby-v0.29.1
[0.29.0]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.28.0...ruby-v0.29.0
[0.28.0]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.27.1...ruby-v0.28.0
[0.27.1]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.27.0...ruby-v0.27.1
[0.27.0]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.26.0...ruby-v0.27.0
[0.26.0]: https://github.com/Stranger6667/css-inline/compare/rails-v0.25.0...ruby-v0.26.0
[0.25.0]: https://github.com/Stranger6667/css-inline/compare/ruby-v0.25.0...rails-v0.25.0
