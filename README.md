# css-inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="crates.io" src="https://img.shields.io/crates/v/css-inline.svg?style=flat-square&color=fc8d62&logo=rust" height="20">](https://crates.io/crates/css-inline)
[<img alt="docs.rs" src="https://img.shields.io/badge/docs.rs-css_inline-66c2a5?style=flat-square&labelColor=555555&logo=docs.rs" height="20">](https://docs.rs/css-inline)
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

- Inlines a 4-9 KB email in under 100 µs (see [Performance](#performance))
- Parses with `html5ever` and `cssparser` from Mozilla's Servo project
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Resolves external stylesheets, including local files
- Caches external stylesheets (optional)
- Works on Linux, Windows, and macOS
- Parses HTML5 and CSS3
- Bindings for [Python](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-python), [Ruby](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby), [JavaScript](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-js), [Java](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-java), [C](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-c), [PHP](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-php), and a [WebAssembly](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-js/wasm) module to run in browsers.
- [Elixir bindings](https://github.com/knocklabs/css_inline) maintained by [Knock](https://github.com/knocklabs)
- [Command Line Interface](#command-line-interface)

## Playground

Try `css-inline` in the WebAssembly-powered [playground](https://css-inline.org/).

## Used by

- [Outline](https://github.com/outline/outline/blob/main/package.json) - email notifications
- [PostHog](https://github.com/PostHog/posthog/blob/master/pyproject.toml) - email notifications
- [Zulip](https://github.com/zulip/zulip/blob/main/pyproject.toml) - email notifications
- [Defguard](https://github.com/DefGuard/defguard/blob/main/crates/defguard_core/Cargo.toml) - email templates
- [Great Tables](https://github.com/posit-dev/great-tables/blob/main/pyproject.toml) - HTML table export with inline styles
- [pretix](https://github.com/pretix/pretix/blob/master/pyproject.toml) - emails
- [pretalx](https://github.com/pretalx/pretalx/blob/main/pyproject.toml) - emails
- [Bencher](https://github.com/bencherdev/bencher/blob/main/Cargo.toml) - emails
- [@nestjs-modules/mailer](https://github.com/nest-modules/mailer/blob/main/packages/mailer/package.json) - built-in CSS inlining for mail templates
- [MRML](https://github.com/jdrouet/mrml/blob/main/packages/mrml-core/Cargo.toml) - `mj-style inline="inline"`
- [Quarto](https://github.com/quarto-dev/q2/blob/main/crates/quarto-core/Cargo.toml) - inlining `style` blocks in its render pipeline
- [Travetto](https://github.com/travetto/travetto/blob/main/module/email-compiler/package.json) - email template compiler
- [HTTP Toolkit](https://github.com/httptoolkit/accounts/blob/main/api/package.json) - account emails

## Installation

Add `css-inline` to the dependencies in your `Cargo.toml`:

```toml
[dependencies]
css-inline = "0.29"
```

Minimum Supported Rust Version: 1.88. Raising it is not a breaking change and happens in minor releases.

Cargo features:

| Feature | Default | Enables |
|---------|---------|---------|
| `http` | yes | Loading remote stylesheets over `http(s)` (pulls in `reqwest`) |
| `file` | yes | Loading stylesheets from the local filesystem |
| `stylesheet-cache` | yes | `StylesheetCache` and the `cache` option (pulls in `lru`) |
| `async` | no | Non-blocking `*_async` inlining functions and `StylesheetResolver::retrieve_async` |

To leave out the HTTP client, list the features you need:

```toml
[dependencies]
css-inline = { version = "0.29", default-features = false, features = ["file", "stylesheet-cache"] }
```

Without `http` or `file`, a `link` stylesheet of that kind fails with an `InlineError::Io` error of kind `Unsupported`.

## Usage

```rust
const HTML: &str = r#"<html>
<head>
<style>h1 { color:blue; }</style>
</head>
<body>
    <h1>Big Text</h1>
</body>
</html>"#;

fn main() -> css_inline::Result<()> {
    let inlined = css_inline::inline(HTML)?;
    assert_eq!(
        inlined,
        r#"<html><head>

</head>
<body>
    <h1 style="color: blue;">Big Text</h1>

</body></html>"#
    );
    Ok(())
}
```

`inline` adds missing `html`, `head` and `body` tags, so the output is a complete HTML document.

To inline CSS into an HTML fragment, pass the fragment and the CSS to `inline_fragment`. It does not add `<html>`, `<head>` or `<body>`, and if the input contains them, it keeps only their contents:

```rust
const FRAGMENT: &str = r#"<main>
<h1>Hello</h1>
<section>
<p>who am i</p>
</section>
</main>"#;

const CSS: &str = r#"
p {
    color: red;
}

h1 {
    color: blue;
}
"#;

fn main() -> css_inline::Result<()> {
    let inlined = css_inline::inline_fragment(FRAGMENT, CSS)?;
    assert_eq!(
        inlined,
        r#"<main>
<h1 style="color: blue;">Hello</h1>
<section>
<p style="color: red;">who am i</p>
</section>
</main>"#
    );
    Ok(())
}
```

`inline` and `inline_fragment` return `css_inline::Result<String>`, with `css_inline::InlineError` as the error type:

- `MissingStylesheet`: a stylesheet does not exist
- `Network`: fetching a stylesheet failed
- `Io`: reading a stylesheet failed, or writing to the `std::io::Write` target of `inline_to` / `inline_fragment_to` failed
- `UnusedLoadingOptions`: `base_url`, `cache` or a custom `resolver` is set while `link_tags` is not `TagHandling::Inline`

A stylesheet that fails to load aborts inlining with an error. Inside a `style` tag or stylesheet, `css-inline` skips rules with invalid or unsupported selectors and inlines the rest.

### Configuration

Configure `css-inline` with the builder that `CssInliner::options()` returns:

```rust
const HTML: &str = "...";

fn main() -> css_inline::Result<()> {
    let inliner = css_inline::CssInliner::options()
        .link_tags(css_inline::TagHandling::Remove)
        .build();
    let inlined = inliner.inline(HTML)?;
    // Do something with inlined HTML, e.g. send an email
    Ok(())
}
```

`CssInliner` is `Send + Sync`: build it once and reuse it across calls and threads.

- `style_tags`. What happens to `style` tags and their CSS, a `TagHandling`: `Keep` and `Remove` keep or remove the tags without inlining, `Inline` inlines and removes them. Default: `TagHandling::Inline`
- `link_tags`. What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `Keep` or `Remove` for untrusted HTML, or restrict loading with a custom `StylesheetResolver`. Default: `TagHandling::Keep`
- `keep_uninlined_css`. Which CSS that was not inlined stays in the output, a `KeepUninlinedCss`: `None`, `AtRules` (such as `@media` or `@font-face`), `UsedAtRules` (at-rules without the rules inside them that match no element), `All` (every rule that was not inlined, such as `a:hover`) or `Used` (`All` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `extra_css` keep it in a new `style` tag at the end of `head`. Default: `KeepUninlinedCss::AtRules`
- `minify_css`. Remove trailing semicolons and spaces between properties and values. Default: `false`
- `base_url`. Base URL for relative stylesheet `link` hrefs. Use the `file://` scheme to load stylesheets from the filesystem. Default: `None`
- `rewrite_urls_against`. Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL. Default: `None`
- `cache`. Cache for external stylesheets. Default: `None`
- `extra_css`. Extra CSS to inline. Default: `None`
- `preallocate_node_capacity`. **Advanced**. Number of HTML nodes to preallocate during parsing. Set it to your expected node count to avoid reallocations. Default: `32`
- `css_to_attributes`. Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it. Default: `false`
- `resolve_css_variables`. Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations. Default: `false`
- `media_type`. Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when this option is unset. Default: `None`
- `keep_classes`. Keep `class` attributes in the output. When disabled, class selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keep_ids`. Keep `id` attributes in the output. When disabled, id selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keep_important`. Keep `!important` in declarations inlined from stylesheets. Default: `true`
- `template_syntax`. Keep template code in these syntaxes as written, for HTML that a template engine renders after inlining. Presets: `Handlebars`, `Jinja` (also Django, Nunjucks, Twig, Liquid), `Erb` (also EJS), `Php`, `Blade`, `Freemarker`; `TemplateSyntax::custom(start, end)` for other delimiters. Default: none

`base_url`, `cache` and `resolver` apply only with `link_tags` set to `TagHandling::Inline`; with any other `link_tags`, inlining returns `InlineError::UnusedLoadingOptions`.

The HTML parser moves text out of tables and reads `<` as the start of a tag, so template code breaks unless you list its syntax:

```rust
use css_inline::{CssInliner, TemplateSyntax};

const HTML: &str = r#"<html><head><style>td { color: red; }</style></head>
<body><table>{% for row in rows %}<tr><td {% if row.wide %}width="100"{% endif %}>{{ row.name }}</td></tr>{% endfor %}</table></body></html>"#;

fn main() -> css_inline::Result<()> {
    let inlined = CssInliner::options()
        .template_syntax([TemplateSyntax::Jinja])
        .build()
        .inline(HTML)?;
    // The loop stays inside the table, and the condition between attributes stays as written
    assert!(inlined.contains(r#"<table>{% for row in rows %}<tbody><tr><td {% if row.wide %}width="100"{% endif %} style="color: red;">"#));
    Ok(())
}
```

Blade directives such as `@foreach` have no closing delimiter and are not supported.

Add `data-css-inline="ignore"` to a tag to skip inlining styles into it. `rewrite_urls_against` leaves its URLs as written:

```html
<head>
  <style>h1 { color:blue; }</style>
</head>
<body>
  <!-- The tag below won't receive additional styles -->
  <h1 data-css-inline="ignore">Big Text</h1>
</body>
```

On a `link` or `style` tag, the same attribute excludes its styles from inlining:

```html
<head>
  <!-- Styles below are ignored -->
  <style data-css-inline="ignore">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

Add `data-css-inline="keep"` to a `style` tag to keep it in the output, for example to preserve `@media` queries for responsive emails.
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

A `style` attribute cannot hold at-rules, so `css-inline` inlines regular rules and keeps at-rules such as `@media` in their `style` tag.
Set `keep_uninlined_css` to `KeepUninlinedCss::None` to drop them.
`@layer` is the exception: rules inside cascade layers are inlined with layer precedence, and at-rules nested in a layer are kept wrapped in it.

```html
<head>
  <!-- "color:blue" will get inlined into <h1> but @media will be kept in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

Set `minify_css` to `true` to drop trailing semicolons and spaces between properties and values in inlined styles:

```html
<head>
  <!-- With minify_css=true, the <h1> will have `style="color:blue;font-weight:bold"` -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

Set `resolve_css_variables` to `true` for CSS that uses custom properties (e.g. Tailwind v4 or design tokens), which email clients do not support. `css-inline` replaces `var()` references with the values the properties have on each element, uses fallbacks for undefined or cyclic ones, and drops the `--*` declarations:

```html
<html>
  <head>
    <style>
      :root { --brand: #17bebb; --space: 4px; }
      .cta { color: var(--brand); padding: calc(var(--space) * 2); border: var(--w, 1px) solid; }
    </style>
  </head>
  <body>
    <!-- With resolve_css_variables=true, the <a> will have
         `style="color: #17bebb;padding: calc(4px * 2);border: 1px solid;"` -->
    <a class="cta">Buy</a>
  </body>
</html>
```

A declaration whose `var()` cannot be resolved and has no fallback is dropped. Custom properties defined inside `@media` and other at-rules are ignored.

To load stylesheets from the filesystem, set `link_tags` to `inline` and `base_url` with the `file://` scheme.
`css-inline` joins relative `link` hrefs onto it, so end the directory with `/`: with `file://styles/email/`, `href="main.css"` resolves to `styles/email/main.css`; without the slash, to `styles/main.css`.
A standard URL parser reads `styles` in `file://styles/email/` as a host. `css-inline` instead treats `styles/email/` as a path relative to the current directory. Use `file:///abs/path/` for an absolute path.

```rust
const HTML: &str = "...";

fn main() -> css_inline::Result<()> {
    let base_url = css_inline::Url::parse("file://styles/email/").expect("Invalid URL");
    let inliner = css_inline::CssInliner::options()
        .link_tags(css_inline::TagHandling::Inline)
        .base_url(base_url)
        .build();
    let inlined = inliner.inline(HTML)?;
    // Do something with inlined HTML, e.g. send an email
    Ok(())
}
```

To control how `css-inline` fetches external stylesheets, implement `StylesheetResolver`. Override `retrieve`, or `retrieve_from_url` and `retrieve_from_path`. The trait's own `retrieve_from_url` returns an `Unsupported` error, so override it to load remote stylesheets:

```rust
#[derive(Debug, Default)]
pub struct CustomStylesheetResolver;

impl css_inline::StylesheetResolver for CustomStylesheetResolver {
    fn retrieve(&self, location: &str) -> css_inline::Result<String> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "External stylesheets are not supported",
        )
        .into())
    }
}

fn main() -> css_inline::Result<()> {
    let inliner = css_inline::CssInliner::options()
        .link_tags(css_inline::TagHandling::Inline)
        .resolver(std::sync::Arc::new(CustomStylesheetResolver))
        .build();
    Ok(())
}
```

Every inlining function has a non-blocking `*_async` counterpart behind the `async` feature:

```toml
css-inline = { version = "0.29", features = ["async"] }
```

`css-inline` fetches a document's external stylesheets concurrently, each URL once, and skips those already in the `cache`. The returned futures are `Send`. The default resolver needs the `http` feature and a Tokio runtime to fetch remote stylesheets:

```rust
const HTML: &str = "...";

#[cfg(feature = "async")]
#[tokio::main(flavor = "current_thread")]
async fn main() -> css_inline::Result<()> {
    let inlined = css_inline::inline_async(HTML).await?;
    // Or with a configured inliner
    let inliner = css_inline::CssInliner::options()
        .keep_uninlined_css(css_inline::KeepUninlinedCss::AtRules)
        .build();
    let inlined = inliner.inline_async(HTML).await?;
    Ok(())
}

// This block is here for testing purposes
#[cfg(not(feature = "async"))]
fn main() -> css_inline::Result<()> {
    Ok(())
}
```

`StylesheetResolver::retrieve_async` calls the blocking `retrieve` by default, so a custom resolver that implements only `retrieve` blocks the executor. Override `retrieve_async` and return a boxed future; a resolver that does runs on any executor:

```rust
#[derive(Debug, Default)]
pub struct CustomStylesheetResolver;

impl css_inline::StylesheetResolver for CustomStylesheetResolver {
    #[cfg(feature = "async")]
    fn retrieve_async<'a>(&'a self, location: &'a str) -> css_inline::RetrieveFuture<'a> {
        Box::pin(async move {
            // Fetch `location` with your async client
            Ok(String::new())
        })
    }
}
```

To fetch each external stylesheet once, enable the cache (requires the `stylesheet-cache` feature, on by default):

```rust
use std::num::NonZeroUsize;

#[cfg(feature = "stylesheet-cache")]
fn main() -> css_inline::Result<()> {
    let inliner = css_inline::CssInliner::options()
        .link_tags(css_inline::TagHandling::Inline)
        .cache(
            // LRU cache keyed by resolved URL; holds up to 5 stylesheets
            css_inline::StylesheetCache::new(
                NonZeroUsize::new(5).expect("Invalid cache size")
            )
        )
        .build();
    Ok(())
}

// This block is here for testing purposes
#[cfg(not(feature = "stylesheet-cache"))]
fn main() -> css_inline::Result<()> {
    Ok(())
}
```

## Migrating from 0.29

| 0.29                                                             | Replacement                                         |
|------------------------------------------------------------------|-----------------------------------------------------|
| `inline_style_tags(false)`                                       | `style_tags(TagHandling::Remove)`                   |
| `inline_style_tags(false)`, `keep_style_tags(true)`              | `style_tags(TagHandling::Keep)`                     |
| `keep_style_tags(true)`                                          | `keep_uninlined_css(KeepUninlinedCss::All)`         |
| `remove_inlined_selectors(true)`                                 | `keep_uninlined_css(KeepUninlinedCss::All)`         |
| `remove_inlined_selectors(true)`, `remove_unused_at_rules(true)` | `keep_uninlined_css(KeepUninlinedCss::Used)`        |
| `keep_at_rules(false)` (default)                                 | `keep_uninlined_css(KeepUninlinedCss::None)`        |
| `keep_at_rules(true)`                                            | `keep_uninlined_css(KeepUninlinedCss::AtRules)`     |
| `keep_at_rules(true)`, `remove_unused_at_rules(true)`            | `keep_uninlined_css(KeepUninlinedCss::UsedAtRules)` |
| `load_remote_stylesheets(true)` (default)                        | `link_tags(TagHandling::Inline)`                    |
| `load_remote_stylesheets(false)`                                 | `link_tags(TagHandling::Remove)`                    |
| `load_remote_stylesheets(false)`, `keep_link_tags(true)`         | `link_tags(TagHandling::Keep)`                      |
| `apply_width_attributes(true)`, `apply_height_attributes(true)`  | `css_to_attributes(true)`                           |
| `InlineError::UnsupportedFragmentOption`                         | Not needed: fragments accept every option           |
| `CSSInliner`                                                     | `CssInliner`                                        |

## Performance

The table shows absolute timings of the Rust crate. The [Python](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-python#performance), [Ruby](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby#performance) and [JavaScript](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-js#performance) READMEs compare `css-inline` with other inliners.

Benchmarks for `css-inline==0.28.0`:

| Case | Bench ID | Time | Size |
|------|----------|------|------|
| Basic | `simple` | **3.82 µs** | 230 bytes |
| Realistic-1 | `big_email_1` | **59.17 µs** | 8.58 KB |
| Realistic-2 | `big_email_2` | **39.95 µs** | 4.30 KB |
| GitHub page | `big_page` | **11.13 ms** | 1.81 MB |

Criterion mean time, measured with `rustc 1.100` on a Ryzen 9 9950X.

The harness is [`crates/css-inline/benches/inliner.rs`](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline/benches/inliner.rs) (Criterion); inputs are in [`benchmarks/benchmarks.json`](https://github.com/Stranger6667/css-inline/blob/master/benchmarks/benchmarks.json). Run it with `cargo bench -p css-inline`.

## Command Line Interface

### Installation

Download a prebuilt binary for Linux, macOS or Windows from [GitHub Releases](https://github.com/Stranger6667/css-inline/releases), or install it with `cargo`:

```text
cargo binstall css-inline-cli
# or build from source
cargo install css-inline-cli
```

### Usage

This command inlines CSS in two documents in parallel and writes `inlined.email1.html` and `inlined.email2.html` next to the input files:

```text
css-inline email1.html email2.html
```

Without file arguments, `css-inline` reads stdin and writes to stdout: `cat email.html | css-inline > out.html`.

Key flags:

- `--style-tags <VALUE>`, `--link-tags <VALUE>`: what happens to `style` and `link` tags and their CSS: `keep`, `remove` or `inline`. Default: `inline` for `style` tags, `keep` for `link` tags
- `--keep-uninlined-css <VALUE>`: which CSS that was not inlined stays in the output: `none`, `at_rules` (default), `used_at_rules`, `all` or `used`
- `--base-url`: base URL for relative stylesheet links. `--base-url` and `--cache-size` need `--link-tags=inline`; otherwise inlining fails
- `--extra-css-file <PATH>`: inline extra CSS from a file (repeatable)
- `--media-type <TYPE>`: inline rules from `@media` blocks that apply to the media type, e.g. `print`
- `--template-syntax <NAME>`: keep template code in this syntax as written, e.g. `jinja` (repeatable)
- `--output-filename-prefix`: output prefix instead of `inlined.`

List all options with `--help`:

```text
css-inline --help
```

## Further reading

Articles on how this library was built and how it works:

- [Rust crate](https://dygalo.dev/blog/rust-for-a-pythonista-2/)
- [Python bindings](https://dygalo.dev/blog/rust-for-a-pythonista-3/)

## Sponsorship

If you find `css-inline` useful, please consider [sponsoring its development](https://github.com/sponsors/Stranger6667).

Performance tracking is sponsored by [CodSpeed](https://codspeed.io/?utm_source=oss-sponsorship&utm_medium=stranger6667):

<a href="https://codspeed.io/?utm_source=oss-sponsorship&utm_medium=stranger6667">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://codspeed.io/codspeed-logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://codspeed.io/codspeed-logo-light.svg">
    <img alt="CodSpeed logo" src="https://codspeed.io/codspeed-logo-light.svg" width="400">
  </picture>
</a>

## Support

Ask questions or report bugs in [GitHub issues](https://github.com/Stranger6667/css-inline/issues).

## License

This project is licensed under the terms of the <a href="LICENSE">MIT license</a>.
