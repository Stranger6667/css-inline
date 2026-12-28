# Changelog

## [Unreleased]

### Fixed

- Public and system identifiers lost from `<!DOCTYPE>`, which can switch the output from quirks to standards mode.

## [1.0.3] - 2026-12-27

### Fixed

- Custom properties with escaped characters in their names, such as `--w-1\/2`, written without the escapes.

### Security

- Escaped characters in CSS property names, such as `\22` or `\3c`, written unescaped to the output, allowing markup injection. [GHSA-43qc-cf67-gr85](https://github.com/Stranger6667/css-inline/security/advisories/GHSA-43qc-cf67-gr85)
- `</style` in CSS from `extraCss` or linked stylesheets written unescaped to a kept `<style>` tag, allowing markup injection. [GHSA-43qc-cf67-gr85](https://github.com/Stranger6667/css-inline/security/advisories/GHSA-43qc-cf67-gr85)

## [1.0.2] - 2026-12-24

### Fixed

- The first rule lost from a stylesheet that starts with a byte order mark.
- `bgcolor` set from a `background-color` that a later `background` overrides with `cssToAttributes`.
- `align="center"` set from a `margin` that a later `margin-left` or `margin-right` overrides with `cssToAttributes`.
- `<link>` tags with `rel` in mixed case, such as `rel="StyleSheet"`, ignored by `linkTags`.
- Missing stylesheet error for a local path with whitespace around it in `href`, such as `href=" main.css "`.

## [1.0.1] - 2026-12-22

### Fixed

- An `!important` shorthand, such as `margin`, losing to an `!important` `margin-top` from a later `@layer`.
- A later shorthand, such as `margin`, losing to an earlier `margin-top` when the shorthand is declared more than once.
- A later shorthand, such as `margin`, losing to an earlier `margin-top` on elements with many declarations.
- An `!important` shorthand, such as `margin`, losing to a later `margin-top` with `keepImportant` set to `false`.
- An `!important` shorthand, such as `margin`, losing to `margin-top` in a `style` attribute with `keepImportant` set to `false`.
- An `!important` `margin-top` losing to an `!important` `margin` when a `style` attribute also sets `margin`.
- Declarations lost after a value ending with `\;` in kept rules.
- `!important` declarations lost in a `style` attribute with template code that ends with `\;` or `&quot;`.

## [1.0.0] - 2026-12-20

### Added

- `UnusedLoadingOptions` error code for `baseUrl` or `cache` set without `linkTags: "inline"`.

### Changed

- **BREAKING**: `linkTags` default to `"keep"`, which keeps `<link>` tags without loading their stylesheets. Pass `linkTags: "inline"` for the 0.29 output.
- **BREAKING**: `keepUninlinedCss` default to `"at_rules"`, which keeps at-rules such as `@media` in their `<style>` tags. Pass `keepUninlinedCss: "none"` for the 0.29 output.

### Removed

- **BREAKING**: `applyWidthAttributes` and `applyHeightAttributes` options. Use `cssToAttributes`.
- **BREAKING**: `inlineStyleTags` and `keepStyleTags` options. Use `styleTags`, or `keepUninlinedCss: "all"` to keep the rules that were not inlined.
- **BREAKING**: `removeInlinedSelectors` option. Use `keepUninlinedCss: "all"`.
- **BREAKING**: `loadRemoteStylesheets` and `keepLinkTags` options. Use `linkTags`.
- **BREAKING**: `keepAtRules` and `removeUnusedAtRules` options. Use `keepUninlinedCss`.
- **BREAKING**: `UnsupportedFragmentOption` and `ConflictingOptions` error codes.

## [0.29.1] - 2026-12-19

### Fixed

- Template code in `<style>` tags, and CSS after a comment in an `<svg>` `<style>`, lost with `keepUninlinedCss` other than `"none"`.
- Extra `;` and `}` in kept rules whose last value is left open at the end of their stylesheet, such as by an unterminated string, with `keepUninlinedCss` set to `"all"` or `"used"`, or with `removeInlinedSelectors`.

## [0.29.0] - 2026-12-19

### Added

- `templateSyntax` and `templateDelimiters` options to keep template code, such as `{% for %}` around table rows or `<% if a < b %>`, as written for HTML that a template engine renders after inlining.
- `keepImportant` option to remove `!important` from declarations inlined from stylesheets.
- `cssToAttributes` option to add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it.
- `styleTags` and `linkTags` options to choose what happens to `<style>` and `<link>` tags and their CSS: keep, remove or inline.
- `keepUninlinedCss` option to choose which CSS that was not inlined stays in the output, such as `@media` or `:hover` rules.
- `ConflictingOptions` error code for options that `styleTags`, `linkTags` or `keepUninlinedCss` replace, such as `keepAtRules`, set to values that contradict them.

### Deprecated

- `applyWidthAttributes` and `applyHeightAttributes` in favor of `cssToAttributes`.
- `inlineStyleTags` and `keepStyleTags` in favor of `styleTags`.
- `removeInlinedSelectors` in favor of `keepUninlinedCss`.
- `loadRemoteStylesheets` and `keepLinkTags` in favor of `linkTags`.
- `keepAtRules` and `removeUnusedAtRules` in favor of `keepUninlinedCss`.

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

- `inlineMany` and `inlineManyFragments` for inlining several documents in parallel, as functions and `CssInliner` methods.
- `CssInliner` class that keeps its options, parsed `extraCss` and stylesheet cache across calls.

### Changed

- **BREAKING**: Minimum Node.js version in `engines` to 22.
- **BREAKING**: Unknown option names to raise an error instead of being ignored.
- **BREAKING**: Error `code` for failed inlining and invalid URLs from `GenericFailure` and `InvalidArg` to the failure kind: `MissingStylesheet`, `Io`, `Network`, `UnsupportedFragmentOption` or `InvalidUrl`.
- **BREAKING**: WASM errors as `Error` objects instead of strings. Read the text from `error.message`.
- **BREAKING**: Native options type to `InlineOptions`, matching the WASM build.
- Error messages to use JavaScript option names.
- **BREAKING**: `exports` map in `package.json`, which blocks imports of paths inside the package.

### Removed

- **BREAKING**: `cache` option of the inlining functions. Pass it to `CssInliner`.

### Fixed

- Loading the uninitialized WASM package instead of failing when no native binding is available for the platform.
- Deprecation warning printed by `initWasm`.

### Performance

- Up to 5x faster inlining with a large `extraCss` when one inliner instance is reused. [#432](https://github.com/Stranger6667/css-inline/issues/432)

## [0.27.0] - 2026-12-07

### Added

- `keepIds` option to remove `id` attributes from the output.
- `rewriteUrlsAgainst` option to rewrite relative URLs to absolute ones.

### Removed

- Support for Node.js 20.

### Fixed

- Broken CSS in inlined values whose quoted strings contain the other quote character, such as `content: "Don't"`.
- `media` attribute on `style` and `link` tags ignored, so print stylesheets were inlined.

## [0.26.0] - 2026-12-06

### Added

- `:is()`, `:where()` and `:nth-child(An+B of S)` selectors.

### Fixed

- `style` tags inside `svg` removed without applying their rules.
- HTTP error pages (for example `404 Not Found`) inlined as CSS instead of failing with a network error.
- Parse error on an invalid declaration in a `style` attribute when a stylesheet rule matches the element.

## [0.25.0] - 2026-11-17

### Added

- `mediaType` option to inline rules from `@media` blocks that apply to the given media type. [#410](https://github.com/Stranger6667/css-inline/issues/410)
- `keepClasses` option to remove `class` attributes from the output. [#13](https://github.com/Stranger6667/css-inline/issues/13)
- `removeUnusedAtRules` option to drop rules inside kept at-rules that match no element. [#724](https://github.com/Stranger6667/css-inline/issues/724)

### Changed

- **BREAKING**: Error on `keepAtRules` in `inlineFragment` and `inlineFragmentAsync`. [#514](https://github.com/Stranger6667/css-inline/issues/514)

### Fixed

- `extraCss`, fragment CSS and linked stylesheets not inlined when `keepAtRules` is enabled and `inlineStyleTags` is disabled.

## [0.24.0] - 2026-11-12

### Added

- Support for the `:has()` pseudo-class. [#889](https://github.com/Stranger6667/css-inline/pull/889)

### Changed

- Update `selectors` to `0.42`.

## [0.23.2] - 2026-10-27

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

## [0.23.1] - 2026-10-17

### Fixed

- Native binding version check expecting `0.22.1` instead of the package version, failing when `NAPI_RS_ENFORCE_VERSION_CHECK` is set.

## [0.23.0] - 2026-10-16

### Added

- `inlineAsync` and `inlineFragmentAsync`, loading external stylesheets concurrently without blocking the event loop.
- `inlineAsync` and `inlineFragmentAsync` in the WASM module, loading remote stylesheets with `fetch`. [#264](https://github.com/Stranger6667/css-inline/issues/264)
- Support for CSS cascade layers (`@layer`). [#340](https://github.com/Stranger6667/css-inline/issues/340)
- Resolving CSS variables (`var()`) to their values with the `resolveCssVariables` option. [#180](https://github.com/Stranger6667/css-inline/issues/180)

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

## [0.21.2] - 2026-08-24

### Fixed

- `file://` stylesheet URLs not percent-decoded and broken on Windows drive letters.

## [0.21.1] - 2026-08-08

### Fixed

- With `keepAtRules` enabled, at-rules without a block (e.g. `@import`) lost their prelude and terminator, fusing with the following rule (`@import@media ...`) and producing a stylesheet browsers reject entirely.

## [0.21.0] - 2026-06-16

### Changed

- Update `selectors` to `0.38`.
- Update `cssparser` to `0.37`.

### Fixed

- `width`/`height` HTML attributes not derived from an element's own inline `style` attribute. [#725](https://github.com/Stranger6667/css-inline/issues/725)

## [0.20.2] - 2026-04-02

### Fixed

- `inlineFragment` silently returning only whitespace when the input starts with whitespace or contains structural HTML tags (`<html>`, `<head>`, `<body>`, `<style>`). [#692](https://github.com/Stranger6667/css-inline/issues/692) [#693](https://github.com/Stranger6667/css-inline/issues/693)

## [0.20.1] - 2026-03-26

### Changed

- Update `html5ever` to `0.39`.
- Update `selectors` to `0.36`.

### Fixed

- `!important` lost when inlining styles onto elements with existing inline `style` attributes. [#682](https://github.com/Stranger6667/css-inline/issues/682)
- `!important` lost when `minify_css` is enabled due to separator mismatch during property lookup. [#682](https://github.com/Stranger6667/css-inline/issues/682)

## [0.20.0] - 2026-02-07

### Added

- `applyWidthAttributes` and `applyHeightAttributes` options to add dimension HTML attributes from CSS properties on supported elements (`table`, `td`, `th`, `img`). [#652](https://github.com/Stranger6667/css-inline/issues/652)

### Performance

- Skip selectors that reference non-existent classes, IDs, or tags.
- Faster HTML serialization for styles containing double quotes.

## [0.19.2] - 2026-01-23

### Changed

- Update `html5ever` to `0.38`.
- Update `selectors` to `0.35`.

### Fixed

- Inline `!important` styles being overwritten by stylesheet `!important` styles. [#637](https://github.com/Stranger6667/css-inline/issues/637)

## [0.19.1] - 2025-12-29

### Fixed

- Missing `darwin-x64` package due to incorrect build target on ARM runners.

## [0.19.0] - 2025-12-29

### Added

- `removeInlinedSelectors` option to remove selectors that were successfully inlined from `<style>` blocks.

### Changed

- Update `napi` to `3`.
- Update `cssparser` to `0.36`.
- Update `html5ever` to `0.36`.
- Update `selectors` to `0.33`.
- Bump MSRV to `1.88`.
- Drop Node.js 18 support.

### Performance

- Use element indexes for faster selector lookups on large documents.
- Use more efficient data structures for storing element styles.

## [0.18.0] - 2025-11-01

### Added

- `minify_css` option [#12](https://github.com/Stranger6667/css-inline/issues/12)

### Changed

- Bump MSRV to `1.80`
- Update `selectors` to `0.32`.

## [0.17.0] - 2025-07-26

### Added

- `keepAtRules` option to keep all "at-rules" (ones starting with `@`) inside a "style" element [#265](https://github.com/Stranger6667/css-inline/issues/265)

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
- Fallback to WASM when native bindings are missing.

### Fixed

- Expose `StylesheetCache` interface, `cache` config option, and `version` function.
- Ignored `!important` that has insignificant whitespace after it.

### Performance

- Use interned string to compare `style` element name.
- Only check the value suffix for `!important`.

## [0.15.0] - 2025-06-24

### Changed

- Bump MSRV to `1.71.1`.
- update `cssparser` to `0.35`.
- update `html5ever` to `0.31`.
- update `selectors` to `0.28`.

### Performance

- Slightly improve performance of HTML serialization.
- Avoid creating unused caches.

## [0.14.3] - 2024-11-14

### Added

- Packages for `win32-arm64-msvc`. [#397](https://github.com/Stranger6667/css-inline/issues/397)

### Fixed

- Prioritize `!important` rules when computing element styles. [#398](https://github.com/Stranger6667/css-inline/pull/398)

## [0.14.2] - 2024-11-11

### Changed

- Bump MSRV to `1.70`.

### Fixed

- Build on `linux-arm-gnueabihf`
- Replace double quotes when merging styles. [#392](https://github.com/Stranger6667/css-inline/issues/392)

## [0.14.1] - 2024-04-27

### Fixed

- Precedence of element styles over other styles. [#364](https://github.com/Stranger6667/css-inline/issues/364)

## [0.14.0] - 2024-04-01

### Added

- External stylesheet caching. [#314](https://github.com/Stranger6667/css-inline/issues/314)
- Inlining to HTML fragments. [#335](https://github.com/Stranger6667/css-inline/issues/335)

## [0.13.2] - 2024-03-25

### Changed

- Update `html5ever` to `0.27`.

### Fixed

- WASM package build. [#341](https://github.com/Stranger6667/css-inline/issues/341)

## [0.13.1] - 2024-03-12

### Added

- Packages for `aarch64-linux-android` & `arm-linux-androideabi`. [#336](https://github.com/Stranger6667/css-inline/issues/336)

### Fixed

- Error during loading the module on `x86_64-unknown-linux-musl`

## [0.13.0] - 2024-01-19

### Added

- Support for the `data-css-inline="keep"` attribute to enforce keeping the `style` tag.

### Fixed

- Lookups for previous / next siblings, affecting selectors like `nth-child`. [#324](https://github.com/Stranger6667/css-inline/issues/324)

### Performance

- Avoid using binary search on attributes.

## [0.12.1] - 2023-12-31

### Added

- Package for `aarch64-apple-darwin`.

### Changed

- Avoid loading additional dependencies for WASM resulting in ~6% module size reduction.

## [0.12.0] - 2023-12-28

- Initial public release

[Unreleased]: https://github.com/Stranger6667/css-inline/compare/javascript-v1.0.3...HEAD
[1.0.3]: https://github.com/Stranger6667/css-inline/compare/javascript-v1.0.2...javascript-v1.0.3
[1.0.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v1.0.1...javascript-v1.0.2
[1.0.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v1.0.0...javascript-v1.0.1
[1.0.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.29.1...javascript-v1.0.0
[0.29.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.29.0...javascript-v0.29.1
[0.29.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.28.0...javascript-v0.29.0
[0.28.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.27.0...javascript-v0.28.0
[0.27.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.26.0...javascript-v0.27.0
[0.26.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.25.0...javascript-v0.26.0
[0.25.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.24.0...javascript-v0.25.0
[0.24.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.23.2...javascript-v0.24.0
[0.23.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.23.1...javascript-v0.23.2
[0.23.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.23.0...javascript-v0.23.1
[0.23.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.22.1...javascript-v0.23.0
[0.22.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.22.0...javascript-v0.22.1
[0.22.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.21.2...javascript-v0.22.0
[0.21.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.21.1...javascript-v0.21.2
[0.21.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.21.0...javascript-v0.21.1
[0.21.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.20.2...javascript-v0.21.0
[0.20.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.20.1...javascript-v0.20.2
[0.20.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.20.0...javascript-v0.20.1
[0.20.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.19.2...javascript-v0.20.0
[0.19.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.19.1...javascript-v0.19.2
[0.19.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.19.0...javascript-v0.19.1
[0.19.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.18.0...javascript-v0.19.0
[0.18.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.17.0...javascript-v0.18.0
[0.17.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.16.0...javascript-v0.17.0
[0.16.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.15.0...javascript-v0.16.0
[0.15.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.14.3...javascript-v0.15.0
[0.14.3]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.14.2...javascript-v0.14.3
[0.14.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.14.1...javascript-v0.14.2
[0.14.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.14.0...javascript-v0.14.1
[0.14.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.13.2...javascript-v0.14.0
[0.13.2]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.13.1...javascript-v0.13.2
[0.13.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.13.0...javascript-v0.13.1
[0.13.0]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.12.1...javascript-v0.13.0
[0.12.1]: https://github.com/Stranger6667/css-inline/compare/javascript-v0.12.0...javascript-v0.12.1
