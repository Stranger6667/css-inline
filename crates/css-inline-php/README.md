# css_inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="codecov.io" src="https://img.shields.io/codecov/c/gh/Stranger6667/css-inline?logo=codecov&style=flat-square&token=tOzvV4kDY0" height="20">](https://app.codecov.io/github/Stranger6667/css-inline)

`css_inline` inlines CSS into HTML `style` attributes. Use it to prepare HTML emails or to embed HTML into third-party web pages.

It turns this HTML:

```html
<html>
  <head>
    <style>h1 { color:blue; }</style>
  </head>
  <body>
    <h1>Big Text</h1>
  </body>
</html>
```

into:

```html
<html>
  <head></head>
  <body>
    <h1 style="color: blue;">Big Text</h1>
  </body>
</html>
```

- Uses HTML and CSS parsing components from Mozilla's Servo project
- 4-746x faster than `css-to-inline-styles` and `emogrifier` ([benchmarks](#performance))
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Resolves external stylesheets (including local files)
- Caches external stylesheets (opt-in)
- Processes multiple documents in parallel
- Works on Linux, macOS and Windows
- Supports HTML5 & CSS3

## Playground

Try `css-inline` in the WebAssembly [playground](https://css-inline.org/).

## Installation

Install the extension with [PIE](https://github.com/php/pie):

```shell
pie install css-inline/css-inline
```

PIE downloads a prebuilt binary for PHP 8.2 - 8.5, thread-safe or not, on Linux (x86_64 and arm64, glibc), macOS (x86_64 and arm64) and Windows (x86_64), and enables the extension.

Check that PHP loads it:

```shell
php -m | grep css_inline
```

For IDE completion and static analysis, add [the stubs](https://raw.githubusercontent.com/Stranger6667/css-inline/php-v0.29.1/crates/css-inline-php/stubs/css_inline.php) to your project and list them under PHPStan's `scanFiles`.

### Building from source

On other platforms, build the extension from source.

Requirements:
- PHP 8.2 or higher
- Rust toolchain
- PHP development headers and `php-config` (for example, the `php-dev` package on Debian/Ubuntu)
- `libclang`, which `ext-php-rs` uses to generate PHP bindings
- Linux or macOS

Build the extension:

```shell
git clone https://github.com/Stranger6667/css-inline.git
cd css-inline/crates/css-inline-php
cargo build --release
```

Copy the compiled extension to your PHP extensions directory:

```shell
# Linux
cp ../../target/release/libcss_inline_php.so $(php-config --extension-dir)/css_inline.so

# macOS
cp ../../target/release/libcss_inline_php.dylib $(php-config --extension-dir)/css_inline.so
```

Enable the extension in your `php.ini` (`php --ini` shows its location):

```ini
extension=css_inline
```

Check that PHP loads it:

```shell
php -m | grep css_inline
```

## Usage

```php
<?php

$html = <<<HTML
<html>
<head>
    <style>h1 { color:blue; }</style>
</head>
<body>
    <h1>Big Text</h1>
</body>
</html>
HTML;

$inlined = CssInline\inline($html);
// HTML becomes:
// <html>
// <head></head>
// <body>
//     <h1 style="color: blue;">Big Text</h1>
// </body>
// </html>
```

`CssInline\inline` adds missing `html`, `head` and `body` tags, so the output is a complete HTML document.

To inline CSS into an HTML fragment, pass the fragment and the CSS to `CssInline\inlineFragment`. It returns a fragment without adding `html`, `head` or `body` tags. If the input contains these tags, the output keeps only their contents. To get a full document, use `CssInline\inline`:

```php
<?php

$fragment = <<<HTML
<main>
<h1>Hello</h1>
<section>
<p>who am i</p>
</section>
</main>
HTML;

$css = <<<CSS
p {
    color: red;
}
h1 {
    color: blue;
}
CSS;

$inlined = CssInline\inlineFragment($fragment, $css);
// HTML becomes:
// <main>
// <h1 style="color: blue;">Hello</h1>
// <section>
// <p style="color: red;">who am i</p>
// </section>
// </main>
```

`CssInline\inlineMany` and `CssInline\inlineManyFragments` process several documents in parallel and return the results with the keys of the input array, in the same order:

```php
<?php

$results = CssInline\inlineMany([
    '<html><head><style>h1 { color:blue; }</style></head><body><h1>One</h1></body></html>',
    '<html><head><style>h1 { color:red; }</style></head><body><h1>Two</h1></body></html>',
]);

// The same CSS applies to every fragment
$fragments = CssInline\inlineManyFragments(['<h1>One</h1>', '<h1>Two</h1>'], 'h1 { color:blue; }');
```

Both functions run on a Rust thread pool, so the speedup depends on the number of CPU cores. If any input fails, the whole call throws `CssInline\InlineError`.

### Errors

Every error thrown by inlining is a `CssInline\InlineError`, a subclass of `\Exception`. Catch a subclass to handle one kind of failure:

- `CssInline\MissingStylesheetError`: a stylesheet file does not exist
- `CssInline\IoError`: a stylesheet file cannot be read
- `CssInline\NetworkError`: a remote stylesheet cannot be loaded
- `CssInline\InvalidUrlError`: invalid `baseUrl` or `rewriteUrlsAgainst`, thrown by the `CssInliner` constructor

Inlining throws `\ValueError` when `baseUrl` or `cache` is set without `linkTags: 'inline'`.

```php
<?php

use CssInline\InlineError;
use CssInline\MissingStylesheetError;

try {
    $inlined = CssInline\inline($html);
} catch (MissingStylesheetError $e) {
    echo $e->getMessage();
} catch (InlineError $e) {
    echo $e->getMessage();
}
```

### Configuration

Pass options to the `CssInliner` constructor as named arguments: backward compatibility covers option names, not their positions. It has the same methods as the functions above: `inline`, `inlineFragment`, `inlineMany` and `inlineManyFragments`.

```php
<?php

use CssInline\CssInliner;

$inliner = new CssInliner(keepUninlinedCss: 'at_rules');
$inliner->inline($html);
```

Reuse one instance across calls: it parses `extraCss` once and shares its stylesheet cache.

- `styleTags`. What happens to `style` tags and their CSS: `'keep'` and `'remove'` keep or remove the tags without inlining, `'inline'` inlines and removes them. Default: `'inline'`
- `linkTags`. What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `'keep'` or `'remove'` for untrusted HTML. Default: `'keep'`
- `keepUninlinedCss`. Which CSS that was not inlined stays in the output: `'none'`, `'at_rules'` (such as `@media` or `@font-face`), `'used_at_rules'` (at-rules without the rules inside them that match no element), `'all'` (every rule that was not inlined, such as `a:hover`) or `'used'` (`'all'` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `extraCss` keep it in a new `style` tag at the end of `head`. Default: `'at_rules'`
- `minifyCss`. Remove trailing semicolons and spaces between properties and values. Default: `false`
- `baseUrl`. Base URL for relative stylesheet `link` hrefs. Use the `file://` scheme to load stylesheets from the filesystem. Default: `null`
- `rewriteUrlsAgainst`. Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL. Default: `null`
- `cache`. Cache for external stylesheets, for example `new CssInline\StylesheetCache(size: 5)`. Default: `null`
- `extraCss`. Extra CSS to inline. Default: `null`
- `preallocateNodeCapacity`. **Advanced**. Number of HTML nodes to preallocate during parsing. Set it near your document's node count to avoid reallocations. Default: `32`
- `cssToAttributes`. Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it. Default: `false`
- `resolveCssVariables`. Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations. Default: `false`
- `mediaType`. Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when this option is unset. Default: `null`
- `keepClasses`. Keep `class` attributes in the output. When disabled, class selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keepIds`. Keep `id` attributes in the output. When disabled, id selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keepImportant`. Keep `!important` in declarations inlined from stylesheets. Default: `true`
- `templateSyntax`. Keep template code in these syntaxes as written, for HTML that PHP or a template engine renders after inlining: `'php'`, `'blade'`, `'jinja'` (also Twig), `'handlebars'`, `'erb'`, `'freemarker'`. Default: `null`
- `templateDelimiters`. Keep template code between these start and end delimiters as written, e.g. `[['{', '}']]` for Smarty or Latte. Default: `null`

`baseUrl` and `cache` apply only with `linkTags: 'inline'`; with any other `linkTags`, inlining throws `\ValueError`.

To skip CSS inlining for an HTML tag and keep its URLs as written by `rewriteUrlsAgainst`, add the `data-css-inline="ignore"` attribute to it:

```html
<head>
  <style>h1 { color:blue; }</style>
</head>
<body>
  <!-- The tag below won't receive additional styles -->
  <h1 data-css-inline="ignore">Big Text</h1>
</body>
```

The same attribute on a `link` or `style` tag makes `css_inline` skip its CSS:

```html
<head>
  <!-- Styles below are ignored -->
  <style data-css-inline="ignore">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To keep a `style` tag in the output, add the `data-css-inline="keep"` attribute.
Use it to keep `@media` queries for responsive emails in separate `style` tags.
The tag stays even when `styleTags` removes `style` tags.

```html
<head>
  <!-- Styles below are not removed -->
  <style data-css-inline="keep">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

A `style` attribute cannot hold at-rules, so `css_inline` inlines regular rules and keeps at-rules, such as `@media` queries, in their `style` tags.
Set `keepUninlinedCss: 'none'` to remove them.

```html
<head>
  <!-- "color: blue" goes into the <h1> style attribute and @media stays in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

With `minifyCss: true`, `css_inline` removes trailing semicolons and spaces between properties and values in inlined styles.

```html
<head>
  <!-- With minifyCss: true, the <h1> gets `style="color:blue;font-weight:bold"` -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To load stylesheets from the filesystem, set `linkTags: 'inline'` and use the `file://` scheme in `baseUrl`.
An absolute directory takes three slashes: `file:///var/www/styles/`.
`css_inline` also accepts two slashes for a path relative to the working directory of the PHP process.
Standard URL parsing would read `styles` in `file://styles/email/` as a host name. `css_inline` treats it as the relative path `styles/email/` on purpose:

```php
<?php

use CssInline\CssInliner;

// Absolute path
$inliner = new CssInliner(linkTags: 'inline', baseUrl: "file:///var/www/styles/email/");

// Relative to the working directory (non-standard)
$inliner = new CssInliner(linkTags: 'inline', baseUrl: "file://styles/email/");
$inliner->inline($html);
```

To avoid repeated network requests, cache external stylesheets. `size` sets the maximum number of cached stylesheets. A size of zero throws `\ValueError`. When the cache is full, it evicts the least recently used stylesheet:

```php
<?php

use CssInline\CssInliner;
use CssInline\StylesheetCache;

$inliner = new CssInliner(
    linkTags: 'inline',
    cache: new StylesheetCache(size: 5)
);
$inliner->inline($html);
```

Caching is disabled by default.

## Migrating from 0.29

The removed `CssInliner` parameters and their replacements:

| 0.29                                                      | Replacement                               |
|-----------------------------------------------------------|-------------------------------------------|
| `inlineStyleTags: false`                                  | `styleTags: 'remove'`                     |
| `inlineStyleTags: false, keepStyleTags: true`             | `styleTags: 'keep'`                       |
| `keepStyleTags: true`                                     | `keepUninlinedCss: 'all'`                 |
| `removeInlinedSelectors: true`                            | `keepUninlinedCss: 'all'`                 |
| `removeInlinedSelectors: true, removeUnusedAtRules: true` | `keepUninlinedCss: 'used'`                |
| `keepAtRules: false` (default)                            | `keepUninlinedCss: 'none'`                |
| `keepAtRules: true`                                       | `keepUninlinedCss: 'at_rules'`            |
| `keepAtRules: true, removeUnusedAtRules: true`            | `keepUninlinedCss: 'used_at_rules'`       |
| `loadRemoteStylesheets: true` (default)                   | `linkTags: 'inline'`                      |
| `loadRemoteStylesheets: false`                            | `linkTags: 'remove'`                      |
| `loadRemoteStylesheets: false, keepLinkTags: true`        | `linkTags: 'keep'`                        |
| `applyWidthAttributes: true, applyHeightAttributes: true` | `cssToAttributes: true`                   |
| `CssInline\UnsupportedFragmentOptionError`                | Not needed: fragments accept every option |

## Migrating from emogrifier

```php
// emogrifier
use Pelago\Emogrifier\CssInliner;

CssInliner::fromHtml($html)->inlineCss($css)->render();
CssInliner::fromHtml($html)->inlineCss($css)->renderBodyContent();

// css_inline
(new CssInline\CssInliner(extraCss: $css, keepUninlinedCss: 'all'))->inline($html);
CssInline\inlineFragment($html, $css);
```

"Not needed" means `css_inline` already behaves that way. "No equivalent" means it has no such feature.

| `emogrifier`                                                              | `css_inline`                                                                                  |
|---------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------|
| `inlineCss($css)`                                                         | `extraCss: $css`                                                                              |
| `renderBodyContent()`                                                     | `CssInline\inlineFragment($html, $css)`                                                       |
| `disableStyleBlocksParsing()`                                             | `styleTags: 'keep'`                                                                           |
| `disableInlineStyleAttributesParsing()`                                   | No equivalent                                                                                 |
| `@media` rules kept in a `style` tag (default)                            | Not needed                                                                                    |
| `addAllowedMediaType()`, `removeAllowedMediaType()`                       | No equivalent: `keepUninlinedCss: 'at_rules'` keeps every `@media` rule                       |
| `:hover` and other rules it cannot inline kept in a `style` tag (default) | `keepUninlinedCss: 'all'` keeps every rule it could not inline                                |
| `addExcludedSelector()`                                                   | `data-css-inline="ignore"` on the excluded elements                                           |
| `addExcludedCssSelector()`                                                | No equivalent                                                                                 |
| `setDebug(true)`                                                          | No equivalent                                                                                 |
| `getMatchingUninlinableSelectors()`                                       | No equivalent                                                                                 |
| `!important` removed from inlined styles                                  | No equivalent: `!important` is always kept                                                    |
| `HtmlNormalizer`                                                          | `CssInline\inline` adds missing `html`, `head` and `body` tags, not a doctype                 |
| `CssVariableEvaluator::evaluateVariables()`                               | `resolveCssVariables: true`                                                                   |
| `CssToAttributeConverter`: `width`, `height`                              | `cssToAttributes: true` (`table`, `td`, `th`, `img` only)                                     |
| `CssToAttributeConverter`: `bgcolor`, `align`, `cellspacing`, `border`    | `cssToAttributes: true` (`bgcolor` from `background-color` only)                              |
| `HtmlPruner::removeElementsWithDisplayNone()`                             | No equivalent                                                                                 |
| `HtmlPruner::removeRedundantClassesAfterCssInlined()`                     | `keepClasses: false` removes every `class` attribute                                          |

Behaviour differences:

- CSS passed in `extraCss` or to `inlineFragment` overrides `style` tag rules of the same specificity. In `emogrifier`, `style` tags override the CSS passed to `inlineCss`.
- `css_inline` keeps `link` tags without loading their stylesheets by default. Set `linkTags: 'inline'` to load them, only for trusted HTML.
- `css_inline` takes and returns strings. Serialize a `DOMDocument` with `saveHTML()` before inlining.

## Migrating from css-to-inline-styles

```php
// css-to-inline-styles
use TijsVerkoyen\CssToInlineStyles\CssToInlineStyles;

(new CssToInlineStyles())->convert($html, $css);

// css_inline
(new CssInline\CssInliner(extraCss: $css, keepUninlinedCss: 'all'))->inline($html);
```

| `css-to-inline-styles`                      | `css_inline`                                                              |
|---------------------------------------------|---------------------------------------------------------------------------|
| `convert($html, $css)`                      | `extraCss: $css`                                                          |
| `style` tags kept (default)                 | No equivalent: `keepUninlinedCss: 'all'` keeps only the rules not inlined |
| `inlineCssOnElement()`, `getInlineStyles()` | No equivalent                                                             |

Behaviour differences:

- Stylesheet `!important` declarations override the `style` attribute and keep `!important` in the output. In `css-to-inline-styles`, the `style` attribute always wins.
- `css_inline` keeps `link` tags without loading their stylesheets by default. Set `linkTags: 'inline'` to load them, only for trusted HTML.

## Performance

`css_inline` is 4-746x faster than `css-to-inline-styles` and `emogrifier` on the inputs below:

|                   | Size    | `css_inline 1.0.0`  | `css-to-inline-styles 2.4.0` | `emogrifier 8.3.0`     |
|-------------------|---------|---------------------|------------------------------|------------------------|
| Simple            | 230 B   | 5.27 µs             | 27.37 µs (**5.20x**)         | 166.88 µs (**31.70x**) |
| Realistic email 1 | 8.58 KB | 67.81 µs            | 283.64 µs (**4.18x**)        | 676.80 µs (**9.98x**)  |
| Realistic email 2 | 4.30 KB | 49.34 µs            | 590.24 µs (**11.96x**)       | 2.55 ms (**51.68x**)   |
| GitHub Page       | 1.81 MB | 11.78 ms            | 6.36 s (**539.79x**)†        | 8.79 s (**746.03x**)†  |

† Timed outside phpbench: median of 5 runs. `css-to-inline-styles` needs a higher `pcre.backtrack_limit` on this page; with the default it applies no styles. At 10 iterations of 100 revolutions, `composer bench` would spend hours on these cells, so it skips them.

The benchmark code lives in [`crates/css-inline-php/benchmarks/InlineBench.php`](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline-php/benchmarks/InlineBench.php). It reads the `simple`, `big_email_1`, `big_email_2` and `big_page` inputs from [`benchmarks/benchmarks.json`](https://github.com/Stranger6667/css-inline/blob/master/benchmarks/benchmarks.json).
To reproduce, build the extension, then run `composer install` and `composer bench` in `crates/css-inline-php` (phpbench, 10 iterations of 100 revolutions each; the table shows the median iteration).
Measured with stable `rustc 1.100` on PHP `8.5.12`, Ryzen 9 9950X.

## Further reading

These articles explain how this library was built and how it works:

- [Rust crate](https://dygalo.dev/blog/rust-for-a-pythonista-2/)
- [Python bindings](https://dygalo.dev/blog/rust-for-a-pythonista-3/)

## License

`css_inline` uses the [MIT license](https://opensource.org/licenses/MIT).
