# css_inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="ruby gems" src="https://img.shields.io/gem/v/css_inline?logo=ruby&style=flat-square" height="20">](https://rubygems.org/gems/css_inline)
[<img alt="codecov.io" src="https://img.shields.io/codecov/c/gh/Stranger6667/css-inline?logo=codecov&style=flat-square&token=tOzvV4kDY0" height="20">](https://app.codecov.io/github/Stranger6667/css-inline)

`css_inline` moves CSS from `<style>` and `<link>` tags into HTML `style` attributes.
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
<html>
  <head></head>
  <body>
    <h1 style="color: blue;">Big Text</h1>
  </body>
</html>
```

- Parses and matches CSS with components from Mozilla's Servo project
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Resolves external stylesheets (including local files)
- Caches external stylesheets (opt-in)
- Can process multiple documents in parallel
- Works on Linux, Windows, and macOS
- Supports HTML5 & CSS3
- Tested on Ruby 3.2, 3.3, 3.4, and 4.0

## Playground

Try `css-inline` in the WebAssembly-powered [playground](https://css-inline.org/).

## Installation

Add this line to your application's `Gemfile` and run `bundle install`:

```ruby
gem 'css_inline'
```

Or install it directly:

```sh
gem install css_inline
```

RubyGems ships precompiled native gems for Ruby 3.2 to 4.0 on Linux (x86_64, aarch64, glibc and musl), macOS (x86_64, arm64) and Windows (x64 UCRT).
On other platforms, `gem install` builds the extension from source and needs a Rust toolchain.

For Rails mailers, use [`css_inline-rails`](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby/rails): it inlines every outgoing HTML email, including linked asset pipeline stylesheets.

## Usage

Inline CSS in an HTML document:

```ruby
require 'css_inline'

html = "<html><head><style>h1 { color:blue; }</style></head><body><h1>Big Text</h1></body></html>"
inlined = CSSInline.inline(html)

puts inlined
# <html><head></head><body><h1 style="color: blue;">Big Text</h1></body></html>
```

`css-inline` adds missing `html`, `head` and `body` tags, so the output is a valid HTML document.

To inline CSS into an HTML fragment, use `inline_fragment`. It strips structural tags (`<html>`, `<head>`, `<body>`) from the output and keeps their contents. Use `CSSInline.inline` to keep the full document structure:

```ruby
require 'css_inline'

fragment = <<~HTML
  <main>
  <h1>Hello</h1>
  <section>
  <p>who am i</p>
  </section>
  </main>
HTML

css = <<~CSS
  p {
      color: red;
  }

  h1 {
      color: blue;
  }
CSS

inlined = CSSInline.inline_fragment(fragment, css)

puts inlined
# Output:
# <main>
# <h1 style="color: blue;">Hello</h1>
# <section>
# <p style="color: red;">who am i</p>
# </section>
# </main>
```

To inline many documents in parallel, use `inline_many` and `inline_many_fragments`:

```ruby
require 'css_inline'

inlined = CSSInline.inline_many(["...", "..."])
inlined = CSSInline.inline_many_fragments(["<h1>...</h1>", "<p>...</p>"], "h1 { color: blue; } p { color: red; }")
```

`inline_many_fragments` applies one CSS string to every fragment.

If one input fails, the whole call raises and returns no results.

Both functions process inputs on a Rust thread pool ([rayon](https://github.com/rayon-rs/rayon)), one thread per CPU core.
Inlining releases the Global VM Lock, so Ruby threads calling `inline` also run in parallel.

## Configuration

Pass options as keyword arguments to `CSSInline::CSSInliner.new`:

```ruby
require 'css_inline'

inliner = CSSInline::CSSInliner.new(keep_uninlined_css: 'none')
inliner.inline("...")
```

A `CSSInliner` instance has the same four methods as the module: `inline`, `inline_fragment`, `inline_many` and `inline_many_fragments`.
Reuse one instance across calls: it parses `extra_css` once and shares its stylesheet cache.
The module functions accept the same keyword arguments except `cache`, for example `CSSInline.inline(html, keep_uninlined_css: 'none')`.

- `style_tags`. What happens to `style` tags and their CSS: `"keep"` and `"remove"` keep or remove the tags without inlining, `"inline"` inlines and removes them. Default: `"inline"`
- `link_tags`. What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `"keep"` or `"remove"` for untrusted HTML. Default: `"keep"`
- `keep_uninlined_css`. Which CSS that was not inlined stays in the output: `"none"`, `"at_rules"` (such as `@media` or `@font-face`), `"used_at_rules"` (at-rules without the rules inside them that match no element), `"all"` (every rule that was not inlined, such as `a:hover`) or `"used"` (`"all"` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `extra_css` keep it in a new `style` tag at the end of `head`. Default: `"at_rules"`
- `minify_css`. Remove trailing semicolons and spaces between properties and values. Default: `false`
- `base_url`. Base URL for relative stylesheet `link` hrefs. Use the `file://` scheme to load stylesheets from the filesystem. Default: `nil`
- `rewrite_urls_against`. Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL. Default: `nil`
- `cache`. Cache for external stylesheets, for example `CSSInline::StylesheetCache.new(size: 5)`. Default: `nil`
- `extra_css`. Extra CSS to inline. Default: `nil`
- `preallocate_node_capacity`. **Advanced**. Number of HTML nodes to preallocate during parsing. Set it to your expected node count to avoid reallocations. Default: `32`
- `css_to_attributes`. Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it. Default: `false`
- `resolve_css_variables`. Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations. Default: `false`
- `media_type`. Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when this option is unset. Default: `nil`
- `keep_classes`. Keep `class` attributes in the output. When disabled, class selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keep_ids`. Keep `id` attributes in the output. When disabled, id selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keep_important`. Keep `!important` in declarations inlined from stylesheets. Default: `true`
- `template_syntax`. Keep template code in these syntaxes as written, for HTML that a template engine renders after inlining: `"handlebars"`, `"jinja"` (also Django, Nunjucks, Twig, Liquid), `"erb"` (also EJS), `"php"`, `"blade"`, `"freemarker"`. Default: `nil`
- `template_delimiters`. Keep template code between these start and end delimiters as written, e.g. `[["{", "}"]]` for Smarty. Default: `nil`

`base_url` and `cache` apply only with `link_tags: "inline"`; with any other `link_tags`, inlining raises `ArgumentError`.

To skip CSS inlining for an HTML tag and keep its URLs as written by `rewrite_urls_against`, add the `data-css-inline="ignore"` attribute to it:

```html
<head>
  <style>h1 { color:blue; }</style>
</head>
<body>
  <!-- The tag below won't receive additional styles -->
  <h1 data-css-inline="ignore">Big Text</h1>
</body>
```

The same attribute on a `link` or `style` tag skips that stylesheet:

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
`css-inline` keeps such tags even when `style_tags` removes `style` tags.

```html
<head>
  <!-- Styles below are not removed -->
  <style data-css-inline="keep">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

At-rules can't go into `style` attributes, so `css-inline` inlines regular rules and keeps at-rules, such as `@media` queries, in their `style` tags.
Set `keep_uninlined_css: "none"` to drop them.

```html
<head>
  <!-- "color:blue" will get inlined into <h1> but @media will be kept in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

With `minify_css: true`, `css-inline` removes trailing semicolons and spaces between properties and values in inlined styles.

```html
<head>
  <!-- With minify_css: true, the <h1> will have `style="color:blue;font-weight:bold"` -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To load stylesheets from the filesystem, set `link_tags: "inline"` and use the `file://` scheme.
`css-inline` treats a `file://` URL without a third slash, such as `file://styles/email/`, as a path relative to the current working directory.
Standard URL parsers read `styles` there as a host, so this form is specific to `css-inline`.
For an absolute path, use three slashes: `file:///path/to/styles/`.

```ruby
require 'css_inline'

# Loads stylesheets from ./styles/email/
inliner = CSSInline::CSSInliner.new(link_tags: "inline", base_url: "file://styles/email/")
inliner.inline("...")
```

To avoid repeated network requests, cache external stylesheets:

```ruby
require 'css_inline'

inliner = CSSInline::CSSInliner.new(
    link_tags: "inline",
    cache: CSSInline::StylesheetCache.new(size: 5)
)
inliner.inline("...")
```

The cache covers every `link` stylesheet, `file://` included. `size` is the number of stylesheets to keep (default: `8`). When the cache is full, it evicts the least recently used stylesheet.
Caching is off by default.

## Errors

Every error raised by inlining is a `CSSInline::InlineError`, a `StandardError` subclass. Rescue a subclass to handle one kind of failure:

- `CSSInline::MissingStylesheetError`: a stylesheet file does not exist
- `CSSInline::IoError`: a stylesheet file cannot be read
- `CSSInline::NetworkError`: a remote stylesheet cannot be loaded
- `CSSInline::InvalidUrlError`: invalid `base_url` or `rewrite_urls_against`

Inlining with options that do not work together raises `ArgumentError`, for example `base_url` without `link_tags: "inline"`.

```ruby
require 'css_inline'

begin
  CSSInline.inline('<link rel="stylesheet" href="missing.css"><h1>Hi</h1>', link_tags: "inline")
rescue CSSInline::MissingStylesheetError => e
  puts e.message
  # Missing stylesheet file: missing.css
rescue CSSInline::InlineError => e
  puts e.message
end
```

## Migrating from 0.29

| 0.29                                                           | Replacement                               |
|----------------------------------------------------------------|-------------------------------------------|
| `inline_style_tags: false`                                     | `style_tags: "remove"`                    |
| `inline_style_tags: false, keep_style_tags: true`              | `style_tags: "keep"`                      |
| `keep_style_tags: true`                                        | `keep_uninlined_css: "all"`               |
| `remove_inlined_selectors: true`                               | `keep_uninlined_css: "all"`               |
| `remove_inlined_selectors: true, remove_unused_at_rules: true` | `keep_uninlined_css: "used"`              |
| `keep_at_rules: false` (default)                               | `keep_uninlined_css: "none"`              |
| `keep_at_rules: true`                                          | `keep_uninlined_css: "at_rules"`          |
| `keep_at_rules: true, remove_unused_at_rules: true`            | `keep_uninlined_css: "used_at_rules"`     |
| `load_remote_stylesheets: true` (default)                      | `link_tags: "inline"`                     |
| `load_remote_stylesheets: false`                               | `link_tags: "remove"`                     |
| `load_remote_stylesheets: false, keep_link_tags: true`         | `link_tags: "keep"`                       |
| `apply_width_attributes: true, apply_height_attributes: true`  | `css_to_attributes: true`                 |
| `CSSInline::UnsupportedFragmentOptionError`                    | Not needed: fragments accept every option |

## Performance

`css_inline` runs 12x to 541x faster than `roadie` and 52x to 150x faster than `premailer` on these documents:

|                   | Size    | `css_inline 0.28.0` | `roadie 5.3.1`          | `premailer 1.34.0`      |
|-------------------|---------|---------------------|-------------------------|-------------------------|
| Basic usage       | 230 B   | 6.03 µs             | 166.05 µs (**27.54x**)  | 314.94 µs (**52.23x**)  |
| Realistic email 1 | 8.58 KB | 60.43 µs            | 703.83 µs (**11.65x**)  | 4.96 ms (**82.08x**)    |
| Realistic email 2 | 4.30 KB | 43.67 µs            | 1.85 ms (**42.46x**)    | ERROR                   |
| GitHub Page       | 1.81 MB | 11.63 ms            | 6.29 s (**540.83x**)    | 1.74 s (**149.61x**)    |

`premailer` fails on "Realistic email 2" with `ArgumentError: Cannot parse 0 calc((100% - 500px) / 2)`.

Inputs come from [`benchmarks/benchmarks.json`](https://github.com/Stranger6667/css-inline/blob/master/benchmarks/benchmarks.json): Basic usage is `simple`, Realistic email 1 and 2 are `big_email_1` and `big_email_2`, GitHub Page is `big_page`.
The benchmark code is in [`test/bench.rb`](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline-ruby/test/bench.rb) and uses [`benchmark-ips`](https://github.com/evanphx/benchmark-ips) (5 s per case; `roadie` completes one run on the GitHub page in that time).
We measured these results with stable `rustc 1.100` on Ruby `3.4.10`, Ryzen 9 9950X.

## Further reading

- [How the Rust crate works](https://dygalo.dev/blog/rust-for-a-pythonista-2/)

## License

[MIT license](https://opensource.org/licenses/MIT).
