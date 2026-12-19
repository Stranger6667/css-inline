# css-inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="codecov.io" src="https://img.shields.io/codecov/c/gh/Stranger6667/css-inline?logo=codecov&style=flat-square&token=tOzvV4kDY0" height="20">](https://app.codecov.io/github/Stranger6667/css-inline)

`css-inline` inlines CSS into HTML `style` attributes. Use it to prepare HTML emails or to embed HTML into third-party web pages. See the [benchmarks](https://github.com/Stranger6667/css-inline#performance) for speed against other inliners.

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

- Builds on components from Mozilla's Servo project
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Resolves external stylesheets, including local files
- Supports HTML5 & CSS3

## Playground

Try `css-inline` in the WebAssembly [playground](https://css-inline.org/).

## Install

Download the archive for your platform from the latest [Releases](https://github.com/Stranger6667/css-inline/releases) entry titled _[C] Release_. Each archive holds the header (`css_inline.h`) and the library:

| Platform              | Archive                                         | Library                                   |
|-----------------------|-------------------------------------------------|-------------------------------------------|
| Linux x86_64          | `css-inline-c-x86_64-unknown-linux-gnu.tar.gz`  | `libcss_inline.so`                        |
| Linux aarch64         | `css-inline-c-aarch64-unknown-linux-gnu.tar.gz` | `libcss_inline.so`                        |
| macOS x86_64          | `css-inline-c-x86_64-apple-darwin.tar.gz`       | `libcss_inline.dylib`                     |
| macOS arm64           | `css-inline-c-aarch64-apple-darwin.tar.gz`      | `libcss_inline.dylib`                     |
| Windows x86_64 (MSVC) | `css-inline-c-x86_64-pc-windows-msvc.zip`       | `css_inline.dll`, `css_inline.dll.lib`    |

Extract it next to your program, then compile and run:

```shell
# Linux
gcc -I. main.c -L. -lcss_inline -Wl,-rpath,'$ORIGIN' -o main
./main

# macOS
cc -I. main.c -L. -lcss_inline -Wl,-rpath,@executable_path -o main
./main

# Windows
clang -I. main.c css_inline.dll.lib -o main.exe
main.exe
```

On other platforms, build the library from source with Rust installed:

```shell
git clone https://github.com/Stranger6667/css-inline
cd css-inline/crates/css-inline-c
cargo build --release
```

The library lands in `../../target/release/`.

## Usage

The header declares two inlining functions that take the options on every call (to reuse one configuration, see [Reusing an inliner](#reusing-an-inliner)):

```c
enum CssResult css_inline_to(const struct CssInlinerOptions *options,
                             const char *input,
                             char *output,
                             size_t output_size);

enum CssResult css_inline_fragment_to(const struct CssInlinerOptions *options,
                                      const char *input,
                                      const char *css,
                                      char *output,
                                      size_t output_size);
```

All strings are NUL-terminated UTF-8. `output` is a buffer you own, `output_size` its size in bytes. The header typedefs `CssResult`, `CssInlinerOptions` and `CssInliner`, so the examples use the bare names. Create options with `css_inliner_options_new()` and release them with `css_inliner_options_free()`.

```c
#include "css_inline.h"
#include <stdio.h>

#define OUTPUT_SIZE 1024

int main(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  const char input[] =
    "<html>"
      "<head>"
        "<style>h1 {color : red}</style>"
      "</head>"
      "<body>"
        "<h1>Test</h1>"
      "</body>"
    "</html>";
  char output[OUTPUT_SIZE];
  CssResult res = css_inline_to(options, input, output, sizeof(output));
  if (res == CSS_RESULT_OK) {
    printf("Inlined CSS: %s\n", output);
    // Inlined CSS: <html><head></head><body><h1 style="color: red;">Test</h1></body></html>
  } else {
    printf("Inlining failed with CssResult %d\n", res);
  }
  css_inliner_options_free(options);
  return 0;
}
```

`css_inline_to()` writes the result into your buffer and NUL-terminates it. The library cannot report the result size in advance. If the result plus the NUL byte does not fit, the call returns `CSS_RESULT_IO_ERROR`, and the buffer holds the first `output_size - 1` bytes with no NUL terminator. Do not read it as a string.

`CSS_RESULT_IO_ERROR` also covers a failed read of a local stylesheet (for example, permission denied). The library loads stylesheets before writing any output, so that failure leaves the buffer untouched. Set `output[0] = '\0'` before the call: after `CSS_RESULT_IO_ERROR`, a non-empty first byte means the buffer was too small. Retry with a larger buffer up to a cap you choose:

```c
#include "css_inline.h"
#include <stdio.h>
#include <stdlib.h>

#define MAX_OUTPUT_SIZE (16 * 1024 * 1024)

int main(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  const char input[] = "<html><head><style>h1 {color: red}</style></head><body><h1>Test</h1></body></html>";
  size_t size = 16;
  char *output = NULL;
  CssResult res;
  do {
    char *grown = realloc(output, size);
    if (!grown) {
      break;
    }
    output = grown;
    output[0] = '\0';
    res = css_inline_to(options, input, output, size);
    size *= 2;
  } while (res == CSS_RESULT_IO_ERROR && output[0] != '\0' && size <= MAX_OUTPUT_SIZE);
  if (output && res == CSS_RESULT_OK) {
    printf("Inlined CSS: %s\n", output);
  }
  free(output);
  css_inliner_options_free(options);
  return 0;
}
```

`css-inline` adds missing `html`, `head` and `body` tags, so the output is a complete HTML document.

To inline CSS into an HTML fragment, call `css_inline_fragment_to()` with the fragment and the CSS. `css` must not be `NULL`; pass `""` when you have no CSS. `<style>` tags inside the fragment apply too. The function drops structural tags (`<html>`, `<head>`, `<body>`) and keeps their contents. Use `css_inline_to()` to keep the full document structure:

```c
#include "css_inline.h"
#include <stdio.h>

#define OUTPUT_SIZE 1024

int main(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  const char fragment[] =
    "<main>"
      "<h1>Hello</h1>"
      "<section>"
      "<p>who am i</p>"
      "</section>"
    "</main>";

  const char css[] =
    "p {"
      "color: red;"
    "}"
    "h1 {"
      "color: blue;"
    "}";
  char output[OUTPUT_SIZE];
  CssResult res = css_inline_fragment_to(options, fragment, css, output, sizeof(output));
  if (res == CSS_RESULT_OK) {
    printf("Inlined CSS: %s\n", output);
    // Inlined CSS: <main><h1 style="color: blue;">Hello</h1><section><p style="color: red;">who am i</p></section></main>
  } else {
    printf("Inlining failed with CssResult %d\n", res);
  }
  css_inliner_options_free(options);
  return 0;
}
```

### Reusing an inliner

`css_inline_to()` and `css_inline_fragment_to()` build a new inliner on every call. To inline many documents with the same options, create an inliner once and reuse it. It parses `extra_css` once, and with `cache` set, it keeps cached stylesheets between calls. The stylesheet cache is only supported by `css_inliner_new()`:

```c
#include "css_inline.h"
#include <stdio.h>

#define OUTPUT_SIZE 1024

int main(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  if (css_inliner_options_set_extra_css(options, "h1 { color: blue; }") != CSS_RESULT_OK ||
      css_inliner_options_set_link_tags(options, "inline") != CSS_RESULT_OK ||
      css_inliner_options_set_cache(options, 8) != CSS_RESULT_OK) {
    css_inliner_options_free(options);
    return 1;
  }
  CssInliner *inliner = NULL;
  CssResult res = css_inliner_new(options, &inliner);
  css_inliner_options_free(options);
  if (res != CSS_RESULT_OK) {
    return 1;
  }
  const char *documents[] = {"<h1>First</h1>", "<h1>Second</h1>"};
  char output[OUTPUT_SIZE];
  for (int i = 0; i < 2; i++) {
    if (css_inliner_inline_to(inliner, documents[i], output, sizeof(output)) == CSS_RESULT_OK) {
      printf("Inlined CSS: %s\n", output);
    }
  }
  css_inliner_free(inliner);
  return 0;
}
```

`css_inliner_new()` copies everything it needs from `options`, so the options may be freed once it returns. It sets `inliner` to `NULL` on failure. `css_inliner_inline_fragment_to()` takes the inliner, the fragment and the CSS. Several threads may use one inliner at the same time. Release it with `css_inliner_free()`; passing `NULL` does nothing.

### Return values

All inlining functions and option setters return a `CssResult`. `CSS_RESULT_OK` is `0`; any other value is an error:

| Value | Meaning |
|-------|---------|
| `CSS_RESULT_MISSING_STYLESHEET` | A local stylesheet file is missing |
| `CSS_RESULT_REMOTE_STYLESHEET_NOT_AVAILABLE` | A remote stylesheet failed to load |
| `CSS_RESULT_IO_ERROR` | I/O failure, or the output buffer is too small |
| `CSS_RESULT_NULL_OPTIONS` | The options, the inliner, or the `out` argument of `css_inliner_new()` is `NULL` |
| `CSS_RESULT_INVALID_URL` | `base_url` or `rewrite_urls_against` is not a valid URL or not UTF-8 |
| `CSS_RESULT_INVALID_EXTRA_CSS` | `extra_css` is not UTF-8 |
| `CSS_RESULT_INVALID_INPUT_STRING` | The HTML or CSS input is not UTF-8 |
| `CSS_RESULT_INVALID_CACHE_SIZE` | The stylesheet cache size is `0` |
| `CSS_RESULT_INVALID_MEDIA_TYPE` | `media_type` is not UTF-8 |
| `CSS_RESULT_CACHE_REQUIRES_INLINER` | `cache` is set in `css_inline_to()` or `css_inline_fragment_to()`; use `css_inliner_new()` |
| `CSS_RESULT_INVALID_TEMPLATE_SYNTAX` | `template_syntax` is not a known syntax name, or a template delimiter is `NULL` or not UTF-8 |
| `CSS_RESULT_INVALID_TAG_HANDLING` | `style_tags` or `link_tags` is not a known name or not UTF-8 |
| `CSS_RESULT_INVALID_KEEP_UNINLINED_CSS` | `keep_uninlined_css` is not a known name or not UTF-8 |
| `CSS_RESULT_UNUSED_LOADING_OPTIONS` | `base_url` or `cache` is set while `link_tags` is not `"inline"` |

### Configuration

Each option has a setter, `css_inliner_options_set_<option>(options, value)`. Call them before passing the options to `css_inline_to()`, `css_inline_fragment_to()` or `css_inliner_new()`; the same options can serve any number of calls. String setters copy and validate the string, and `NULL` restores the default. A rejected value leaves the option unchanged:

```c
#include "css_inline.h"
#include <stdbool.h>

int main(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  if (css_inliner_options_set_link_tags(options, "inline") != CSS_RESULT_OK) {
    // Handle the error
  }
  if (css_inliner_options_set_base_url(options, "https://example.com/") != CSS_RESULT_OK) {
    // Handle the error
  }
  char input[] = "...";
  char output[256];
  if (css_inline_to(options, input, output, sizeof(output)) != CSS_RESULT_OK) {
    // Handle the error
  }
  css_inliner_options_free(options);
  return 0;
}
```

Options:

- `style_tags` (`const char *`). What happens to `style` tags and their CSS: `"keep"` and `"remove"` keep or remove the tags without inlining, `"inline"` inlines and removes them. Default: `NULL`, which inlines and removes them
- `link_tags` (`const char *`). What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `"keep"` or `"remove"` for untrusted HTML. Default: `NULL`, which keeps them as written
- `keep_uninlined_css` (`const char *`). Which CSS that was not inlined stays in the output: `"none"`, `"at_rules"` (such as `@media` or `@font-face`), `"used_at_rules"` (at-rules without the rules inside them that match no element), `"all"` (every rule that was not inlined, such as `a:hover`) or `"used"` (`"all"` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `extra_css` keep it in a new `style` tag at the end of `head`. Default: `NULL`, which keeps at-rules
- `minify_css`. Remove trailing semicolons and spaces between properties and values. Default: `false`
- `base_url` (`const char *`). Base URL for relative stylesheet `link` hrefs. Use the `file://` scheme to load stylesheets from your filesystem. Default: `NULL`
- `rewrite_urls_against` (`const char *`). Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL. Default: `NULL`
- `cache` (`size_t`). Cache up to this many external stylesheets. `0` returns `CSS_RESULT_INVALID_CACHE_SIZE`. Only supported by [a reusable inliner](#reusing-an-inliner). Default: no caching
- `extra_css` (`const char *`). Extra CSS to inline. Default: `NULL`
- `preallocate_node_capacity` (`size_t`). **Advanced**. Number of HTML nodes to preallocate during parsing. Set it to your expected node count to avoid reallocations. Default: `32`
- `css_to_attributes`. Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it. Default: `false`
- `resolve_css_variables`. Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations. Default: `false`
- `media_type` (`const char *`). Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when this option is unset. Default: `NULL`
- `keep_classes`. Keep `class` attributes in the output. When disabled, class selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keep_ids`. Keep `id` attributes in the output. When disabled, id selectors in kept `<style>` blocks and at-rules match nothing. Default: `true`
- `keep_important`. Keep `!important` in declarations inlined from stylesheets. Default: `true`
- `template_syntax` (`const char *`, added with `css_inliner_options_add_template_syntax()` once per syntax). Keep template code in this syntax as written, for HTML that a template engine renders after inlining: `"handlebars"`, `"jinja"` (also Django, Nunjucks, Twig, Liquid), `"erb"` (also EJS), `"php"`, `"blade"`, `"freemarker"`. Default: none
- `template_delimiters` (two `const char *`, added with `css_inliner_options_add_template_delimiters()` once per pair). Keep template code between these start and end delimiters as written, e.g. `"{"` and `"}"` for Smarty. Default: none

With the defaults, `link` tags stay as written and no stylesheet is loaded. Set `link_tags` to `"inline"` to load the stylesheets they reference, over the network or from local files.

`base_url` and `cache` apply only with `link_tags` set to `"inline"`; with any other `link_tags`, inlining returns `CSS_RESULT_UNUSED_LOADING_OPTIONS`.

To skip inlining for an HTML tag and keep its URLs as written by `rewrite_urls_against`, add the `data-css-inline="ignore"` attribute:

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

To keep a `style` tag in the output, add `data-css-inline="keep"`, for example to keep `@media` queries for responsive emails.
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

HTML attributes cannot hold at-rules, so `css-inline` inlines the regular rules and keeps the at-rules, such as `@media` queries, in their `style` tag.
Set `keep_uninlined_css` to `"none"` to drop them.

```html
<head>
  <!-- "color:blue" will get inlined into <h1> but @media will be kept in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

With `minify_css` set to `true`, `css-inline` removes trailing semicolons and spaces between properties and values in inlined styles.

```html
<head>
  <!-- With minify_css=true, the <h1> will have `style="color:blue;font-weight:bold"` -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

## Migrating from 0.29

The removed `css_inliner_options_set_<option>` setters and their replacements:

| 0.29                                                             | Replacement                               |
|------------------------------------------------------------------|-------------------------------------------|
| `inline_style_tags(false)`                                       | `style_tags("remove")`                    |
| `inline_style_tags(false)`, `keep_style_tags(true)`              | `style_tags("keep")`                      |
| `keep_style_tags(true)`                                          | `keep_uninlined_css("all")`               |
| `remove_inlined_selectors(true)`                                 | `keep_uninlined_css("all")`               |
| `remove_inlined_selectors(true)`, `remove_unused_at_rules(true)` | `keep_uninlined_css("used")`              |
| `keep_at_rules(false)` (default)                                 | `keep_uninlined_css("none")`              |
| `keep_at_rules(true)`                                            | `keep_uninlined_css("at_rules")`          |
| `keep_at_rules(true)`, `remove_unused_at_rules(true)`            | `keep_uninlined_css("used_at_rules")`     |
| `load_remote_stylesheets(true)` (default)                        | `link_tags("inline")`                     |
| `load_remote_stylesheets(false)`                                 | `link_tags("remove")`                     |
| `load_remote_stylesheets(false)`, `keep_link_tags(true)`         | `link_tags("keep")`                       |
| `apply_width_attributes(true)`, `apply_height_attributes(true)`  | `css_to_attributes(true)`                 |
| `CSS_RESULT_UNSUPPORTED_FRAGMENT_OPTION`                         | Not needed: fragments accept every option |

## License

This project uses the [MIT license](https://opensource.org/licenses/MIT).
