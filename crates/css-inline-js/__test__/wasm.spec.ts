import { promises as fs } from "fs";
import { join } from "path";

import test from "ava";

import {
  CssInliner,
  inline,
  inlineAsync,
  inlineFragment,
  inlineFragmentAsync,
  inlineMany,
  inlineManyFragments,
  initWasm,
} from "../wasm";

test.before(async () => {
  await initWasm(fs.readFile(join(__dirname, "../wasm/index_bg.wasm")));
});

test("default inlining", (t) => {
  t.is(
    inline(
      "<html><head><style>h1 { color:red; }</style></head><body><h1>Test</h1></body></html>",
    ),
    '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
  );
});

test("keep uninlined css deletes an emptied style tag", (t) => {
  t.is(
    inline(
      "<html><head><style>h1 { color:red; }</style></head><body><h1>Test</h1></body></html>",
      { keepUninlinedCss: "all" },
    ),
    '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
  );
});

test("valid baseURL", (t) => {
  t.is(
    inline(
      "<html><head><style>h1 { color:red; }</style></head><body><h1>Test</h1></body></html>",
      { baseUrl: "http://127.0.0.1", linkTags: "inline" },
    ),
    '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
  );
});

test("invalid baseURL", (t) => {
  const error = t.throws(() => {
    inline(
      "<html><head><style>h1 { color:red; }</style></head><body><h1>Test</h1></body></html>",
      { baseUrl: "foo" },
    );
  });
  t.is(error.code, "InvalidUrl");
  t.is(error.message, "relative URL without a base: foo");
});

test("unknown option", (t) => {
  const error = t.throws(() => {
    inline("<html><head></head><body></body></html>", {
      keepStyleTag: true,
    } as any);
  });
  t.is(error.message, "unknown option `keepStyleTag`");
});

const removedOptions = [
  ["inlineStyleTags", "`styleTags`"],
  [
    "keepStyleTags",
    '`styleTags: "keep"`, or `keepUninlinedCss: "all"` with inlining',
  ],
  ["keepLinkTags", '`linkTags: "keep"`'],
  ["keepAtRules", '`keepUninlinedCss: "at_rules"`'],
  ["loadRemoteStylesheets", "`linkTags`"],
  ["removeInlinedSelectors", '`keepUninlinedCss: "all"`'],
  [
    "removeUnusedAtRules",
    '`keepUninlinedCss: "used_at_rules"` or `keepUninlinedCss: "used"`',
  ],
  ["applyWidthAttributes", "`cssToAttributes`"],
  ["applyHeightAttributes", "`cssToAttributes`"],
] as const;

const entryPoints = {
  inline: (options: any) => inline("<h1>A</h1>", options),
  inlineFragment: (options: any) =>
    inlineFragment("<h1>A</h1>", "h1 { color: red; }", options),
  inlineAsync: (options: any) => inlineAsync("<h1>A</h1>", options),
  inlineFragmentAsync: (options: any) =>
    inlineFragmentAsync("<h1>A</h1>", "h1 { color: red; }", options),
  inlineMany: (options: any) => inlineMany(["<h1>A</h1>"], options),
  inlineManyFragments: (options: any) =>
    inlineManyFragments(["<h1>A</h1>"], "h1 { color: red; }", options),
  CssInliner: (options: any) => new CssInliner(options),
};

for (const [name, replacement] of removedOptions) {
  for (const [entryPoint, call] of Object.entries(entryPoints)) {
    test(`removed option ${name} in ${entryPoint}`, async (t) => {
      const error = await t.throwsAsync(async () => call({ [name]: true }));
      t.is(error.message, `\`${name}\` was removed; use ${replacement}`);
    });
  }
}

test("invalid href", (t) => {
  const error = t.throws(() => {
    inline(
      "<html><head><link href='http:' rel='stylesheet' type='text/css'></head><body></body></html>",
      { linkTags: "inline" },
    );
  });
  t.is(error.code, "Io");
  t.is(
    error.message,
    "Loading remote stylesheets is not supported on WASM: http:",
  );
});

test("unsupported network operation", (t) => {
  const error = t.throws(() => {
    inline(
      "<html><head><link href='http://127.0.0.1:1234/external.css' rel='stylesheet' type='text/css'></head><body></body></html>",
      { linkTags: "inline" },
    );
  });
  t.is(error.code, "Io");
  t.is(
    error.message,
    "Loading remote stylesheets is not supported on WASM: http://127.0.0.1:1234/external.css",
  );
});

test("unsupported filesystem operation", (t) => {
  const error = t.throws(() => {
    inline(
      "<html><head><link href='tests/external.css' rel='stylesheet' type='text/css'></head><body></body></html>",
      { linkTags: "inline" },
    );
  });
  t.is(error.code, "Io");
  t.is(
    error.message,
    "Loading local files is not supported on WASM: tests/external.css",
  );
});

test("inline fragment", (t) => {
  t.is(
    inlineFragment(
      `<main>
<h1>Hello</h1>
<section>
<p>who am i</p>
</section>
</main>
`,
      `p {
    color: red;
}

h1 {
    color: blue;
}`,
    ),
    `<main>\n<h1 style="color: blue;">Hello</h1>\n<section>\n<p style="color: red;">who am i</p>\n</section>\n</main>\n`,
  );
});

test("rewriteUrlsAgainst", (t) => {
  t.is(
    inline(
      '<html><head></head><body><a href="page.html"><img src="/logo.png"></a></body></html>',
      { rewriteUrlsAgainst: "https://example.com/mail/" },
    ),
    '<html><head></head><body><a href="https://example.com/mail/page.html"><img src="https://example.com/logo.png"></a></body></html>',
  );
});

test("remove classes", (t) => {
  t.is(
    inline(
      '<html><head><style>.a { color: blue; }</style></head><body><h1 class="a">Test</h1></body></html>',
      { keepClasses: false },
    ),
    '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
  );
});

test("remove ids", (t) => {
  t.is(
    inline(
      '<html><head><style>#a { color: blue; }</style></head><body><h1 id="a">Test</h1></body></html>',
      { keepIds: false },
    ),
    '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
  );
});

test("remove important", (t) => {
  t.is(
    inline(
      "<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>",
      { keepImportant: false },
    ),
    '<html><head></head><body><h1 style="color: blue;">T</h1></body></html>',
  );
});

test("css to attributes", (t) => {
  t.is(
    inline(
      "<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head><body><table><tr><td>a</td></tr></table></body></html>",
      { cssToAttributes: true },
    ),
    '<html><head></head><body><table align="center" style="margin: 0 auto;"><tbody><tr><td bgcolor="#ff0000" style="background-color: #ff0000;">a</td></tr></tbody></table></body></html>',
  );
});

const cssVariablesHtml =
  "<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>";

test("resolve css variables is off by default", (t) => {
  t.is(
    inline(cssVariablesHtml),
    '<html style="--c: red;"><head></head><body><h1 style="color: var(--c);">Test</h1></body></html>',
  );
});

test("media type", (t) => {
  t.is(
    inline(
      "<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>",
      { mediaType: "print", keepUninlinedCss: "none" },
    ),
    '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
  );
});

test("template syntax", (t) => {
  t.is(
    inline(
      "<html><head><style>td { color:red; }</style></head><body><table>{% for x in xs %}<tr><td>[[ x ]]</td></tr>{% endfor %}</table></body></html>",
      { templateSyntax: ["jinja"], templateDelimiters: [["[[", "]]"]] },
    ),
    '<html><head></head><body><table>{% for x in xs %}<tbody><tr><td style="color: red;">[[ x ]]</td></tr>{% endfor %}</tbody></table></body></html>',
  );
});

const tagHandlingStyle =
  "<style>h1 { color: blue; } h1:hover { color: red; }</style>";
const tagHandlingLink = '<link rel="stylesheet" href="missing.css">';
const inlinedH1 = '<h1 style="color: blue;">T</h1>';

for (const [value, head, body] of [
  ["keep", tagHandlingStyle, "<h1>T</h1>"],
  ["remove", "", "<h1>T</h1>"],
  ["inline", "", inlinedH1],
] as const) {
  test(`style tags ${value}`, (t) => {
    t.is(
      inline(
        `<html><head>${tagHandlingStyle}</head><body><h1>T</h1></body></html>`,
        { styleTags: value },
      ),
      `<html><head>${head}</head><body>${body}</body></html>`,
    );
  });
}

for (const [value, head] of [
  ["keep", tagHandlingLink],
  ["remove", ""],
] as const) {
  test(`link tags ${value}`, (t) => {
    t.is(
      inline(
        `<html><head>${tagHandlingLink}</head><body><h1>T</h1></body></html>`,
        { linkTags: value },
      ),
      `<html><head>${head}</head><body><h1>T</h1></body></html>`,
    );
  });
}

for (const option of ["styleTags", "linkTags"]) {
  test(`unknown ${option} value`, (t) => {
    const error = t.throws(() => {
      inline("<html></html>", { [option]: "drop" });
    });
    t.is(
      error.message,
      "unknown tag handling `drop`, expected one of: keep, remove, inline",
    );
  });
}

const keepUninlinedCssStyle =
  "<style>h1 { color: blue; } h1:hover { color: red; } .unused { color: red; } @media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>";

for (const [value, head] of [
  ["none", ""],
  [
    "at_rules",
    "<style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>",
  ],
  [
    "used_at_rules",
    "<style>@media (max-width: 600px) { h1 { color: red; } }</style>",
  ],
  [
    "all",
    "<style>h1:hover { color: red; }\n.unused { color: red; }\n@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>",
  ],
  [
    "used",
    "<style>h1:hover { color: red; }\n@media (max-width: 600px) { h1 { color: red; } }</style>",
  ],
] as const) {
  test(`keep uninlined css ${value}`, (t) => {
    t.is(
      inline(
        `<html><head>${keepUninlinedCssStyle}</head><body><h1>T</h1></body></html>`,
        { keepUninlinedCss: value },
      ),
      `<html><head>${head}</head><body>${inlinedH1}</body></html>`,
    );
  });
}

test("keep at-rules", (t) => {
  t.is(
    inline(
      "<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style></head><body><h1>T</h1></body></html>",
      { keepUninlinedCss: "at_rules" },
    ),
    `<html><head><style>@media (max-width: 600px) { h1 { color: red; } }</style></head><body>${inlinedH1}</body></html>`,
  );
});

for (const option of ["keepUninlinedCss"]) {
  test(`unknown ${option} value`, (t) => {
    const error = t.throws(() => {
      inline("<html></html>", { [option]: "some" });
    });
    t.is(
      error.message,
      "unknown keep_uninlined_css value `some`, expected one of: none, at_rules, used_at_rules, all, used",
    );
  });
}

test("unknown template syntax", (t) => {
  const error = t.throws(() => {
    inline("<html></html>", { templateSyntax: ["django"] });
  });
  t.is(
    error.message,
    "unknown template syntax `django`, expected one of: handlebars, jinja, erb, php, blade, freemarker",
  );
});

test("resolve css variables", (t) => {
  const result = inline(cssVariablesHtml, { resolveCssVariables: true });
  t.is(
    result,
    '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
  );
  t.false(result.includes("var("));
  t.false(result.includes("--c"));
});

test("async remote stylesheet", async (t) => {
  t.is(
    await inlineAsync(
      "<html><head><link href='http://127.0.0.1:1234/external.css' rel='stylesheet'></head><body><h1>Test</h1></body></html>",
      { linkTags: "inline" },
    ),
    '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
  );
});

test("async relative remote stylesheet", async (t) => {
  t.is(
    await inlineAsync(
      "<html><head><link href='external.css' rel='stylesheet'></head><body><h1>Test</h1></body></html>",
      { baseUrl: "http://127.0.0.1:1234/", linkTags: "inline" },
    ),
    '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
  );
});

test("async fragment with remote stylesheet", async (t) => {
  t.is(
    await inlineFragmentAsync(
      "<link href='http://127.0.0.1:1234/external.css' rel='stylesheet'><h1>Test</h1><h2>Sub</h2>",
      "h2 { color: red; }",
      { linkTags: "inline" },
    ),
    '<h1 style="color: blue;">Test</h1><h2 style="color: red;">Sub</h2>',
  );
});

test("async network error", async (t) => {
  const error = await t.throwsAsync(
    inlineAsync(
      "<html><head><link href='http://127.0.0.1:1/external.css' rel='stylesheet'></head><body></body></html>",
      { linkTags: "inline" },
    ),
  );
  t.is(error.code, "Network");
  t.true(error.message.endsWith(": http://127.0.0.1:1/external.css"));
});

test("async unsupported filesystem operation", async (t) => {
  const error = await t.throwsAsync(
    inlineAsync(
      "<html><head><link href='tests/external.css' rel='stylesheet'></head><body></body></html>",
      { linkTags: "inline" },
    ),
  );
  t.is(error.code, "Io");
  t.is(
    error.message,
    "Loading local files is not supported on WASM: tests/external.css",
  );
});

test("inliner reuses options across calls", async (t) => {
  const inliner = new CssInliner({ extraCss: "h1 { color: blue; }" });
  try {
    t.is(
      inliner.inline("<html><head></head><body><h1>Test</h1></body></html>"),
      '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
    );
    t.is(
      inliner.inlineFragment("<h1>Test</h1>", "h1 { margin: 0; }"),
      '<h1 style="color: blue;margin: 0;">Test</h1>',
    );
    t.is(
      await inliner.inlineFragmentAsync("<h1>Test</h1>", "h1 { margin: 0; }"),
      '<h1 style="color: blue;margin: 0;">Test</h1>',
    );
  } finally {
    inliner.free();
  }
});

test("inline many documents", (t) => {
  t.deepEqual(
    inlineMany(
      [
        "<html><head><style>h1 { color: red; }</style></head><body><h1>A</h1></body></html>",
        "<html><head><style>p { margin: 0; }</style></head><body><p>B</p></body></html>",
      ],
      { styleTags: "inline" },
    ),
    [
      '<html><head></head><body><h1 style="color: red;">A</h1></body></html>',
      '<html><head></head><body><p style="margin: 0;">B</p></body></html>',
    ],
  );
});

test("inline many fragments with one stylesheet", (t) => {
  t.deepEqual(
    inlineManyFragments(
      ["<h1>A</h1>", "<p>B</p>"],
      "h1 { color: red; } p { margin: 0; }",
    ),
    ['<h1 style="color: red;">A</h1>', '<p style="margin: 0;">B</p>'],
  );
});

test("inliner inlines many documents and fragments", (t) => {
  const inliner = new CssInliner({ extraCss: "h1 { color: blue; }" });
  t.deepEqual(
    inliner.inlineMany([
      "<html><head></head><body><h1>A</h1></body></html>",
      "<html><head></head><body><h1>B</h1></body></html>",
    ]),
    [
      '<html><head></head><body><h1 style="color: blue;">A</h1></body></html>',
      '<html><head></head><body><h1 style="color: blue;">B</h1></body></html>',
    ],
  );
  t.deepEqual(
    inliner.inlineManyFragments(["<h1>A</h1>", "<p>B</p>"], "p { margin: 0; }"),
    ['<h1 style="color: blue;">A</h1>', '<p style="margin: 0;">B</p>'],
  );
  inliner.free();
});

test("inline many fragments reports an error", (t) => {
  const error = t.throws(() => {
    inlineManyFragments(
      ["<link href='tests/external.css' rel='stylesheet'><h1>A</h1>"],
      "h1 { color: red; }",
      { linkTags: "inline" },
    );
  });
  t.is(error.code, "Io");
  t.is(
    error.message,
    "Loading local files is not supported on WASM: tests/external.css",
  );
});

test("defaults keep at-rules and link tags", (t) => {
  t.is(
    inline(
      '<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style><link rel="stylesheet" href="missing.css"></head><body><h1>T</h1></body></html>',
    ),
    '<html><head><style>@media (max-width: 600px) { h1 { color: red; } }</style><link rel="stylesheet" href="missing.css"></head><body><h1 style="color: blue;">T</h1></body></html>',
  );
});

const unusedLoadingOptions = (names: string[]) =>
  names.length === 1
    ? `\`${names[0]}\` is used only with \`link_tags="inline"\`: set \`link_tags="inline"\` or remove it`
    : `${names
        .slice(0, -1)
        .map((name) => `\`${name}\``)
        .join(
          ", ",
        )} and \`${names[names.length - 1]}\` are used only with \`link_tags="inline"\`: set \`link_tags="inline"\` or remove them`;

for (const linkTags of [undefined, "keep", "remove"]) {
  test(`baseUrl with linkTags ${linkTags}`, async (t) => {
    const html = '<link rel="stylesheet" href="a.css"><h1>T</h1>';
    const options = { baseUrl: "http://127.0.0.1:1234/", linkTags };
    for (const call of [
      () => inline(html, options),
      () => inlineFragment(html, "", options),
      () => inlineMany([html], options),
      () => inlineManyFragments([html], "", options),
      () => new CssInliner(options).inline(html),
    ]) {
      const error = t.throws(call);
      t.is(error.code, "UnusedLoadingOptions");
      t.is(error.message, unusedLoadingOptions(["base_url"]));
    }
    for (const call of [
      () => inlineAsync(html, options),
      () => inlineFragmentAsync(html, "", options),
    ]) {
      const error = await t.throwsAsync(call);
      t.is(error.code, "UnusedLoadingOptions");
    }
  });
}

test("baseUrl with linkTags inline", (t) => {
  t.is(
    inline("<h1>T</h1>", {
      baseUrl: "http://127.0.0.1:1234/",
      linkTags: "inline",
    }),
    "<html><head></head><body><h1>T</h1></body></html>",
  );
});
