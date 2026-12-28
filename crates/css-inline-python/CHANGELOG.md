# Changelog

## [Unreleased]

### Fixed

- Public and system identifiers lost from `<!DOCTYPE>`, which can switch the output from quirks to standards mode.

## [1.0.3] - 2026-12-27

### Fixed

- Custom properties with escaped characters in their names, such as `--w-1\/2`, written without the escapes.

### Security

- Escaped characters in CSS property names, such as `\22` or `\3c`, written unescaped to the output, allowing markup injection. [GHSA-43qc-cf67-gr85](https://github.com/Stranger6667/css-inline/security/advisories/GHSA-43qc-cf67-gr85)
- `</style` in CSS from `extra_css` or linked stylesheets written unescaped to a kept `<style>` tag, allowing markup injection. [GHSA-43qc-cf67-gr85](https://github.com/Stranger6667/css-inline/security/advisories/GHSA-43qc-cf67-gr85)

## [1.0.2] - 2026-12-24

### Added

- Linux riscv64 wheels for glibc and musl. [#1027](https://github.com/Stranger6667/css-inline/pull/1027)

### Fixed

- The first rule lost from a stylesheet that starts with a byte order mark.
- `bgcolor` set from a `background-color` that a later `background` overrides with `css_to_attributes`.
- `align="center"` set from a `margin` that a later `margin-left` or `margin-right` overrides with `css_to_attributes`.
- `<link>` tags with `rel` in mixed case, such as `rel="StyleSheet"`, ignored by `link_tags`.
- Missing stylesheet error for a local path with whitespace around it in `href`, such as `href=" main.css "`.

## [1.0.1] - 2026-12-22

### Fixed

- An `!important` shorthand, such as `margin`, losing to an `!important` `margin-top` from a later `@layer`.
- A later shorthand, such as `margin`, losing to an earlier `margin-top` when the shorthand is declared more than once.
- A later shorthand, such as `margin`, losing to an earlier `margin-top` on elements with many declarations.
- An `!important` shorthand, such as `margin`, losing to a later `margin-top` with `keep_important` set to `False`.
- An `!important` shorthand, such as `margin`, losing to `margin-top` in a `style` attribute with `keep_important` set to `False`.
- An `!important` `margin-top` losing to an `!important` `margin` when a `style` attribute also sets `margin`.
- Declarations lost after a value ending with `\;` in kept rules.
- `!important` declarations lost in a `style` attribute with template code that ends with `\;` or `&quot;`.

## [1.0.0] - 2026-12-20

### Added

- `InlineError` for `base_url` or `cache` set without `link_tags="inline"`.

### Changed

- **BREAKING**: `link_tags` default to `"keep"`, which keeps `<link>` tags without loading their stylesheets. Pass `link_tags="inline"` for the 0.29 output.
- **BREAKING**: `keep_uninlined_css` default to `"at_rules"`, which keeps at-rules such as `@media` in their `<style>` tags. Pass `keep_uninlined_css="none"` for the 0.29 output.

### Removed

- **BREAKING**: `apply_width_attributes` and `apply_height_attributes` options. Use `css_to_attributes`.
- **BREAKING**: `inline_style_tags` and `keep_style_tags` options. Use `style_tags`, or `keep_uninlined_css="all"` to keep the rules that were not inlined.
- **BREAKING**: `remove_inlined_selectors` option. Use `keep_uninlined_css`.
- **BREAKING**: `load_remote_stylesheets` and `keep_link_tags` options. Use `link_tags`.
- **BREAKING**: `keep_at_rules` and `remove_unused_at_rules` options. Use `keep_uninlined_css`.
- **BREAKING**: `UnsupportedFragmentOptionError`, which no option raises.
- `FutureWarning` for output that depends on the `keep_uninlined_css` and `link_tags` defaults.

## [0.29.1] - 2026-12-19

### Fixed

- Template code in `<style>` tags, and CSS after a comment in an `<svg>` `<style>`, lost with `keep_uninlined_css` other than `"none"`.
- Extra `;` and `}` in kept rules whose last value is left open at the end of their stylesheet, such as by an unterminated string, with `keep_uninlined_css` set to `"all"` or `"used"`, or with `remove_inlined_selectors`.

## [0.29.0] - 2026-12-19

### Added

- `template_syntax` and `template_delimiters` options to keep template code, such as `{% for %}` around table rows or `<% if a < b %>`, as written for HTML that a template engine renders after inlining.
- `keep_important` option to remove `!important` from declarations inlined from stylesheets.
- `css_to_attributes` option to add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it.
- `style_tags` and `link_tags` options to choose what happens to `<style>` and `<link>` tags and their CSS: keep, remove or inline.
- `keep_uninlined_css` option to choose which CSS that was not inlined stays in the output, such as `@media` or `:hover` rules.
- `FutureWarning` for output that depends on the `keep_uninlined_css` and `link_tags` defaults that change in 1.0, with the options that keep it.

### Deprecated

- `apply_width_attributes` and `apply_height_attributes` in favor of `css_to_attributes`.
- `inline_style_tags` and `keep_style_tags` in favor of `style_tags`.
- `remove_inlined_selectors` in favor of `keep_uninlined_css`.
- `load_remote_stylesheets` and `keep_link_tags` in favor of `link_tags`.
- `keep_at_rules` and `remove_unused_at_rules` in favor of `keep_uninlined_css`.

### Fixed

- Wrong value inlined when declarations of one property differ in letter case, such as `color` and `COLOR`.
- An unclosed block, string or comment in one `<style>` tag or stylesheet hiding the CSS that follows it.
- Rules that cannot be inlined, such as `:hover` or `@media`, lost from `extra_css` and `<link>` stylesheets with `remove_inlined_selectors`.
- `<style data-css-inline="keep">` tags rewritten or removed with `remove_inlined_selectors`.
- `width` and `height` attributes missing when the stylesheet writes the property name in uppercase, such as `WIDTH: 100px`.
- `<style data-css-inline="ignore">` tags kept with `remove_inlined_selectors` when another `<style>` tag has rules that cannot be inlined.
- Relative stylesheet paths starting with `http`, such as `httpdocs/main.css`, loaded over the network instead of from disk.
- `width` and `height` attributes missing for `auto !important` and uppercase units, such as `100PX`.
- Stylesheet URLs with an uppercase scheme, such as `HTTP://example.com/main.css`, read from disk instead of loaded over the network.
- Wrong elements styled by `:has()` and `:nth-child(... of S)` selectors when a stylesheet has several of them.
- Crash on HTML with elements nested a few thousand levels deep.
- Table rows and cells at the top of a fragment, such as `<tr><td>a</td></tr>`, losing their tags in `inline_fragment`.
- A leading blank line lost from `<pre>`, `<textarea>` and `<listing>` content.
- Class selectors with escaped whitespace, such as `.a\ b`, matching `class="a b"` in documents under 1 KB.
- Declarations dropped by `resolve_css_variables` when they refer to properties registered with `@property`, such as Tailwind v4 shadows and rings.
- Relative `file://` paths, such as `file://styles/my%20dir/`, not percent-decoded.
- `!important` written without a space before it or not in lowercase, such as `red!important` or `!IMPORTANT`, which some email clients ignore.

### Performance

- Up to 22% lower peak memory during inlining.
- Up to 24% lower peak memory when inlining documents with multi-line text, such as large `<style>` tags.
- Up to 18% lower peak memory when inlining large documents.
- Up to 8% lower peak memory when inlining documents with many attributes.
- Up to 6% lower peak memory when inlining documents with large stylesheets.
- Up to 15% lower peak memory when inlining documents where rules match many elements.
- Up to 43% lower peak memory when inlining small documents.

## [0.28.0] - 2026-12-14

### Added

- `InlineError` subclasses for each failure kind: `MissingStylesheetError`, `IoError`, `NetworkError`, `UnsupportedFragmentOptionError` and `InvalidUrlError`.
- Index of the failing document in error messages from `inline_many` and `inline_many_fragments`, as in `htmls[3]: Missing stylesheet file: main.css`.

### Changed

- **BREAKING**: `inline_many_fragments` to take one CSS string for all fragments instead of a list. Pass the shared stylesheet as a string.
- **BREAKING**: Options of `CSSInliner` and the inlining functions to keyword-only. Pass them by name.
- **BREAKING**: `ValueError` instead of `InlineError` for a `StylesheetCache` size below one, and `TypeError` for a size that is not an integer.
- `inline_many` and `inline_many_fragments` to accept any iterable of strings, not only a list.

### Removed

- **BREAKING**: `cache` argument of `inline`, `inline_fragment`, `inline_many` and `inline_many_fragments`, which had no effect across calls. Pass it to `CSSInliner`.
- **BREAKING**: `__build__` attribute.

### Fixed

- `html` instead of `htmls` as the first parameter of `inline_many` and `inline_many_fragments` in the type stubs.
- `TypeError` from `StylesheetCache()` called without `size`, which defaults to 8.
- `OverflowError` instead of `ValueError` for a negative `preallocate_node_capacity`.
- `__module__` of `CSSInliner`, `StylesheetCache` and the inlining functions reported as `builtins` or `None` instead of `css_inline`.
- `RuntimeError: no running event loop` from `inline_async` and `inline_fragment_async` called outside a running event loop, as in `asyncio.run(inliner.inline_async(html))`.

### Performance

- Up to 5x faster inlining with a large `extra_css` when one inliner instance is reused. [#432](https://github.com/Stranger6667/css-inline/issues/432)
- GIL released during inlining, so other threads run while documents are inlined or stylesheets load.

## [0.27.0] - 2026-12-07

### Added

- `keep_ids` option to remove `id` attributes from the output.
- `rewrite_urls_against` option to rewrite relative URLs to absolute ones.

### Removed

- Support for Python 3.10.

### Fixed

- Broken CSS in inlined values whose quoted strings contain the other quote character, such as `content: "Don't"`.
- `media` attribute on `style` and `link` tags ignored, so print stylesheets were inlined.

## [0.26.0] - 2026-12-06

### Added

- `CSSInliner.inline_async` and `CSSInliner.inline_fragment_async` for inlining without blocking the `asyncio` event loop.
- `:is()`, `:where()` and `:nth-child(An+B of S)` selectors.

### Fixed

- `style` tags inside `svg` removed without applying their rules.
- HTTP error pages (for example `404 Not Found`) inlined as CSS instead of failing with a network error.
- Parse error on an invalid declaration in a `style` attribute when a stylesheet rule matches the element.

## [0.25.0] - 2026-11-17

### Added

- `media_type` option to inline rules from `@media` blocks that apply to the given media type. [#410](https://github.com/Stranger6667/css-inline/issues/410)
- `keep_classes` option to remove `class` attributes from the output. [#13](https://github.com/Stranger6667/css-inline/issues/13)
- `remove_unused_at_rules` option to drop rules inside kept at-rules that match no element. [#724](https://github.com/Stranger6667/css-inline/issues/724)

### Changed

- **BREAKING**: Error on `keep_at_rules` in `inline_fragment` and `inline_many_fragments`. [#514](https://github.com/Stranger6667/css-inline/issues/514)

### Fixed

- `extra_css`, fragment CSS and linked stylesheets not inlined when `keep_at_rules` is enabled and `inline_style_tags` is disabled.

## [0.24.0] - 2026-11-12

### Added

- Support for the `:has()` pseudo-class. [#889](https://github.com/Stranger6667/css-inline/pull/889)
- Windows ARM64 wheels.

### Changed

- Bump MSRV to `1.88`.
- Update `selectors` to `0.42`.

## [0.23.1] - 2026-10-27

### Performance

- Find top-level commas in selector lists with a fast scan for the common case.
- Look up elements by a hash of their ID, class, or tag name instead of interning it.
- Avoid a reallocation and two attribute copies per element while building the document tree.
- Return the output buffer from `inline` and `inline_fragment` without copying it.
- Build the remaining `<style>` content for `remove_inlined_selectors` without intermediate copies.
- Skip selectors with pseudo-classes that never match during inlining, such as `:hover`, before matching them.
- Skip a redundant UTF-8 validation pass over the input HTML.
- Use an index of attribute names for attribute selectors instead of checking every element.
- Check only the root element for selectors ending in `:root`.
- Skip selectors whose classes, IDs, or tags are missing from the document anywhere in the selector, not only in its leftmost part.
- Check all classes and IDs of a selector against the document before compiling it, not after.
- Escape text by scanning bytes instead of decoding characters.
- Skip candidates of selectors like `.a .b` or `#x > p` when no ancestor has the required names, on documents of 1 KB or more.

### Fixed

- `!important` not recognised when written in uppercase or with whitespace or comments after `!`.
- Only the last element with a duplicated `id` being styled in documents of 1 KB or more.
- Uppercase or mixed-case type selectors (e.g. `H1`) not matching HTML elements in documents of 1 KB or more.
- Class selectors with non-breaking spaces or other non-CSS whitespace in `class` not matching in documents of 1 KB or more.
- Selector lists being split on commas inside `:not()`, attribute values, or strings, so a part of a selector could match on its own.
- Attributes from repeated `<html>` or `<body>` tags being dropped, and existing ones duplicated.
- Selectors starting with a class, ID, or tag that contains escapes or non-ASCII characters not matching in documents of 1 KB or more.
- At-rules written twice when `keep_at_rules` is combined with `remove_inlined_selectors` or `keep_style_tags`.
- Attribute selectors on `class` (`[class]`, `[class*=...]`, etc.) never matching.

## [0.23.0] - 2026-10-16

### Added

- Support for CSS cascade layers (`@layer`). [#340](https://github.com/Stranger6667/css-inline/issues/340)
- Resolving CSS variables (`var()`) to their values with the `resolve_css_variables` option. [#180](https://github.com/Stranger6667/css-inline/issues/180)

### Changed

- Update `reqwest` to `0.13`.

## [0.22.1] - 2026-10-14

### Fixed

- `remove_inlined_selectors` removed `@`-rules from the `<style>` blocks it rewrites when `keep_at_rules` is enabled (it should keep them). [#815](https://github.com/Stranger6667/css-inline/issues/815)

## [0.22.0] - 2026-10-02

### Changed

- Update `cssparser` to `0.38`.
- Update `html5ever` to `0.40`.
- Update `selectors` to `0.41`.

### Fixed

- `remove_inlined_selectors` removed `@`-rules from the `<style>` blocks it rewrites (it should remove only inlined selectors).

### Security

- `class` attribute values not HTML-escaped in the output, allowing markup injection via `"` in a class value. [GHSA-jh54-c7gc-mvcc](https://github.com/Stranger6667/css-inline/security/advisories/GHSA-jh54-c7gc-mvcc)

## [0.21.3] - 2026-09-14

### Added

- Pyodide 3.14 wheels for the `pyemscripten_2026_0` platform. [#786](https://github.com/Stranger6667/css-inline/issues/786)

## [0.21.2] - 2026-08-24

### Fixed

- `file://` stylesheet URLs not percent-decoded and broken on Windows drive letters.

## [0.21.1] - 2026-08-08

### Fixed

- With `keep_at_rules` enabled, at-rules without a block (e.g. `@import`) lost their prelude and terminator, fusing with the following rule (`@import@media ...`) and producing a stylesheet browsers reject entirely.

## [0.21.0] - 2026-06-16

### Removed

- Support for Python 3.9.

### Changed

- Update `selectors` to `0.38`.
- Update `cssparser` to `0.37`.
- Update `PyO3` to `0.29.0`.

### Fixed

- `width`/`height` HTML attributes not derived from an element's own inline `style` attribute. [#725](https://github.com/Stranger6667/css-inline/issues/725)

## [0.20.2] - 2026-04-02

### Fixed

- `inline_fragment` silently returning only whitespace when the input starts with whitespace or contains structural HTML tags (`<html>`, `<head>`, `<body>`, `<style>`). [#692](https://github.com/Stranger6667/css-inline/issues/692) [#693](https://github.com/Stranger6667/css-inline/issues/693)

## [0.20.1] - 2026-03-26

### Changed

- Update `html5ever` to `0.39`.
- Update `selectors` to `0.36`.

### Fixed

- `!important` lost when inlining styles onto elements with existing inline `style` attributes. [#682](https://github.com/Stranger6667/css-inline/issues/682)
- `!important` lost when `minify_css` is enabled due to separator mismatch during property lookup. [#682](https://github.com/Stranger6667/css-inline/issues/682)

## [0.20.0] - 2026-02-07

### Added

- `apply_width_attributes` and `apply_height_attributes` options to add dimension HTML attributes from CSS properties on supported elements (`table`, `td`, `th`, `img`). [#652](https://github.com/Stranger6667/css-inline/issues/652)

### Changed

- Update `PyO3` to `0.28.0`.

### Performance

- Skip selectors that reference non-existent classes, IDs, or tags.
- Faster HTML serialization for styles containing double quotes.

## [0.19.1] - 2026-01-23

### Changed

- Update `html5ever` to `0.38`.
- Update `selectors` to `0.35`.

### Fixed

- Inline `!important` styles being overwritten by stylesheet `!important` styles. [#637](https://github.com/Stranger6667/css-inline/issues/637)

## [0.19.0] - 2025-12-29

### Added

- `remove_inlined_selectors` option to remove selectors that were successfully inlined from `<style>` blocks.

### Changed

- Update `cssparser` to `0.36`.
- Update `html5ever` to `0.36`.
- Update `selectors` to `0.33`.

### Performance

- Use element indexes for faster selector lookups on large documents.
- Use more efficient data structures for storing element styles.

## [0.18.0] - 2025-11-01

### Added

- `minify_css` option [#12](https://github.com/Stranger6667/css-inline/issues/12)

### Changed

- Bump MSRV to `1.80`
- Update `PyO3` to `0.27.0`.
- Update `selectors` to `0.32`.
- **BREAKING**: Minimum supported PyPy version is now 3.11 (was 3.9).

## [0.17.0] - 2025-07-26

### Added

- `keep_at_rules` option to keep all "at-rules" (ones starting with `@`) inside a "style" element [#265](https://github.com/Stranger6667/css-inline/issues/265)

### Performance

- Avoid unnecessary check for double quotes.
- Avoid creating an unnecessary string cache entry.
- Use a more precise estimate for the size of the number of applied styles.
- Avoid hashtable rebuilding on small hashmaps.

## [0.16.0] - 2025-07-16

### Changed

- Bump MSRV to `1.75`.
- Update `selectors` to `0.30`.
- Update `html5ever` to `0.35`.

### Fixed

- Set `3.9` in `requires-python` key in `pyproject.toml`.
- Ignored `!important` that has insignificant whitespace after it.

### Performance

- Use interned string to compare `style` element name.
- Only check the value suffix for `!important`.

## [0.15.0] - 2025-06-17

### Changed

- Update `PyO3` to `0.25.0`.
- Update `cssparser` to `0.35`.
- Update `html5ever` to `0.31`.
- Update `selectors` to `0.28`.

### Performance

- Slightly improve performance of HTML serialization.
- Avoid creating unused caches.

### Removed

- Support for Python <3.9.

## [0.14.6] - 2024-12-27

### Fixed

- Packaging issue.

## [0.14.5] - 2024-12-27

### Fixed

- Packaging issue.

## [0.14.4] - 2024-12-27

### Added

- Support & build for PyOdide. [#411](https://github.com/Stranger6667/css-inline/pull/411)

### Changed

- Bump MSRV to `1.71.1`.

## [0.14.3] - 2024-11-14

### Fixed

- Prioritize `!important` rules when computing element styles. [#398](https://github.com/Stranger6667/css-inline/pull/398)

## [0.14.2] - 2024-11-11

### Changed

- Update `PyO3` to `0.22.0`.
- Bump MSRV to `1.70`.

### Fixed

- Replace double quotes when merging styles. [#392](https://github.com/Stranger6667/css-inline/issues/392)

## [0.14.1] - 2024-04-27

### Fixed

- Precedence of element styles over other styles. [#364](https://github.com/Stranger6667/css-inline/issues/364)

## [0.14.0] - 2024-04-01

### Added

- External stylesheet caching. [#314](https://github.com/Stranger6667/css-inline/issues/314)
- Inlining to HTML fragments. [#335](https://github.com/Stranger6667/css-inline/issues/335)

### Changed

- Update `html5ever` to `0.27`.
- Update `PyO3` to `0.21.0`.

## [0.13.0] - 2024-01-19

### Added

- Support for the `data-css-inline="keep"` attribute to enforce keeping the `style` tag.

### Fixed

- Lookups for previous / next siblings, affecting selectors like `nth-child`. [#324](https://github.com/Stranger6667/css-inline/issues/324)

### Performance

- Avoid using binary search on attributes.

## [0.12.0] - 2023-12-28

### Changed

- Display stylesheet location in network-related errors.

### Performance

- Optimize serialization of attributes and text nodes.

## [0.11.2] - 2023-12-09

### Performance

- Avoid iterating over non-Element nodes.
- Reuse caches for nth index selectors.

## [0.11.1] - 2023-12-09

### Added

- Python 3.12 support.
- Build wheels for Python 3.10 on PyPy.

### Changed

- Update `indexmap` to `2.1`.
- Update `cssparser` to `0.31.2`.
- Update `selectors` to `0.25`.
- Bump MSRV to `1.65`.
- Update `PyO3` to `0.20.0`.
- Update `built` to `0.7.1`.
- Bump `manylinux` version for `aarch64` wheels to `2_24`.

### Fixed

- Replace double quotes in all property values.

### Performance

- Avoid allocation when replacing double quotes in property values.

## [0.11.0] - 2023-09-26

### Added

- The `inline_style_tags` option to control whether inlining from "style" tags should be performed. [#253](https://github.com/Stranger6667/css-inline/issues/253)

### Performance

- Reuse existing attributes when creating an element during parsing.

### Changed

- Bump MSRV to `1.63`.

## [0.10.5] - 2023-08-30

### Performance

- Pre-allocate space during serialization.
- Optimized `class` attribute handling: up to 25% faster for extensive class-dependent selectors.
- Fast-path class check for shorter class attribute values.
- Use a Bloom filter to detect if an element has no given class.
- Avoid allocating a vector during selectors compilation.
- Use `FxHasher` in more cases.

### Changed

- Drop usage of `memchr`.
- Bump MSRV to `1.62.1`.

## [0.10.4] - 2023-08-12

### Fixed

- Applying new styles only to the first matching tag during styles merging. [#224](https://github.com/Stranger6667/css-inline/issues/224)

### Performance

- Fix under-allocating storage for intermediate CSS styles.
- Perform CSS inlining as late as possible to avoid intermediate allocations. [#220](https://github.com/Stranger6667/css-inline/issues/220)

## [0.10.3] - 2023-07-01

### Performance

- Optimized HTML serialization for a performance boost of up to 25%.

## [0.10.2] - 2023-06-25

### Changed

- Standardized the formatting of CSS declarations: now consistently using `: ` separator between properties and values.

### Performance

- Various performance improvements.

## [0.10.1] - 2023-06-18

### Performance

- Use a simpler way for HTML tree traversal.
- Avoid hashing in some cases.

## [0.10.0] - 2023-06-16

### Added

- `keep_link_tags` configuration option.

### Changed

- Replace `remove_style_tags` with `keep_style_tags`.

### Fixed

- **SECURITY**: Passing unescaped strings in attribute values introduced in [#184](https://github.com/Stranger6667/css-inline/issues/184).
  Previously, escaped values became unescaped on the serialization step.

### Removed

- The `inline_style_tags` configuration option.

## [0.9.0] - 2023-06-10

### Fixed

- Serialize all HTML attributes without escaping. [#184](https://github.com/Stranger6667/css-inline/issues/184)

### Changed

- Update `PyO3` to `0.19.0`.

### Performance

- 30-50% average performance improvement due switch to a custom-built HTML tree representation and serializer.

## [0.8.7] - 2023-01-30

### Added

- Distribute typing information. [#167](https://github.com/Stranger6667/css-inline/issues/167)

### Changed

- Update `PyO3` to `0.18.0`.

## [0.8.6] - 2022-11-10

### Added

- Support for the `file://` URI scheme in `base_url`. [#171](https://github.com/Stranger6667/css-inline/issues/171)

## [0.8.5] - 2022-11-02

### Added

- `data-css-inline="ignore"` attribute to ignore CSS inlining. [#10](https://github.com/Stranger6667/css-inline/issues/10)
- Python 3.11 support.

## [0.8.4] - 2022-10-20

### Fixed

- Ignoring selectors' specificity when applying declarations from different qualified rules. [#148](https://github.com/Stranger6667/css-inline/issues/148)

### Changed

- Update `PyO3` to `0.17.2`.

### Removed

- Python 3.6 support.

## [0.8.3] - 2022-07-21

### Fixed

- `!important` rules not overriding inlined styles. [#152](https://github.com/Stranger6667/css-inline/issues/152)

## [0.8.2] - 2022-04-01

### Fixed

- Not respecting specificity in case of inlining overlapping rules like `padding` and `padding-top`. [#142](https://github.com/Stranger6667/css-inline/issues/142)

## [0.8.1] - 2022-01-11

### Added

- Universal macOS wheels supporting CPython 3.6 & 3.7 on Apple Silicon.

## [0.8.0] - 2022-01-10

### Added

- Include missing stylesheet path to `InlineError` message. [#124](https://github.com/Stranger6667/css-inline/issues/124)
- Build wheels for more platforms, including CPython on Apple Silicon, and PyPy on x86_64. [#102](https://github.com/Stranger6667/css-inline/issues/102), [#131](https://github.com/Stranger6667/css-inline/issues/131)

## [0.7.8] - 2022-01-08

### Fixed

- Invalid handling of double-quoted property values like in `font-family: "Open Sans"`. [#129](https://github.com/Stranger6667/css-inline/issues/129)

## [0.7.7] - 2022-01-07

### Added

- Python 3.10 builds.

### Changed

- Update `PyO3` to `0.15.1`.

## [0.7.6] - 2021-08-06

### Fixed

- Docs: Link to the project homepage in `setup.py`.

## [0.7.5] - 2021-07-24

### Fixed

- Panic on invalid URLs for remote stylesheets.

## [0.7.4] - 2021-07-06

### Changed

- Update `PyO3` to `0.14.1`.

### Performance

- Optimize loading of external files.

## [0.7.3] - 2021-06-24

### Performance

- Improve performance for error handling.

## [0.7.2] - 2021-06-22

### Fixed

- Incorrect override of exiting `style` attribute values. [#113](https://github.com/Stranger6667/css-inline/issues/113)

### Performance

- Minor performance improvements

## [0.7.1] - 2021-06-10

### Fixed

- Ignored `style` tags when the document contains multiple of them and the `remove_style_tags: true` config option is used. [#110](https://github.com/Stranger6667/css-inline/issues/110)

## [0.7.0] - 2021-06-09

### Fixed

- Ignored selectors specificity. [#108](https://github.com/Stranger6667/css-inline/issues/108)

### Changed

- Upgrade `Pyo3` to `0.13`.

## [0.6.2] - 2021-01-28

### Fixed

- Source code distribution. It was missing the source code for the underlying Rust crate and were leading to
  a build error during `pip install css-inline` on platforms that we don't have wheels for.
  [#99](https://github.com/Stranger6667/css-inline/issues/99)

## [0.6.1] - 2020-12-07

### Added

- Python 3.9 support.

### Fixed

- Compatibility with the new `cssparser` crate version.

### Performance

- Avoid string allocations during converting `ParseError` to `InlineError`.

## [0.6.0] - 2020-11-02

### Changed

- Links to remote stylesheets are deduplicated now.
- Upgrade `Pyo3` to `0.12`.

### Performance

- Avoid setting module docstring twice
- Use `Cow` for error messages. [#87](https://github.com/Stranger6667/css-inline/issues/87)

## [0.5.0] - 2020-08-07

### Performance

- Avoid string allocation in `get_full_url`

## [0.4.0] - 2020-07-13

### Added

- Option to disable processing of "style" tags. [#45](https://github.com/Stranger6667/css-inline/issues/45)
- Option to inline additional CSS. [#45](https://github.com/Stranger6667/css-inline/issues/45)

### Changed

- Switch from `openssl` to `rustls` in `attohttpc` dependency. [#49](https://github.com/Stranger6667/css-inline/issues/49)

### Performance

- Use `ToString` trait during error handling to avoid using a formatter.

## [0.3.2] - 2020-07-09

### Fixed

- `CSSInliner` signature detection in PyCharm.

## [0.3.1] - 2020-07-07

### Changed

- Upgrade `Pyo3` to `0.11`. [#40](https://github.com/Stranger6667/css-inline/issues/40)

### Performance

- Pre-allocate the output vector.
- Reduce the average number of allocations during styles merge by a factor of 5.5x.

## [0.3.0] - 2020-06-27

### Changed

- Remove debug symbols from the release build

### Performance

- Various performance improvements

## [0.2.0] - 2020-06-25

### Added

- Loading external stylesheets. [#8](https://github.com/Stranger6667/css-inline/issues/8)
- Option to control whether remote stylesheets should be loaded (`load_remote_stylesheets`). Enabled by default.

### Changed

- Skip selectors that can't be parsed.
- Validate `base_url` to be a valid URL.

### Fixed

- Panic in cases when styles are applied to the currently processed "link" tags.

## 0.1.0 - 2020-06-24

- Initial public release

[Unreleased]: https://github.com/Stranger6667/css-inline/compare/python-v1.0.3...HEAD
[1.0.3]: https://github.com/Stranger6667/css-inline/compare/python-v1.0.2...python-v1.0.3
[1.0.2]: https://github.com/Stranger6667/css-inline/compare/python-v1.0.1...python-v1.0.2
[1.0.1]: https://github.com/Stranger6667/css-inline/compare/python-v1.0.0...python-v1.0.1
[1.0.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.29.1...python-v1.0.0
[0.29.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.29.0...python-v0.29.1
[0.29.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.28.0...python-v0.29.0
[0.28.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.27.0...python-v0.28.0
[0.27.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.26.0...python-v0.27.0
[0.26.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.25.0...python-v0.26.0
[0.25.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.24.0...python-v0.25.0
[0.24.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.23.1...python-v0.24.0
[0.23.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.23.0...python-v0.23.1
[0.23.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.22.1...python-v0.23.0
[0.22.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.22.0...python-v0.22.1
[0.22.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.21.3...python-v0.22.0
[0.21.3]: https://github.com/Stranger6667/css-inline/compare/python-v0.21.2...python-v0.21.3
[0.21.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.21.1...python-v0.21.2
[0.21.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.21.0...python-v0.21.1
[0.21.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.20.2...python-v0.21.0
[0.20.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.20.1...python-v0.20.2
[0.20.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.20.0...python-v0.20.1
[0.20.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.19.1...python-v0.20.0
[0.19.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.19.0...python-v0.19.1
[0.19.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.18.0...python-v0.19.0
[0.18.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.17.0...python-v0.18.0
[0.17.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.16.0...python-v0.17.0
[0.16.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.15.0...python-v0.16.0
[0.15.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.6...python-v0.15.0
[0.14.6]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.5...python-v0.14.6
[0.14.5]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.4...python-v0.14.5
[0.14.4]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.3...python-v0.14.4
[0.14.3]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.2...python-v0.14.3
[0.14.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.1...python-v0.14.2
[0.14.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.14.0...python-v0.14.1
[0.14.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.13.0...python-v0.14.0
[0.13.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.12.0...python-v0.13.0
[0.12.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.11.2...python-v0.12.0
[0.11.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.11.1...python-v0.11.2
[0.11.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.11.0...python-v0.11.1
[0.11.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.10.5...python-v0.11.0
[0.10.5]: https://github.com/Stranger6667/css-inline/compare/python-v0.10.4...python-v0.10.5
[0.10.4]: https://github.com/Stranger6667/css-inline/compare/python-v0.10.3...python-v0.10.4
[0.10.3]: https://github.com/Stranger6667/css-inline/compare/python-v0.10.2...python-v0.10.3
[0.10.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.10.1...python-v0.10.2
[0.10.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.10.0...python-v0.10.1
[0.10.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.9.0...python-v0.10.0
[0.9.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.7...python-v0.9.0
[0.8.7]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.6...python-v0.8.7
[0.8.6]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.5...python-v0.8.6
[0.8.5]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.4...python-v0.8.5
[0.8.4]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.3...python-v0.8.4
[0.8.3]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.2...python-v0.8.3
[0.8.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.1...python-v0.8.2
[0.8.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.8.0...python-v0.8.1
[0.8.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.8...python-v0.8.0
[0.7.8]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.7...python-v0.7.8
[0.7.7]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.6...python-v0.7.7
[0.7.6]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.5...python-v0.7.6
[0.7.5]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.4...python-v0.7.5
[0.7.4]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.3...python-v0.7.4
[0.7.3]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.2...python-v0.7.3
[0.7.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.1...python-v0.7.2
[0.7.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.7.0...python-v0.7.1
[0.7.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.6.2...python-v0.7.0
[0.6.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.6.1...python-v0.6.2
[0.6.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.6.0...python-v0.6.1
[0.6.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.5.0...python-v0.6.0
[0.5.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.4.0...python-v0.5.0
[0.4.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.3.2...python-v0.4.0
[0.3.2]: https://github.com/Stranger6667/css-inline/compare/python-v0.3.1...python-v0.3.2
[0.3.1]: https://github.com/Stranger6667/css-inline/compare/python-v0.3.0...python-v0.3.1
[0.3.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.2.0...python-v0.3.0
[0.2.0]: https://github.com/Stranger6667/css-inline/compare/python-v0.1.0...python-v0.2.0
