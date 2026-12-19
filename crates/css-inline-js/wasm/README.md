# css-inline

## @css-inline/css-inline-wasm

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="npm" src="https://img.shields.io/npm/v/@css-inline/css-inline-wasm.svg?style=flat-square" height="20">](https://www.npmjs.com/package/@css-inline/css-inline-wasm)
[<img alt="codecov.io" src="https://img.shields.io/codecov/c/gh/Stranger6667/css-inline?logo=codecov&style=flat-square&token=tOzvV4kDY0" height="20">](https://app.codecov.io/github/Stranger6667/css-inline)

`css-inline` inlines CSS into HTML `style` attributes. This package is its **WebAssembly** build for browsers and bundlers.

## Installation

```shell
npm i @css-inline/css-inline-wasm
```

The package ships TypeScript types (`index.d.ts`).

## Usage

With a bundler or ESM:

```javascript
import { initWasm, inline, inlineFragment } from "@css-inline/css-inline-wasm";

// `initWasm` is async and runs once: wait for it before calling `inline`
await initWasm(fetch("https://unpkg.com/@css-inline/css-inline-wasm@0.29.1/index_bg.wasm"));

const html = inline("<html><head><style>h1 { color:blue; }</style></head><body><h1>Big Text</h1></body></html>");
// <html><head></head><body><h1 style="color: blue;">Big Text</h1></body></html>

const fragment = inlineFragment("<h1>Big Text</h1>", "h1 { color: red; }");
// <h1 style="color: red;">Big Text</h1>
```

In Node.js, pass the file contents:

```javascript
import { readFile } from "node:fs/promises";
import { initWasm, inline } from "@css-inline/css-inline-wasm";

await initWasm(readFile(new URL(import.meta.resolve("@css-inline/css-inline-wasm/index_bg.wasm"))));
```

From a CDN, the script defines a global `cssInline`. Pin the version in both URLs to the release you want; unpinned URLs load the latest:

```html
<iframe id="output"></iframe>
<script src="https://unpkg.com/@css-inline/css-inline-wasm@0.29.1"></script>
<script>
  cssInline.initWasm(fetch("https://unpkg.com/@css-inline/css-inline-wasm@0.29.1/index_bg.wasm")).then(() => {
    const inlinedHtml = cssInline.inline("<html><head><style>h1 { color:blue; }</style></head><body><h1>Big Text</h1></body></html>");
    document.getElementById("output").srcdoc = inlinedHtml;
  });
</script>
```

## API

- `initWasm(moduleOrPath)`: load the `.wasm` module. Accepts a URL, `Response`, `BufferSource`, `WebAssembly.Module` or a promise of one.
- `inline(html, options?)`
- `inlineFragment(html, css, options?)`: `css` is a CSS string.
- `inlineMany(htmls, options?)` and `inlineManyFragments(htmls, css, options?)`: inline several documents one after another and return the results in input order. `inlineManyFragments` applies one `css` string to every fragment.
- `new CssInliner(options?)`: reusable inliner with `inline`, `inlineFragment`, `inlineMany`, `inlineManyFragments`, `inlineAsync` and `inlineFragmentAsync` methods. It parses `extraCss` once. Call `free()` when done.
- `version()`

Options match the [Node.js package](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-js#configuration):
`styleTags`, `linkTags`, `keepUninlinedCss`, `minifyCss`, `baseUrl`, `extraCss`, `preallocateNodeCapacity`, `cssToAttributes`, `resolveCssVariables`, `mediaType`, `keepClasses`, `keepIds`, `keepImportant`, `rewriteUrlsAgainst`, `templateSyntax`, `templateDelimiters`.

Errors are `Error` objects with the same `code` property as in the [Node.js package](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-js#errors).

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

## Playground

Try `css-inline` in the WebAssembly-powered [playground](https://css-inline.org/).

## Remote stylesheets

`inlineAsync` and `inlineFragmentAsync` return a `Promise` and load remote `link` stylesheets with `fetch`.
In browsers, the server hosting a stylesheet must allow cross-origin requests (CORS).
They load `link` stylesheets only with `linkTags: "inline"`. On a server, do not set it for untrusted HTML: a `link` tag can point to any URL the process can reach.

```javascript
const inlined = await inlineAsync(html, {
  linkTags: "inline",
  baseUrl: "https://example.com/",
});
```

`baseUrl` applies only with `linkTags: "inline"`; with any other `linkTags`, inlining throws an error with code `UnusedLoadingOptions`.

## Restrictions

The WASM module cannot read the filesystem, and the synchronous `inline` and `inlineFragment` cannot load any `link` stylesheet.
With `linkTags: "inline"`, they throw an `Error` with `code` `Io`:

- Remote URL: `Loading remote stylesheets is not supported on WASM: <url>`. Use `inlineAsync` instead.
- `file://` or a relative `href` without an `http(s)` `baseUrl`: `Loading local files is not supported on WASM: <url>`

`inlineAsync` and `inlineFragmentAsync` throw the same local file error, and `<error>: <url>` when a fetch fails.

`link` tags are kept without loading by default. To skip one `link` tag with `linkTags: "inline"`, add `data-css-inline="ignore"` to it.

Add the skipped CSS through `extraCss` if you need it.

Other errors are `Error` objects too, e.g. an invalid `baseUrl` throws code `InvalidUrl` with `relative URL without a base: <value>`.

## License

Licensed under the [MIT license](https://opensource.org/licenses/MIT).
