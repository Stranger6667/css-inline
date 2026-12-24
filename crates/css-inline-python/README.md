# css_inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="pypi" src="https://img.shields.io/pypi/v/css_inline.svg?style=flat-square" height="20">](https://pypi.org/project/css_inline/)
[<img alt="versions" src="https://img.shields.io/pypi/pyversions/css_inline.svg?style=flat-square" height="20">](https://pypi.org/project/css_inline/)
[<img alt="license" src="https://img.shields.io/pypi/l/css_inline.svg?style=flat-square" height="20">](https://opensource.org/licenses/MIT)
[<img alt="codecov.io" src="https://img.shields.io/codecov/c/gh/Stranger6667/css-inline?logo=codecov&style=flat-square&token=tOzvV4kDY0" height="20">](https://app.codecov.io/github/Stranger6667/css-inline)

`css_inline` is a high-performance library for inlining CSS into HTML 'style' attributes.

Use it to prepare HTML emails or to embed HTML into third-party web pages.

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
<html><head>

  </head>
  <body>
    <h1 style="color: blue;">Big Text</h1>

</body></html>
```

- Uses components from Mozilla's Servo project
- 21x to 1052x faster than `premailer`, the fastest Python alternative (see [Performance](#performance))
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Resolves external stylesheets (including local files)
- Caches external stylesheets (opt-in)
- Processes multiple documents in parallel
- Works on Linux, Windows, macOS and in the browser via Pyodide
- Supports HTML5 & CSS3
- Tested on CPython 3.11, 3.12, 3.13, 3.14, 3.15 and PyPy 3.11.

## Playground

Try `css-inline` in the WebAssembly-powered [playground](https://css-inline.org/).

## Installation

Install with `pip`:

```shell
pip install css_inline
```

The PyPI name is `css-inline`; `pip` accepts `css_inline` too. Import it as `css_inline`.

PyPI ships pre-compiled wheels for:

- Linux (glibc and musl): x86_64, aarch64, armv7, riscv64; glibc also i686
- macOS: x86_64, arm64
- Windows: x64, x86, arm64
- PyPy 3.11: Linux x86_64 and aarch64, macOS x86_64

On other platforms, `pip` builds the package from source, which requires Rust 1.88 or newer.

## Usage

```python
import css_inline

HTML = """<html>
<head>
    <style>h1 { color:blue; }</style>
</head>
<body>
    <h1>Big Text</h1>
</body>
</html>"""

inlined = css_inline.inline(HTML)
# <html><head>
#
# </head>
# <body>
#     <h1 style="color: blue;">Big Text</h1>
#
# </body></html>
```

`inline` adds missing `html`, `head` and `body` tags, so the output is a complete HTML document.

To inline CSS into an HTML fragment, use `inline_fragment(html, css)`. Both arguments are required; `css` holds the stylesheet to apply. The output stays a fragment: no `<html>`, `<head>` or `<body>` wrapper. Use `inline` for full documents:

```python
FRAGMENT = """<main>
<h1>Hello</h1>
<section>
<p>who am i</p>
</section>
</main>"""

CSS = """
p {
    color: red;
}

h1 {
    color: blue;
}
"""

inlined = css_inline.inline_fragment(FRAGMENT, CSS)
# <main>
# <h1 style="color: blue;">Hello</h1>
# <section>
# <p style="color: red;">who am i</p>
# </section>
# </main>
```

To inline many documents at once, use `inline_many` or `inline_many_fragments`.
Both take an iterable of strings, process them in parallel and return a list of strings in input order.
`inline_many_fragments` applies one `css` string to every fragment.
`CSSInliner` has the same two methods.

```python
import css_inline

css_inline.inline_many(["<...>", "<...>"])
css_inline.inline_many_fragments(["<h1>a</h1>", "<p>b</p>"], "h1 { color: blue; } p { color: red; }")
```

`inline_many` processes inputs in parallel on a Rust thread pool ([Rayon](https://github.com/rayon-rs/rayon)), so you don't need `multiprocessing`.
The speedup scales with the number of CPU cores.

### Configuration

Pass options to the `CSSInliner` class:

```python
import css_inline

inliner = css_inline.CSSInliner(keep_uninlined_css="none")
inliner.inline("...")
```

Reuse one instance across calls: it parses `extra_css` once and shares its stylesheet cache.

- `style_tags`. What happens to `style` tags and their CSS: `"keep"` and `"remove"` keep or remove the tags without inlining, `"inline"` inlines and removes them. Default: `"inline"`
- `link_tags`. What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `"keep"` or `"remove"` for untrusted HTML. Default: `"keep"`
- `keep_uninlined_css`. Which CSS that was not inlined stays in the output: `"none"`, `"at_rules"` (such as `@media` or `@font-face`), `"used_at_rules"` (at-rules without the rules inside them that match no element), `"all"` (every rule that was not inlined, such as `a:hover`) or `"used"` (`"all"` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `extra_css` keep it in a new `style` tag at the end of `head`. Default: `"at_rules"`
- `minify_css`. Remove trailing semicolons and spaces between properties and values. Default: `False`
- `base_url`. Base URL for relative stylesheet `link` hrefs. Use the `file://` scheme to load stylesheets from the filesystem. Default: `None`
- `rewrite_urls_against`. Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL. Default: `None`
- `cache`. Cache for external stylesheets, for example `StylesheetCache(size=5)`. Default: `None`
- `extra_css`. Extra CSS to inline. Default: `None`
- `preallocate_node_capacity`. **Advanced**. Number of HTML nodes to preallocate during parsing. Set it to your expected node count to avoid reallocations. Default: `32`
- `css_to_attributes`. Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it. Default: `False`
- `resolve_css_variables`. Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations. Default: `False`
- `media_type`. Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when this option is unset. Default: `None`
- `keep_classes`. Keep `class` attributes in the output. When disabled, class selectors in kept `<style>` blocks and at-rules match nothing. Default: `True`
- `keep_ids`. Keep `id` attributes in the output. When disabled, id selectors in kept `<style>` blocks and at-rules match nothing. Default: `True`
- `keep_important`. Keep `!important` in declarations inlined from stylesheets. Default: `True`
- `template_syntax`. Keep template code in these syntaxes as written, for HTML that a template engine renders after inlining: `"handlebars"`, `"jinja"` (also Django, Nunjucks, Twig, Liquid), `"erb"` (also EJS), `"php"`, `"blade"`, `"freemarker"`. Default: `None`
- `template_delimiters`. Keep template code between these start and end delimiters as written, e.g. `[("{", "}")]` for Smarty. Default: `None`

`base_url` and `cache` apply only with `link_tags="inline"`; with any other `link_tags`, inlining raises `InlineError`.

To skip CSS inlining for an HTML tag and keep its URLs as written by `rewrite_urls_against`, add the `data-css-inline="ignore"` attribute:

```html
<head>
  <style>h1 { color:blue; }</style>
</head>
<body>
  <!-- The tag below won't receive additional styles -->
  <h1 data-css-inline="ignore">Big Text</h1>
</body>
```

The same attribute on a `link` or `style` tag makes the inliner skip that stylesheet:

```html
<head>
  <!-- Styles below are ignored -->
  <style data-css-inline="ignore">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To keep a `style` tag in the output, add `data-css-inline="keep"`.
Use it for `@media` queries in responsive emails.
The tag stays even when `style_tags` removes `style` tags.

```html
<head>
  <!-- Styles below are not removed -->
  <style data-css-inline="keep">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

At-rules can't go into `style` attributes, so the inliner keeps them, for example `@media` queries for responsive emails, in their `style` tag while inlining everything else.
Set `keep_uninlined_css="none"` to drop them.

```html
<head>
  <!-- "color: blue" goes into <h1> and @media stays in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

`minify_css=True` removes trailing semicolons and spaces between properties and values in inlined styles.

```html
<head>
  <!-- With minify_css=True, the <h1> will have `style="color:blue;font-weight:bold"` -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To load stylesheets from the filesystem, set `link_tags="inline"` and use the `file://` scheme.
Standard URL parsing reads `file://styles/email/` as host `styles` and path `/email/`.
`css-inline` deviates from the standard here: for a `file://` URL with a host, it drops the `file://` prefix and treats `styles/email/` as a path relative to the current directory.
With either form, `<link href="main.css">` resolves against the base, so keep the trailing slash: without it, `main.css` replaces the last segment (`styles/main.css`).

```python
import css_inline

# Absolute directory: three slashes
inliner = css_inline.CSSInliner(link_tags="inline", base_url="file:///srv/app/styles/email/")
inliner.inline("...")

# Relative to the current directory: two slashes
inliner = css_inline.CSSInliner(link_tags="inline", base_url="file://styles/email/")
inliner.inline("...")
```

To avoid repeated network requests, cache external stylesheets:

```python
import css_inline

inliner = css_inline.CSSInliner(
    link_tags="inline",
    cache=css_inline.StylesheetCache(size=5),
)
inliner.inline("...")
```

`size` is the maximum number of stylesheets in the cache and defaults to 8. It must be greater than zero; otherwise `StylesheetCache` raises `ValueError`. When it is full, the least recently used entry is evicted. Caching is off by default.

In `asyncio` code, `inline_async` and `inline_fragment_async` inline without blocking the event loop and fetch a document's external stylesheets concurrently:

```python
import css_inline

inliner = css_inline.CSSInliner(link_tags="inline")

async def render(html: str) -> str:
    return await inliner.inline_async(html)
```

Pyodide builds do not include them.

### Errors

Every error raised by inlining is a `css_inline.InlineError`, a `ValueError` subclass. `InlineError` itself is raised when `base_url` or `cache` is set without `link_tags="inline"`. Catch a subclass to handle one kind of failure:

- `MissingStylesheetError`: a stylesheet file does not exist
- `IoError`: a stylesheet file cannot be read
- `NetworkError`: a remote stylesheet cannot be loaded
- `InvalidUrlError`: invalid `base_url` or `rewrite_urls_against`

```python
import css_inline

try:
    css_inline.inline('<link href="missing.css" rel="stylesheet">', link_tags="inline")
except css_inline.MissingStylesheetError as exc:
    print(exc)  # Missing stylesheet file: missing.css
except css_inline.InlineError as exc:
    print(exc)
```

## XHTML compatibility

`css-inline` outputs HTML5, so void tags stay unclosed (`<hr>`, not `<hr/>`). For XHTML output, re-serialize with `lxml`:

```python
import css_inline
from lxml import html, etree

document = "..."  # Your HTML document
inlined = css_inline.inline(document)
tree = html.fromstring(inlined)
inlined = etree.tostring(tree).decode(encoding="utf-8")
```

## Migrating from 0.29

| 0.29                                                         | Replacement                               |
|--------------------------------------------------------------|-------------------------------------------|
| `inline_style_tags=False`                                    | `style_tags="remove"`                     |
| `inline_style_tags=False, keep_style_tags=True`              | `style_tags="keep"`                       |
| `keep_style_tags=True`                                       | `keep_uninlined_css="all"`                |
| `remove_inlined_selectors=True`                              | `keep_uninlined_css="all"`                |
| `remove_inlined_selectors=True, remove_unused_at_rules=True` | `keep_uninlined_css="used"`               |
| `keep_at_rules=False` (default)                              | `keep_uninlined_css="none"`               |
| `keep_at_rules=True`                                         | `keep_uninlined_css="at_rules"`           |
| `keep_at_rules=True, remove_unused_at_rules=True`            | `keep_uninlined_css="used_at_rules"`      |
| `load_remote_stylesheets=True` (default)                     | `link_tags="inline"`                      |
| `load_remote_stylesheets=False`                              | `link_tags="remove"`                      |
| `load_remote_stylesheets=False, keep_link_tags=True`         | `link_tags="keep"`                        |
| `apply_width_attributes=True, apply_height_attributes=True`  | `css_to_attributes=True`                  |
| `UnsupportedFragmentOptionError`                             | Not needed: fragments accept every option |

## Migrating from premailer

```python
# premailer
from premailer import Premailer, transform

transform(html)
Premailer(html, keep_style_tags=True, remove_classes=True).transform()

# css_inline
import css_inline

css_inline.inline(html)
css_inline.CSSInliner(keep_uninlined_css="all", keep_classes=False).inline(html)
```

"Not needed" means `css_inline` already behaves that way. "No equivalent" means it has no such feature.

| `premailer`                                                  | `css_inline`                                                                                    |
|--------------------------------------------------------------|-------------------------------------------------------------------------------------------------|
| `remove_classes=True`                                        | `keep_classes=False`                                                                            |
| `base_url` for stylesheets                                   | `base_url` with `link_tags="inline"`                                                            |
| `base_url` for rewriting `href` and `src` to absolute URLs   | `rewrite_urls_against`                                                                          |
| `keep_style_tags`                                            | `keep_uninlined_css="all"`: the tags keep only the rules that were not inlined                  |
| `cssutils_logging_level`, `cssutils_logging_handler`         | Not needed                                                                                      |
| `disable_validation`                                         | Not needed                                                                                      |
| `strip_important=False`                                      | Not needed: `!important` is always kept                                                         |
| `strip_important=True` (default)                             | No equivalent                                                                                   |
| `allow_network=True` (default)                               | `link_tags="inline"`                                                                            |
| `allow_network=False`                                        | `link_tags="remove"`                                                                            |
| `allow_loading_external_files=True`                          | `link_tags="inline"` loads both files and URLs                                                  |
| `external_styles`, `css_text`                                | `extra_css`, with the files' contents joined into one string                                    |
| `disable_leftover_css=True`                                  | Not needed                                                                                      |
| `include_star_selectors=True`                                | Not needed: `*` rules are always inlined                                                        |
| `base_path`                                                  | `base_url="file:///path/to/styles/"` with `link_tags="inline"`                                  |
| `disable_link_rewrites`, `preserve_internal_links`           | Not needed: links are rewritten only with `rewrite_urls_against`, and `#` links never           |
| `capitalize_float_margin`                                    | No equivalent                                                                                   |
| `align_floating_images` (default)                            | `css_to_attributes=True`                                                                        |
| `width` / `height` attributes from CSS (default)             | `css_to_attributes=True` (`table`, `td`, `th`, `img` only)                                      |
| `bgcolor`, `align`, `valign` attributes from CSS (default)   | `css_to_attributes=True`                                                                        |
| `remove_unset_properties` (default)                          | No equivalent                                                                                   |
| `allow_insecure_ssl`                                         | No equivalent                                                                                   |
| `pretty_print`                                               | No equivalent                                                                                   |
| `data-premailer="ignore"`                                    | `data-css-inline="ignore"`                                                                      |

Behaviour differences:

- `css_inline` keeps `@media` and drops `:hover` rules by default. `keep_uninlined_css="all"` keeps every rule it could not inline, `:hover` and `@media` included.
- Stylesheet `!important` declarations override the `style` attribute and keep `!important` in the output.
- `css_inline` keeps `link` tags and loads nothing by default. `link_tags="inline"` loads local files and URLs from them; do not set it for untrusted HTML.
- `css_inline` takes and returns strings. Serialize `lxml` trees before inlining.

## Performance

`css-inline` is 21x to 1052x faster than the next fastest Python inliner, `premailer`, on the inputs below:

|             | Size    | `css_inline 1.0.0`  | `premailer 3.10.0`     | `toronado 0.1.0`        | `pynliner 0.8.0`        |
|-------------|---------|---------------------|------------------------|-------------------------|-------------------------|
| Basic       | 230 B   | 4.86 µs             | 111.36 µs (**22.92x**) | 625.10 µs (**128.65x**) | 1.08 ms (**222.27x**)   |
| Realistic-1 | 8.58 KB | 62.44 µs            | 1.31 ms (**20.98x**)   | 14.35 ms (**229.82x**)  | 15.35 ms (**245.83x**)  |
| Realistic-2 | 4.30 KB | 45.82 µs            | 1.69 ms (**36.88x**)   | ERROR                   | ERROR                   |
| GitHub page | 1.81 MB | 11.88 ms            | 12.50 s (**1051.96x**) | ERROR                   | ERROR                   |

`toronado` and `pynliner` fail on Realistic-2 and the GitHub page because those inputs contain CSS they do not support: `toronado` raises `ExpressionError: Pseudo-elements are not supported.`, `pynliner` raises `Exception: No match was found. We're done or something is broken`.
`inlinestyler` 0.2.5 is not in the table: it crashes with current `lxml` (`'CSSSelector' object has no attribute 'evaluate'`).

Inputs live in [`benchmarks/benchmarks.json`](https://github.com/Stranger6667/css-inline/blob/master/benchmarks/benchmarks.json): Basic is `simple`, Realistic-1 is `big_email_1`, Realistic-2 is `big_email_2`, GitHub page is `big_page`.
Benchmark code: [`benches/bench.py`](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline-python/benches/bench.py) (`pytest-benchmark`, mean time). Environment: `rustc 1.100` (stable), Python `3.14.8`, Ryzen 9 9950X.

## Comparison with other libraries

Compared to other Python inliners, `css-inline`:

- Supports more CSS features. For example, `toronado` and `pynliner` don't support pseudo-elements.
- Has fewer configuration options than `premailer`.
- Has no debug logs.
- Supports only HTML5.

## Further reading

How the library works internally:

- [Rust crate](https://dygalo.dev/blog/rust-for-a-pythonista-2/)
- [Python bindings](https://dygalo.dev/blog/rust-for-a-pythonista-3/)

## License

This project is licensed under the terms of the [MIT license](https://opensource.org/licenses/MIT).
