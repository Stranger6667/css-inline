# css-inline

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="maven central" src="https://img.shields.io/maven-central/v/org.css-inline/css-inline?style=flat-square&labelColor=555555&logo=apachemaven" height="20">](https://central.sonatype.com/artifact/org.css-inline/css-inline)

Java bindings for `css-inline`, a library that inlines CSS into HTML `style` attributes. Use it to prepare HTML emails or to embed HTML into third-party web pages.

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
    <h1 style="color:blue;">Big Text</h1>
  </body>
</html>
```

## Features

- Parses HTML and CSS with Mozilla Servo components (`html5ever`, `cssparser`, `selectors`)
- Inlines CSS from `style` and `link` tags
- Removes `style` and `link` tags
- Loads external stylesheets over HTTP(S) and from local files
- Caches external stylesheets (opt-in)
- Runs on Linux, Windows and macOS (see [Platform Support](#platform-support))
- Supports HTML5 & CSS3

## Installation

The package is published to Maven Central.

**Gradle (Groovy DSL):**
```gradle
dependencies {
    implementation 'org.css-inline:css-inline:0.29.1'
}
```

**Maven:**
```xml
<dependency>
    <groupId>org.css-inline</groupId>
    <artifactId>css-inline</artifactId>
    <version>0.29.1</version>
</dependency>
```

### Platform Support

The JAR bundles native libraries for:

- **Linux** x86_64
- **Linux** aarch64
- **macOS** x86_64
- **macOS** aarch64 (Apple Silicon)
- **Windows** x86_64

It requires Java 17+ on a 64-bit JVM. On other platforms, including musl, the first use of `CssInline` throws `UnsatisfiedLinkError`, and later uses throw `NoClassDefFoundError`. To load a library you built with `cargo build --release -p css-inline-java` instead of the bundled one, pass its absolute path: `-Dorg.cssinline.library.path=/path/to/libcss_inline_java.so`.

On JDK 24+, loading the native library prints a restricted method warning. To silence it, start the JVM with `--enable-native-access=ALL-UNNAMED` when the jar is on the class path, or `--enable-native-access=org.cssinline` when it is on the module path.

## Usage

```java
import org.cssinline.CssInline;

public class Example {
    public static void main(String[] args) {
        String html = """
            <html>
            <head>
                <style>h1 { color:blue; }</style>
            </head>
            <body>
                <h1>Big Text</h1>
            </body>
            </html>""";

        String inlined = CssInline.inline(html);
        System.out.println(inlined);
    }
}
```

To change the defaults, build a `CssInlineConfig`:

```java
import org.cssinline.CssInline;
import org.cssinline.CssInlineConfig;
import org.cssinline.KeepUninlinedCss;
import org.cssinline.TagHandling;

public class ConfigExample {
    public static void main(String[] args) {
        String html = "...";

        CssInlineConfig config = new CssInlineConfig.Builder()
            .setLinkTags(TagHandling.INLINE)
            .setKeepUninlinedCss(KeepUninlinedCss.USED_AT_RULES)
            .setBaseUrl("https://example.com/")
            .build();

        String inlined = CssInline.inline(html, config);
    }
}
```

- **`setStyleTags(TagHandling)`** - What happens to `style` tags and their CSS: `TagHandling.KEEP` and `TagHandling.REMOVE` keep or remove the tags without inlining, `TagHandling.INLINE` inlines and removes them (default: `TagHandling.INLINE`)
- **`setLinkTags(TagHandling)`** - What happens to `link` tags and their CSS, with the same values. Inlining loads stylesheets over the network or from local files: a `link` tag can point to any URL the process can reach or any file it can read, so use `TagHandling.KEEP` or `TagHandling.REMOVE` for untrusted HTML (default: `TagHandling.KEEP`)
- **`setKeepUninlinedCss(KeepUninlinedCss)`** - Which CSS that was not inlined stays in the output: `KeepUninlinedCss.NONE`, `KeepUninlinedCss.AT_RULES` (such as `@media` or `@font-face`), `KeepUninlinedCss.USED_AT_RULES` (at-rules without the rules inside them that match no element), `KeepUninlinedCss.ALL` (every rule that was not inlined, such as `a:hover`) or `KeepUninlinedCss.USED` (`ALL` without rules that match no element). Inlined `style` tags keep it in place; inlined `link` tags and `setExtraCss` keep it in a new `style` tag at the end of `head` (default: `KeepUninlinedCss.AT_RULES`)
- **`setMinifyCss(boolean)`** - Remove trailing semicolons and spaces between properties and values (default: `false`)
- **`setBaseUrl(String)`** - Base URL for relative stylesheet `link` hrefs (default: `null`)
- **`setRewriteUrlsAgainst(String)`** - Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes and in CSS `url()` values to absolute URLs against this base, e.g. `https://example.com/`. `url()` values from `link` stylesheets resolve against it too, not the stylesheet's own URL (default: `null`)
- **`setExtraCss(String)`** - Extra CSS to inline (default: `null`)
- **`setPreallocateNodeCapacity(int)`** - HTML node capacity; the setter throws `IllegalArgumentException` on negative values (default: `32`)
- **`setCssToAttributes(boolean)`** - Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email clients that ignore it (default: `false`)
- **`setResolveCssVariables(boolean)`** - Replace `var()` references with the values of the custom properties they refer to and drop the `--*` declarations (default: `false`)
- **`setMediaType(String)`** - Inline rules from `@media` blocks whose query lists this media type or `all`, e.g. `@media print` or `@media screen, print` for `print`. Queries with media features, such as `print and (min-width: 600px)`, never apply. An inlined block is not kept as an at-rule. `style` and `link` tags follow the same rule for their `media` attribute, matched against `screen` when no media type is set. (default: `null`)
- **`setKeepClasses(boolean)`** - Keep `class` attributes in the output; when disabled, class selectors in kept `<style>` blocks and at-rules match nothing (default: `true`)
- **`setKeepIds(boolean)`** - Keep `id` attributes in the output; when disabled, id selectors in kept `<style>` blocks and at-rules match nothing (default: `true`)
- **`setKeepImportant(boolean)`** - Keep `!important` in declarations inlined from stylesheets (default: `true`)
- **`setTemplateSyntax(TemplateSyntax...)`** - Keep template code in these syntaxes as written, for HTML that a template engine renders after inlining: `HANDLEBARS`, `JINJA` (also Django, Nunjucks, Twig, Liquid), `ERB` (also EJS), `PHP`, `BLADE`, `FREEMARKER` (default: none)
- **`addTemplateDelimiters(String, String)`** - Keep template code between these start and end delimiters as written, e.g. `"{"` and `"}"` for Smarty; call it once per pair (default: none)

To inline many documents with the same configuration, create one `CssInliner` and reuse it. It parses `extraCss` once and keeps its stylesheet cache across calls. It is thread-safe; close it to free native memory. `setCacheSize(int)` sets how many external stylesheets it caches (default: `0`, no cache); the static `CssInline` methods throw `IllegalArgumentException` on a config with a cache size:

```java
import org.cssinline.CssInliner;

CssInlineConfig config = new CssInlineConfig.Builder()
    .setExtraCss("h1 { color: blue; }")
    .setLinkTags(TagHandling.INLINE)
    .setCacheSize(5)
    .build();

try (CssInliner inliner = new CssInliner(config)) {
    String inlined = inliner.inline(html);
    String fragment = inliner.inlineFragment("<h1>Hello</h1>", "h1 { margin: 0; }");
}
```

`CssInline.inlineMany(htmls)` and `CssInline.inlineManyFragments(fragments, css)` inline several documents in parallel and return a `List<String>` in input order. `inlineManyFragments` applies one `css` string to every fragment. Both take an optional config, and `CssInliner` has the same methods without it:

```java
List<String> inlined = CssInline.inlineManyFragments(
    List.of("<h1>Hello</h1>", "<p>World</p>"),
    "h1 { color: blue; } p { margin: 0; }");
```

Inlining methods throw `org.cssinline.CssInlineException` (a `RuntimeException`) when inlining fails. Catch a subclass to handle one kind of failure:

- `MissingStylesheetException`: a stylesheet file does not exist
- `IoException`: a stylesheet file cannot be read
- `NetworkException`: a remote stylesheet cannot be loaded
- `InvalidUrlException`: invalid `setBaseUrl` or `setRewriteUrlsAgainst` value; it passes `build()` and fails here

`setBaseUrl` and `setCacheSize` apply only with `setLinkTags(TagHandling.INLINE)`; with any other link tags, inlining throws `IllegalArgumentException`.

### HTML Fragments

`CssInline.inlineFragment(fragment, css)` applies CSS to an HTML snippet that has no document structure. The `css` argument is required; `inlineFragment(fragment, css, config)` also takes a config. The output contains only the fragment markup: if the input has `<html>`, `<head>` or `<body>` tags, the output removes the tags and keeps their contents. Use `CssInline.inline` to keep the full document:

```java
import org.cssinline.CssInline;

public class FragmentExample {
    public static void main(String[] args) {
        String fragment = """
            <main>
            <h1>Hello</h1>
            <section>
            <p>who am i</p>
            </section>
            </main>""";

        String css = """
            p {
                color: red;
            }

            h1 {
                color: blue;
            }
            """;

        String inlined = CssInline.inlineFragment(fragment, css);
        System.out.println(inlined);
        // <main>
        // <h1 style="color: blue;">Hello</h1>
        // <section>
        // <p style="color: red;">who am i</p>
        // </section>
        // </main>
    }
}
```

### Special Attributes

To skip inlining for a tag and keep its URLs as written by `setRewriteUrlsAgainst`, add `data-css-inline="ignore"` to it:

```html
<head>
  <style>h1 { color:blue; }</style>
</head>
<body>
  <!-- The tag below won't receive additional styles -->
  <h1 data-css-inline="ignore">Big Text</h1>
</body>
```

The same attribute on a `link` or `style` tag excludes its CSS:

```html
<head>
  <!-- Styles below are ignored -->
  <style data-css-inline="ignore">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

To keep a `style` tag in the output, add `data-css-inline="keep"`. Responsive emails use this to keep `@media` queries in separate `style` tags.
The tag stays even when `setStyleTags` removes `style` tags.

```html
<head>
  <!-- Styles below are not removed -->
  <style data-css-inline="keep">h1 { color:blue; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

At-rules such as `@media` cannot go into a `style` attribute, so the inliner keeps them in their `style` tags and inlines the rest. `setKeepUninlinedCss(KeepUninlinedCss.NONE)` removes them.

```html
<head>
  <!-- "color:blue" will get inlined into <h1> but @media will be kept in <style> -->
  <style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

`setMinifyCss(true)` removes trailing semicolons and the spaces between properties and values in inlined styles.

```html
<head>
  <!-- With setMinifyCss(true), the <h1> will have `style="color:blue;font-weight:bold"` -->
  <style>h1 { color: blue; font-weight: bold; }</style>
</head>
<body>
  <h1>Big Text</h1>
</body>
```

## Migrating from 0.29

The removed `CssInlineConfig.Builder` setters and their replacements:

| 0.29                                                              | Replacement                                           |
|-------------------------------------------------------------------|-------------------------------------------------------|
| `setInlineStyleTags(false)`                                       | `setStyleTags(TagHandling.REMOVE)`                    |
| `setInlineStyleTags(false)`, `setKeepStyleTags(true)`             | `setStyleTags(TagHandling.KEEP)`                      |
| `setKeepStyleTags(true)`                                          | `setKeepUninlinedCss(KeepUninlinedCss.ALL)`           |
| `setRemoveInlinedSelectors(true)`                                 | `setKeepUninlinedCss(KeepUninlinedCss.ALL)`           |
| `setRemoveInlinedSelectors(true)`, `setRemoveUnusedAtRules(true)` | `setKeepUninlinedCss(KeepUninlinedCss.USED)`          |
| `setKeepAtRules(false)` (default)                                 | `setKeepUninlinedCss(KeepUninlinedCss.NONE)`          |
| `setKeepAtRules(true)`                                            | `setKeepUninlinedCss(KeepUninlinedCss.AT_RULES)`      |
| `setKeepAtRules(true)`, `setRemoveUnusedAtRules(true)`            | `setKeepUninlinedCss(KeepUninlinedCss.USED_AT_RULES)` |
| `setLoadRemoteStylesheets(true)` (default)                        | `setLinkTags(TagHandling.INLINE)`                     |
| `setLoadRemoteStylesheets(false)`                                 | `setLinkTags(TagHandling.REMOVE)`                     |
| `setLoadRemoteStylesheets(false)`, `setKeepLinkTags(true)`        | `setLinkTags(TagHandling.KEEP)`                       |
| `setApplyWidthAttributes(true)`, `setApplyHeightAttributes(true)` | `setCssToAttributes(true)`                            |
| `UnsupportedFragmentOptionException`                              | Not needed: fragments accept every option             |

## Performance

`css-inline` against [CSSBox](https://github.com/radkovo/CSSBox), average time per call (lower is better). Bold numbers show how many times slower CSSBox is:

|             | Size    | `css-inline 1.0.0`  | `CSSBox 5.0.2`          |
|-------------|---------|---------------------|-------------------------|
| Basic       | 230 B   | 7.32 µs             | 56.72 µs (**7.75x**)    |
| Realistic-1 | 8.58 KB | 76.91 µs            | 1.61 ms (**20.93x**)    |
| Realistic-2 | 4.30 KB | 53.94 µs            | 419.60 µs (**7.78x**)   |
| GitHub page | 1.81 MB | 14.89 ms            | 338.29 ms (**22.73x**)  |

Setup: JMH average-time mode, 1 fork, one 10 s warmup and three 10 s measurement iterations, stable `rustc 1.100`, `OpenJDK 27.0.1`, Ryzen 9 9950X. Inputs come from [`benchmarks/benchmarks.json`](../../benchmarks/benchmarks.json); the code is in [`CSSInlineBench.java`](src/jmh/java/org/cssinline/CSSInlineBench.java).

## License

This project is licensed under the terms of the [MIT license](https://opensource.org/licenses/MIT).
