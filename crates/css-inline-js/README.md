# css-inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="npm" src="https://img.shields.io/npm/v/@css-inline/css-inline.svg?style=flat-square" height="20">](https://www.npmjs.com/package/@css-inline/css-inline)
[<img alt="codecov.io" src="https://img.shields.io/codecov/c/gh/Stranger6667/css-inline?logo=codecov&style=flat-square&token=tOzvV4kDY0" height="20">](https://app.codecov.io/github/Stranger6667/css-inline)

`css-inline` inlines CSS into HTML `style` attributes. Use it to prepare HTML emails or to embed HTML into third-party web pages.

It turns this HTML:

```html
<html><head><style>h1 { color:blue; }</style></head><body><h1>Big Text</h1></body></html>
```

into:

```html
<html><head></head><body><h1 style="color: blue;">Big Text</h1></body></html>
```

`css-inline` keeps whitespace text nodes from the input, so indented HTML stays indented in the output.

- Builds on Mozilla Servo components (`html5ever`, `cssparser`, `selectors`)
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Resolves external stylesheets (including local files)
- Optionally caches external stylesheets
- Works on Linux, Windows, macOS and Android
- Supports HTML5 & CSS3
- Tested on Node.js 22 & 24

## Playground

Try `css-inline` in the WebAssembly-powered [playground](https://css-inline.org/).

## Installation

### Node.js

Install with `npm`:

```shell
npm i @css-inline/css-inline
```

The package ships TypeScript types (`index.d.ts`).

npm installs a prebuilt binary for your platform, so you don't need Rust. Prebuilt targets:
`linux-x64-gnu`, `linux-x64-musl`, `linux-arm64-gnu`, `linux-arm64-musl`, `linux-arm-gnueabihf`,
`darwin-x64`, `darwin-arm64`, `win32-x64-msvc`, `win32-arm64-msvc`, `android-arm64`, `android-arm-eabi`.

## Usage

```javascript
import { inline } from "@css-inline/css-inline";
// CommonJS: const { inline } = require("@css-inline/css-inline");

const inlined = inline(
  "<html><head><style>h1 { color:red }</style></head><body><h1>Test</h1></body></html>",
);
// <html><head></head><body><h1 style="color: red;">Test</h1></body></html>
```

`inline` adds missing `html`, `head` and `body` tags, so the output is a complete HTML document.

`inlineFragment(html, css, options?)` inlines the `css` string into an HTML fragment. It never adds `<html>`, `<head>` or `<body>`; if the input has them, it keeps only their contents. Use `inline` to keep the full document structure:

```javascript
import { inlineFragment } from "@css-inline/css-inline";

const inlined = inlineFragment(
  "<main><h1>Hello</h1><section><p>who am i</p></section></main>",
  "p { color: red; } h1 { color: blue; }",
);
// <main><h1 style="color: blue;">Hello</h1><section><p style="color: red;">who am i</p></section></main>
```

### Configuration

Pass options as the second argument to `inline` or the third to `inlineFragment`.

- `styleTags`. What happens to `style` tags and their CSS: `"keep"` and `"remove"` keep or remove the tags without inlining, `"inline"` inlines and removes them. Default: `"inline"`
- `linkTags`. What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `"keep"` or `"remove"` for untrusted HTML. Default: `"keep"`
- `keepUninlinedCss`. Which CSS that was not inlined stays in the output: `"none"`, `"at_rules"` (such as `@media` or `@font-face`), `"used_at_rules"` (at-rules without the rules inside them that match no element), `"all"` (every rule that was not inlined, such as `a:hover`) or `"used"` (`"all"` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `extraCss` keep it in a new `style` tag at the end of `head`. Default: `"at_rules"`
- `minifyCss`. Remove trailing semicolons and spaces between properties and values. Default: `false`
- `baseUrl`. Base URL for relative stylesheet `link` hrefs. Use the `file://` scheme to load stylesheets from the filesystem; end directory URLs with `/` (`file:///path/to/styles/`), or `css-inline` resolves relative to the parent directory. Default: `null`
- `rewriteUrlsAgainst`. Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL. Default: `null`
- `extraCss`. Extra CSS to inline. Default: `null`
- `preallocateNodeCapacity`. **Advanced**. Number of HTML nodes to preallocate during parsing. Set it to your expected node count to avoid reallocations. Default: `32`
- `cssToAttributes`. Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it. Default: `false`
- `resolveCssVariables`. Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations. Default: `false`
- `mediaType`. Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when this option is unset. Default: `null`
- `keepClasses`. Keep `class` attributes in the output. When disabled, class selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keepIds`. Keep `id` attributes in the output. When disabled, id selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keepImportant`. Keep `!important` in declarations inlined from stylesheets. Default: `true`
- `templateSyntax`. Keep template code in these syntaxes as written, for HTML that a template engine renders after inlining: `"handlebars"`, `"jinja"` (also Django, Nunjucks, Twig, Liquid), `"erb"` (also EJS), `"php"`, `"blade"`, `"freemarker"`. Default: `null`
- `templateDelimiters`. Keep template code between these start and end delimiters as written, e.g. `[["{", "}"]]` for Smarty. Default: `null`

To skip inlining for a tag and keep its URLs as written by `rewriteUrlsAgainst`, add the `data-css-inline="ignore"` attribute:

```html
<html>
<head>
    <style>h1 { color:blue; }</style>
</head>
<body>
    <!-- The tag below won't receive additional styles -->
    <h1 data-css-inline="ignore">Big Text</h1>
</body>
</html>
```

The same attribute on a `link` or `style` tag excludes its styles:

```html
<head>
  <!-- Styles below are ignored -->
  <style data-css-inline="ignore">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To keep a `style` tag in the output, add `data-css-inline="keep"`. Use it to keep `@media` queries for responsive emails in separate `style` tags.
`css-inline` keeps such tags even when `styleTags` removes `style` tags.

```html
<head>
  <!-- Styles below are not removed -->
  <style data-css-inline="keep">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

At-rules cannot be inlined into HTML, so `css-inline` keeps them in their `style` tags and inlines the remaining styles.
Set `keepUninlinedCss: "none"` to remove them.

```html
<head>
  <!-- "color: blue" goes into <h1> and @media stays in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

With `minifyCss: true`, `css-inline` removes trailing semicolons and spaces between properties and values in inlined styles.

```html
<head>
  <!-- With minifyCss: true, <h1> gets style="color:blue;font-weight:bold" -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To inline many documents with the same options, create one `CssInliner` and reuse it. It parses `extraCss` once and keeps its stylesheet cache across calls:

```javascript
import { CssInliner } from "@css-inline/css-inline";

const inliner = new CssInliner({
  extraCss: "h1 { color: blue; }",
  linkTags: "inline",
  // LRU cache for external stylesheets; holds up to 5 of them
  cache: { size: 5 },
});
const inlined = inliner.inline(html);
const fragment = inliner.inlineFragment("<h1>Hello</h1>", "h1 { margin: 0; }");
```

`CssInliner` takes the options above plus `cache`, an LRU cache for external stylesheets keyed by resolved URL. `size` is the number of stylesheets to keep and must be greater than zero. Default: `null`

`baseUrl` and `cache` apply only with `linkTags: "inline"`; with any other `linkTags`, inlining throws an error with code `UnusedLoadingOptions`.

`CssInliner` has `inline`, `inlineFragment`, `inlineMany`, `inlineManyFragments`, `inlineAsync` and `inlineFragmentAsync` methods that take the same arguments as the functions, without options.

`inlineMany(htmls, options?)` and `inlineManyFragments(htmls, css, options?)` inline several documents in parallel and return the results in input order. `inlineManyFragments` applies one `css` string to every fragment:

```javascript
import { inlineManyFragments } from "@css-inline/css-inline";

const inlined = inlineManyFragments(
  ["<h1>Hello</h1>", "<p>World</p>"],
  "h1 { color: blue; } p { margin: 0; }",
);
```

`inline` and `inlineFragment` are synchronous. `css-inline` fetches remote stylesheets with a blocking HTTP request, so the call blocks the event loop until the fetch completes.
`inlineAsync` and `inlineFragmentAsync` take the same arguments and return a `Promise`. They load all external stylesheets concurrently, off the event loop:

```typescript
import { inlineAsync } from "@css-inline/css-inline";

const inlined = await inlineAsync(html, {
  linkTags: "inline",
  baseUrl: "https://example.com/",
});
```

`link` tags are kept and not loaded unless `linkTags` is `"inline"`.

### Errors

`inline` and `inlineFragment` throw an `Error`, and `inlineAsync` and `inlineFragmentAsync` reject with the same `Error`. Its `code` property names the failure:

- `MissingStylesheet`: a stylesheet file does not exist
- `Io`: a stylesheet file cannot be read
- `Network`: a remote stylesheet cannot be loaded
- `InvalidUrl`: invalid `baseUrl` or `rewriteUrlsAgainst`
- `UnusedLoadingOptions`: `baseUrl` or `cache` is set while `linkTags` is not `"inline"`

```javascript
try {
  inline('<link href="missing.css" rel="stylesheet">');
} catch (error) {
  if (error.code === "MissingStylesheet") {
    console.log(error.message); // Missing stylesheet file: missing.css
  }
}
```

## WebAssembly

`@css-inline/css-inline-wasm` runs `css-inline` in browsers. It is built with `wasm-bindgen`.

```html
<iframe id="output"></iframe>
<script src="https://unpkg.com/@css-inline/css-inline-wasm"></script>
<script>
  // `initWasm` is async: wait for it before calling `inline`
  cssInline.initWasm(fetch('https://unpkg.com/@css-inline/css-inline-wasm/index_bg.wasm')).then(() => {
    const inlinedHtml = cssInline.inline(`<html>
  <head>
    <style>h1 { color:blue; }</style>
  </head>
  <body>
    <h1>Big Text</h1>
  </body>
</html>`);
    document.getElementById('output').srcdoc = inlinedHtml;
  });
</script>
```

**NOTE**: The WASM module loads remote stylesheets only through the async `inlineAsync` and `inlineFragmentAsync`, cannot read the filesystem, and has no `cache` option. See [its README](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline-js/wasm/README.md) for npm install, Node.js setup and `link` tag handling. The unpkg URLs above load the latest release; pin a version (`@css-inline/css-inline-wasm@0.29.1`) to match your installed package.

## Migrating from 0.29

| 0.29                                                      | Replacement                               |
|-----------------------------------------------------------|-------------------------------------------|
| `inlineStyleTags: false`                                  | `styleTags: "remove"`                     |
| `inlineStyleTags: false, keepStyleTags: true`             | `styleTags: "keep"`                       |
| `keepStyleTags: true`                                     | `keepUninlinedCss: "all"`                 |
| `removeInlinedSelectors: true`                            | `keepUninlinedCss: "all"`                 |
| `removeInlinedSelectors: true, removeUnusedAtRules: true` | `keepUninlinedCss: "used"`                |
| `keepAtRules: false` (default)                            | `keepUninlinedCss: "none"`                |
| `keepAtRules: true`                                       | `keepUninlinedCss: "at_rules"`            |
| `keepAtRules: true, removeUnusedAtRules: true`            | `keepUninlinedCss: "used_at_rules"`       |
| `loadRemoteStylesheets: true` (default)                   | `linkTags: "inline"`                      |
| `loadRemoteStylesheets: false`                            | `linkTags: "remove"`                      |
| `loadRemoteStylesheets: false, keepLinkTags: true`        | `linkTags: "keep"`                        |
| `applyWidthAttributes: true, applyHeightAttributes: true` | `cssToAttributes: true`                   |
| `UnsupportedFragmentOption` error code                    | Not needed: fragments accept every option |

## Migrating from juice

```typescript
// juice
import juice from "juice";

juice(html);
juice.inlineContent(html, css);

// css-inline
import { inline, inlineFragment } from "@css-inline/css-inline";

inline(html, {
  keepUninlinedCss: "all",
  cssToAttributes: true,
  resolveCssVariables: true,
});
inlineFragment(html, css, { styleTags: "keep" });
```

"Not needed" means `css-inline` already behaves that way. "No equivalent" means it has no such feature.

| `juice`                                                                    | `css-inline`                                                                   |
|----------------------------------------------------------------------------|--------------------------------------------------------------------------------|
| `extraCss`                                                                 | `extraCss`                                                                     |
| `applyStyleTags: false`                                                    | `styleTags: "remove"`                                                          |
| `removeStyleTags: false`                                                   | No equivalent: `keepUninlinedCss: "all"` keeps only the rules not inlined      |
| `removeInlinedSelectors: true`                                             | `keepUninlinedCss: "all"`                                                      |
| `preserveMediaQueries`, `preserveFontFaces`, `preserveKeyFrames` (default) | `keepUninlinedCss: "at_rules"`                                                 |
| `preservePseudos` (default)                                                | `keepUninlinedCss: "all"` keeps every rule it could not inline                 |
| `applyWidthAttributes`, `applyHeightAttributes` (default)                  | `cssToAttributes: true`                                                        |
| `resolveCSSVariables` (default)                                            | `resolveCssVariables: true`                                                    |
| `preserveImportant: true`                                                  | Not needed: `!important` is always kept                                        |
| `preserveImportant: false` (default)                                       | No equivalent                                                                  |
| `applyAttributesTableElements` (default): `bgcolor`, `align`, `valign`     | `cssToAttributes: true`, without `background` and `align` on `table`           |
| `juiceResources`, `juiceFile` with `webResources.relativeTo`               | `linkTags: "inline", baseUrl: "file:///path/to/styles/"`                       |
| `juice.codeBlocks` (`{{ }}`, `<% %>`)                                      | No equivalent                                                                  |
| `inlinePseudoElements`                                                     | No equivalent                                                                  |
| `inlineDuplicateProperties`                                                | No equivalent                                                                  |
| `xmlMode`                                                                  | No equivalent                                                                  |
| `<style data-embed>`                                                       | No equivalent: `data-css-inline="keep"` keeps the tag but still inlines it     |

Behaviour differences:

- `inline` always returns a full document. Use `inlineFragment` for fragments.
- Nested CSS rules (`.card { & .title { ... } }`) are not inlined.
- `css-inline` keeps `link` tags without loading them by default. Set `linkTags: "inline"` to load them.

## Migrating from inline-css

```typescript
// inline-css
import inlineCss from "inline-css";

const inlined = await inlineCss(html, { url: "file:///path/to/templates/" });

// css-inline
import { inline } from "@css-inline/css-inline";

const inlined = inline(html, {
  linkTags: "inline",
  baseUrl: "file:///path/to/templates/",
});
```

| `inline-css`                 | `css-inline`                                                               |
|------------------------------|----------------------------------------------------------------------------|
| `url` (required)             | `baseUrl` with `linkTags: "inline"`, needed only for relative `link` hrefs |
| `extraCss`                   | `extraCss`                                                                 |
| `applyStyleTags: false`      | `styleTags: "remove"`                                                      |
| `applyLinkTags: false`       | `linkTags: "remove"`                                                       |
| `removeStyleTags: false`     | No equivalent: `keepUninlinedCss: "all"` keeps only the rules not inlined  |
| `removeLinkTags: false`      | No equivalent: `linkTags: "keep"` keeps the tag without loading it         |
| `preserveMediaQueries: true` | `keepUninlinedCss: "at_rules"`                                             |
| `applyWidthAttributes: true` | `cssToAttributes: true` (`table`, `td`, `th`, `img` only)                  |
| `removeHtmlSelectors: true`  | `keepClasses: false, keepIds: false`                                       |
| `applyTableAttributes: true` | `cssToAttributes: true`, without `nowrap` and the `0` table defaults       |
| `codeBlocks`                 | No equivalent                                                              |
| `<style data-embed>`         | No equivalent: `data-css-inline="keep"` keeps the tag but still inlines it |

`inline` is synchronous. `inlineAsync` takes the same arguments and returns a `Promise`.

## Performance

Native `css-inline` runs 5.73x to 113.11x faster than `juice` and `inline-css` on the cases below. The WASM build runs 1.42x to 1.68x slower than native.

|             | Size    | `css-inline`| `css-inline-wasm`    | `juice`                 | `inline-css`            |
|-------------|---------|-------------|----------------------|-------------------------|-------------------------|
| Basic       | 230 B   | 8.57 µs     | 12.12 µs (**1.42x**) | 81.14 µs (**9.47x**)    | 74.92 µs (**8.75x**)    |
| Realistic-1 | 8.58 KB | 128.62 µs   | 216.59 µs (**1.68x**)| 736.38 µs (**5.73x**)   | 985.22 µs (**7.66x**)   |
| Realistic-2 | 4.30 KB | 80.14 µs    | 117.98 µs (**1.47x**)| 828.50 µs (**10.34x**)  | 781.25 µs (**9.75x**)   |
| GitHub page | 1.81 MB | 20.71 ms    | 30.87 ms (**1.49x**) | 2.34 s (**113.11x**)    | ERROR                   |

`inline-css` fails on the GitHub page because it cannot parse its CSS: `Error: Unexpected } (line 193, char 13771)`.

Inputs come from [`benchmarks/benchmarks.json`](https://github.com/Stranger6667/css-inline/blob/master/benchmarks/benchmarks.json): "Basic" is `simple`, "Realistic-1" and "Realistic-2" are `big_email_1` and `big_email_2`, "GitHub page" is `big_page`.
Ratios are relative to `css-inline`.

[`benches/bench.ts`](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline-js/benches/bench.ts) runs the suite with `benny` (mean time; `css-inline 0.28.0`, `juice 12.2.8`, `inline-css 4.0.3`), built with stable `rustc 1.100` on Node.js `v24.18.0`, Ryzen 9 9950X.

## License

Licensed under the [MIT license](https://opensource.org/licenses/MIT).
