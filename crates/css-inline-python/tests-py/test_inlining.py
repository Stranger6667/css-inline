import asyncio
import json
import re
import subprocess
import sys
import textwrap
from contextlib import suppress

import pytest
from hypothesis import given, provisional, settings
from hypothesis import strategies as st

import css_inline


def make_html(style: str, body: str) -> str:
    return "<html><head><style>{style}</style></head><body>{body}</body></html>".format(style=style, body=body)


SAMPLE_STYLE = """h1, h2 { color:red; }
strong { text-decoration:none }
p { font-size:2px }
p.footer { font-size: 1px}"""
SAMPLE_INLINED = """<h1 style="color: red;">Big Text</h1>
<p style="font-size: 2px;"><strong style="text-decoration: none;">Yes!</strong></p>
<p class="footer" style="font-size: 1px;">Foot notes</p>"""


@pytest.mark.parametrize(
    "func",
    (
        lambda html, **kwargs: css_inline.inline(html, **kwargs),
        lambda html, **kwargs: css_inline.inline_many([html], **kwargs),
        lambda html, **kwargs: css_inline.CSSInliner(**kwargs).inline(html),
        lambda html, **kwargs: css_inline.CSSInliner(**kwargs).inline_many([html]),
    ),
)
@pytest.mark.parametrize(
    "kwargs, expected",
    (
        ({"keep_style_tags": True}, make_html(SAMPLE_STYLE, SAMPLE_INLINED)),
        (
            {"keep_style_tags": False},
            "<html><head></head><body>{body}</body></html>".format(body=SAMPLE_INLINED),
        ),
    ),
)
def test_no_existing_style(func, kwargs, expected):
    html = make_html(
        SAMPLE_STYLE,
        """<h1>Big Text</h1>
<p><strong>Yes!</strong></p>
<p class="footer">Foot notes</p>""",
    )
    result = func(html, **kwargs)
    if isinstance(result, list):
        result = result[0]
    assert result == expected


def test_inline_many_wrong_type():
    with pytest.raises(TypeError):
        css_inline.inline_many([1])


def test_missing_stylesheet():
    with pytest.raises(css_inline.MissingStylesheetError, match="Missing stylesheet file: tests/missing.css"):
        css_inline.inline(
            """<html>
<head>
<link href="tests/missing.css" rel="stylesheet">
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"""
        )


def test_file_scheme():
    css_inline.inline(
        """<html>
<head>
<link href="external.css" rel="stylesheet">
</head>
<body>
<h1>Big Text</h1>
</body>
</html>""",
        base_url="file://tests-py/",
    )


@pytest.mark.parametrize(
    "href, kwargs",
    (
        ("http://127.0.0.1:1234/external.css", {}),
        ("../css-inline/tests/external.css", {}),
        ("external.css", {"base_url": "http://127.0.0.1:1234"}),
    ),
)
def test_remote_stylesheet(href, kwargs):
    inlined = css_inline.inline(
        f"""<html>
<head>
<link href="{href}" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 {{ color: red; }}
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>""",
        **kwargs,
    )
    assert (
        inlined
        == """<html><head>

<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">

</head>
<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"""
    )


@pytest.mark.parametrize(
    "href, kwargs",
    (
        ("http://127.0.0.1:1234/external.css", {}),
        ("../css-inline/tests/external.css", {}),
        ("external.css", {"base_url": "http://127.0.0.1:1234"}),
    ),
)
def test_inline_async(href, kwargs):
    inliner = css_inline.CSSInliner(**kwargs)
    html = f"""<html><head><link href="{href}" rel="stylesheet"></head><body><h1>Big Text</h1></body></html>"""

    async def run():
        return await inliner.inline_async(html)

    assert asyncio.run(run()) == inliner.inline(html)


def test_inline_async_concurrently():
    inliner = css_inline.CSSInliner()
    htmls = [
        f"""<html><head><link href="http://127.0.0.1:1234/external.css" rel="stylesheet"></head><body><h1>{i}</h1></body></html>"""
        for i in range(10)
    ]

    async def run():
        return await asyncio.gather(*(inliner.inline_async(html) for html in htmls))

    assert asyncio.run(run()) == inliner.inline_many(htmls)


def test_inline_async_error():
    inliner = css_inline.CSSInliner()

    async def run():
        return await inliner.inline_async('<html><head><link href="tests/missing.css" rel="stylesheet"></head></html>')

    with pytest.raises(css_inline.MissingStylesheetError, match="Missing stylesheet file: tests/missing.css"):
        asyncio.run(run())


def test_inline_fragment_async():
    inliner = css_inline.CSSInliner()
    html = "<main><h1>Hello</h1></main>"
    css = "h1 { color: blue; }"

    async def run():
        return await inliner.inline_fragment_async(html, css)

    assert asyncio.run(run()) == inliner.inline_fragment(html, css)


@pytest.mark.parametrize(
    "make_awaitable, expected",
    (
        (lambda inliner: inliner.inline_async("<h1>a</h1>"), "<html><head></head><body><h1>a</h1></body></html>"),
        (
            lambda inliner: inliner.inline_fragment_async("<h1>a</h1>", "h1 { color: blue; }"),
            '<h1 style="color: blue;">a</h1>',
        ),
    ),
)
def test_asyncio_run(make_awaitable, expected):
    assert asyncio.run(make_awaitable(css_inline.CSSInliner())) == expected


def test_invalid_base_url():
    with pytest.raises(css_inline.InvalidUrlError, match="relative URL without a base: foo"):
        css_inline.CSSInliner(base_url="foo")


def test_invalid_href():
    with pytest.raises(css_inline.NetworkError, match="builder error: http:"):
        css_inline.inline(
            """<html>
    <head>
    <link href="http:" rel="stylesheet">
    </head>
    <body>
    </body>
    </html>"""
        )


def test_unreadable_stylesheet():
    with pytest.raises(css_inline.IoError):
        css_inline.inline('<html><head><link href="tests-py" rel="stylesheet"></head><body></body></html>')


@pytest.mark.parametrize(
    "name",
    ("MissingStylesheetError", "IoError", "NetworkError", "UnsupportedFragmentOptionError", "InvalidUrlError"),
)
def test_errors_are_inline_errors(name):
    error = getattr(css_inline, name)
    assert issubclass(error, css_inline.InlineError)
    assert issubclass(error, ValueError)


@pytest.mark.parametrize("cache", (css_inline.StylesheetCache(), css_inline.StylesheetCache(size=3)))
def test_cache(cache):
    inliner = css_inline.CSSInliner(cache=cache)
    html = """<html>
<head>
<link href="http://127.0.0.1:1234/external.css" rel="stylesheet">
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"""
    assert (
        inliner.inline(html)
        == """<html><head>

</head>
<body>
<h1 style="color: blue;">Big Text</h1>

</body></html>"""
    )


@pytest.mark.parametrize(
    "func",
    (
        lambda cache: css_inline.inline("<p></p>", cache=cache),
        lambda cache: css_inline.inline_fragment("<p></p>", "", cache=cache),
        lambda cache: css_inline.inline_many(["<p></p>"], cache=cache),
        lambda cache: css_inline.inline_many_fragments(["<p></p>"], "", cache=cache),
    ),
)
def test_functions_reject_cache(func):
    with pytest.raises(TypeError, match="cache"):
        func(css_inline.StylesheetCache(size=3))


@pytest.mark.parametrize(
    "func",
    (
        lambda: css_inline.CSSInliner(True),
        lambda: css_inline.inline("<p></p>", True),
        lambda: css_inline.inline_fragment("<p></p>", "", True),
        lambda: css_inline.inline_many(["<p></p>"], True),
        lambda: css_inline.inline_many_fragments(["<p></p>"], "", True),
    ),
)
def test_options_are_keyword_only(func):
    with pytest.raises(TypeError):
        func()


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
EXPECTED_INLINED_FRAGMENT = (
    '<main>\n<h1 style="color: blue;">Hello</h1>\n<section>\n<p style="color: red;">who am i</p>\n</section>\n</main>'
)


@pytest.mark.parametrize(
    "kwargs, body, expected",
    (
        (
            {"template_syntax": ["jinja"]},
            "<table>{% for x in xs %}<tr><td>{{ x }}</td></tr>{% endfor %}</table>",
            '<table>{% for x in xs %}<tbody><tr><td style="color: red;">{{ x }}</td></tr>{% endfor %}</tbody></table>',
        ),
        (
            {"template_delimiters": [("[[", "]]")]},
            "<table>[[ for x ]]<tr><td>[[ x ]]</td></tr>[[ end ]]</table>",
            '<table>[[ for x ]]<tbody><tr><td style="color: red;">[[ x ]]</td></tr>[[ end ]]</tbody></table>',
        ),
    ),
)
def test_template_syntax(kwargs, body, expected):
    html = make_html("td { color: red; }", body)
    result = css_inline.inline(html, **kwargs)
    assert result == f"<html><head></head><body>{expected}</body></html>"
    assert css_inline.CSSInliner(**kwargs).inline(html) == result


def test_unknown_template_syntax():
    with pytest.raises(ValueError, match="unknown template syntax `django`"):
        css_inline.CSSInliner(template_syntax=["django"])


def test_inline_fragment():
    assert css_inline.inline_fragment(FRAGMENT, CSS) == EXPECTED_INLINED_FRAGMENT


def test_inline_fragment_method():
    assert css_inline.CSSInliner().inline_fragment(FRAGMENT, CSS) == EXPECTED_INLINED_FRAGMENT


def test_inline_fragment_keep_at_rules():
    with pytest.raises(
        css_inline.UnsupportedFragmentOptionError, match="`keep_at_rules` is not supported for fragment inlining"
    ):
        css_inline.inline_fragment(FRAGMENT, CSS, keep_at_rules=True)


def test_inline_many_fragments():
    assert css_inline.inline_many_fragments([FRAGMENT, FRAGMENT], CSS) == [
        EXPECTED_INLINED_FRAGMENT,
        EXPECTED_INLINED_FRAGMENT,
    ]


def test_inline_many_fragments_method():
    assert css_inline.CSSInliner().inline_many_fragments([FRAGMENT, FRAGMENT], CSS) == [
        EXPECTED_INLINED_FRAGMENT,
        EXPECTED_INLINED_FRAGMENT,
    ]


@pytest.mark.parametrize("size", (0, -1))
def test_invalid_cache_size(size):
    with pytest.raises(ValueError, match="Cache size must be an integer greater than zero") as excinfo:
        css_inline.StylesheetCache(size=size)
    assert excinfo.type is ValueError


def test_invalid_cache_size_type():
    with pytest.raises(TypeError):
        css_inline.StylesheetCache(size="foo")


@pytest.mark.parametrize(
    "func",
    (
        lambda: css_inline.CSSInliner(preallocate_node_capacity=-1),
        lambda: css_inline.inline("<p></p>", preallocate_node_capacity=-1),
    ),
)
def test_negative_preallocate_node_capacity(func):
    with pytest.raises(ValueError, match="preallocate_node_capacity must not be negative") as excinfo:
        func()
    assert excinfo.type is ValueError


def test_remove_inlined_selectors():
    html = "<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>"
    result = css_inline.inline(html, remove_inlined_selectors=True)
    assert (
        result
        == '<html><head><style>h2 { color: red; }</style></head><body><h1 style="color: blue;">Test</h1></body></html>'
    )


def test_remove_inlined_selectors_inliner():
    inliner = css_inline.CSSInliner(remove_inlined_selectors=True)
    html = "<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>"
    result = inliner.inline(html)
    assert (
        result
        == '<html><head><style>h2 { color: red; }</style></head><body><h1 style="color: blue;">Test</h1></body></html>'
    )


UNUSED_AT_RULES_HTML = "<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>"
UNUSED_AT_RULES_EXPECTED = (
    "<html><head><style>@media print { h1 { color: blue; } } </style></head><body><h1>Test</h1></body></html>"
)


def test_remove_unused_at_rules():
    result = css_inline.inline(UNUSED_AT_RULES_HTML, keep_at_rules=True, remove_unused_at_rules=True)
    assert result == UNUSED_AT_RULES_EXPECTED


def test_remove_unused_at_rules_inliner():
    inliner = css_inline.CSSInliner(keep_at_rules=True, remove_unused_at_rules=True)
    assert inliner.inline(UNUSED_AT_RULES_HTML) == UNUSED_AT_RULES_EXPECTED


CSS_VARIABLES_HTML = (
    "<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>"
)


def test_remove_classes():
    html = '<html><head><style>.a { color: blue; }</style></head><body><h1 class="a">Test</h1></body></html>'
    result = css_inline.inline(html, keep_classes=False)
    assert result == '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>'


def test_remove_classes_inliner():
    inliner = css_inline.CSSInliner(keep_classes=False)
    html = '<html><head><style>.a { color: blue; }</style></head><body><h1 class="a">Test</h1></body></html>'
    result = inliner.inline(html)
    assert result == '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>'


def test_remove_ids():
    html = '<html><head><style>#a { color: blue; }</style></head><body><h1 id="a">Test</h1></body></html>'
    result = css_inline.inline(html, keep_ids=False)
    assert result == '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>'


def test_remove_ids_inliner():
    inliner = css_inline.CSSInliner(keep_ids=False)
    html = '<html><head><style>#a { color: blue; }</style></head><body><h1 id="a">Test</h1></body></html>'
    result = inliner.inline(html)
    assert result == '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>'


def test_remove_important():
    html = "<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>"
    result = css_inline.inline(html, keep_important=False)
    assert result == '<html><head></head><body><h1 style="color: blue;">T</h1></body></html>'


def test_remove_important_inliner():
    inliner = css_inline.CSSInliner(keep_important=False)
    html = "<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>"
    result = inliner.inline(html)
    assert result == '<html><head></head><body><h1 style="color: blue;">T</h1></body></html>'


CSS_TO_ATTRIBUTES_HTML = (
    "<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head>"
    "<body><table><tr><td>a</td></tr></table></body></html>"
)


def test_css_to_attributes():
    result = css_inline.inline(CSS_TO_ATTRIBUTES_HTML, css_to_attributes=True)
    assert result == (
        '<html><head></head><body><table align="center" style="margin: 0 auto;"><tbody><tr>'
        '<td bgcolor="#ff0000" style="background-color: #ff0000;">a</td></tr></tbody></table></body></html>'
    )


@pytest.mark.parametrize(
    ("option", "attribute"),
    [("apply_width_attributes", "width"), ("apply_height_attributes", "height")],
)
def test_dimension_attributes_deprecated(option, attribute):
    html = "<html><head><style>img { width: 100px; height: 50px; }</style></head><body><img></body></html>"
    with pytest.warns(FutureWarning, match="css_to_attributes"):
        result = css_inline.inline(html, **{option: True})
    assert f'{attribute}="' in result
    with pytest.warns(FutureWarning, match="css_to_attributes"):
        css_inline.CSSInliner(**{option: True})


TAG_HANDLING_STYLE = "<style>h1 { color: blue; } h1:hover { color: red; }</style>"
TAG_HANDLING_HTML = f"<html><head>{TAG_HANDLING_STYLE}</head><body><h1>T</h1></body></html>"
TAG_HANDLING_LINK = '<link rel="stylesheet" href="missing.css">'


@pytest.mark.parametrize(
    ("value", "head", "body"),
    [
        ("keep", TAG_HANDLING_STYLE, "<h1>T</h1>"),
        ("remove", "", "<h1>T</h1>"),
        ("inline", "", '<h1 style="color: blue;">T</h1>'),
    ],
)
def test_style_tags(value, head, body):
    expected = f"<html><head>{head}</head><body>{body}</body></html>"
    assert css_inline.inline(TAG_HANDLING_HTML, style_tags=value) == expected
    assert css_inline.CSSInliner(style_tags=value).inline(TAG_HANDLING_HTML) == expected


@pytest.mark.parametrize(("value", "head"), [("keep", TAG_HANDLING_LINK), ("remove", "")])
def test_link_tags(value, head):
    html = f"<html><head>{TAG_HANDLING_LINK}</head><body><h1>T</h1></body></html>"
    assert css_inline.inline(html, link_tags=value) == f"<html><head>{head}</head><body><h1>T</h1></body></html>"


@pytest.mark.parametrize("option", ["style_tags", "link_tags"])
def test_unknown_tag_handling(option):
    with pytest.raises(ValueError, match="unknown tag handling `inline_keep`, expected one of: keep, remove, inline$"):
        css_inline.CSSInliner(**{option: "inline_keep"})


KEEP_UNINLINED_CSS_STYLE = (
    "<style>h1 { color: blue; } h1:hover { color: red; } .unused { color: red; } "
    "@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>"
)
KEEP_UNINLINED_CSS_HTML = f"<html><head>{KEEP_UNINLINED_CSS_STYLE}</head><body><h1>T</h1></body></html>"


@pytest.mark.parametrize(
    ("value", "head"),
    [
        ("none", ""),
        ("at_rules", "<style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>"),
        ("used_at_rules", "<style>@media (max-width: 600px) { h1 { color: red; } }</style>"),
        (
            "all",
            "<style>h1:hover { color: red; }\n.unused { color: red; }\n"
            "@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>",
        ),
        ("used", "<style>h1:hover { color: red; }\n@media (max-width: 600px) { h1 { color: red; } }</style>"),
    ],
)
def test_keep_uninlined_css(value, head):
    expected = f'<html><head>{head}</head><body><h1 style="color: blue;">T</h1></body></html>'
    assert css_inline.inline(KEEP_UNINLINED_CSS_HTML, keep_uninlined_css=value) == expected
    assert css_inline.CSSInliner(keep_uninlined_css=value).inline(KEEP_UNINLINED_CSS_HTML) == expected


def test_unknown_keep_uninlined_css():
    with pytest.raises(
        ValueError,
        match="unknown keep_uninlined_css value `some`, expected one of: none, at_rules, used_at_rules, all, used",
    ):
        css_inline.CSSInliner(keep_uninlined_css="some")


def warnings_in_new_process(code):
    script = "\n".join(
        [
            "import json, warnings",
            "import css_inline",
            "with warnings.catch_warnings(record=True) as caught:",
            "    warnings.simplefilter('always')",
            textwrap.indent(code, "    "),
            "print(json.dumps([[w.category.__name__, str(w.message)] for w in caught]))",
        ]
    )
    completed = subprocess.run([sys.executable, "-c", script], capture_output=True, text=True, check=True)
    return [tuple(caught) for caught in json.loads(completed.stdout)]


def deprecated(option, call, note=""):
    return ("FutureWarning", f"`{option}` is deprecated; in place of the deprecated options, pass `{call}`{note}")


AT_RULES_WITHOUT_INLINING = (
    '; `<style>` at-rules are no longer kept: `style_tags="inline"` keeps them and inlines the other rules'
)


@pytest.mark.parametrize(
    ("kwargs", "expected"),
    [
        (
            {"inline_style_tags": False},
            [deprecated("inline_style_tags", 'style_tags="remove", link_tags="inline", keep_uninlined_css="none"')],
        ),
        (
            {"inline_style_tags": False, "keep_style_tags": True},
            [
                deprecated(option, 'style_tags="keep", link_tags="inline", keep_uninlined_css="none"')
                for option in ("inline_style_tags", "keep_style_tags")
            ],
        ),
        (
            {"keep_style_tags": True},
            [deprecated("keep_style_tags", 'style_tags="inline", link_tags="inline", keep_uninlined_css="all"')],
        ),
        (
            {"remove_inlined_selectors": True, "remove_unused_at_rules": True},
            [
                deprecated(option, 'style_tags="inline", link_tags="inline", keep_uninlined_css="used"')
                for option in ("remove_inlined_selectors", "remove_unused_at_rules")
            ],
        ),
        (
            {"keep_at_rules": True},
            [deprecated("keep_at_rules", 'style_tags="inline", link_tags="inline", keep_uninlined_css="at_rules"')],
        ),
        (
            {"keep_at_rules": True, "remove_unused_at_rules": True},
            [
                deprecated(option, 'style_tags="inline", link_tags="inline", keep_uninlined_css="used_at_rules"')
                for option in ("keep_at_rules", "remove_unused_at_rules")
            ],
        ),
        (
            {"keep_at_rules": False},
            [deprecated("keep_at_rules", 'style_tags="inline", link_tags="inline", keep_uninlined_css="none"')],
        ),
        (
            {"inline_style_tags": False, "keep_at_rules": True},
            [
                deprecated(
                    option,
                    'style_tags="remove", link_tags="inline", keep_uninlined_css="at_rules"',
                    AT_RULES_WITHOUT_INLINING,
                )
                for option in ("inline_style_tags", "keep_at_rules")
            ],
        ),
        (
            {"load_remote_stylesheets": False},
            [
                deprecated(
                    "load_remote_stylesheets", 'style_tags="inline", link_tags="remove", keep_uninlined_css="none"'
                )
            ],
        ),
        (
            {"keep_link_tags": True},
            [
                deprecated(
                    "keep_link_tags",
                    'style_tags="inline", keep_uninlined_css="none"',
                    ' with `link_tags="inline"` (stylesheet loaded, `<link>` removed) '
                    'or `link_tags="keep"` (`<link>` kept, not loaded)',
                )
            ],
        ),
        (
            {"keep_at_rules": True, "style_tags": "inline"},
            [deprecated("keep_at_rules", 'style_tags="inline", link_tags="inline", keep_uninlined_css="at_rules"')],
        ),
    ],
)
def test_deprecated_options_print_their_replacement(kwargs, expected):
    assert warnings_in_new_process(f"css_inline.CSSInliner(**{kwargs!r})") == expected


def test_deprecation_warning_once_per_option():
    caught = warnings_in_new_process(
        "css_inline.inline('<h1>a</h1>', keep_at_rules=True)\n"
        "css_inline.CSSInliner(keep_at_rules=False, remove_unused_at_rules=True)\n"
        "css_inline.inline_many(['<h1>a</h1>'], remove_unused_at_rules=False)\n"
    )
    assert [message.split(";")[0] for _, message in caught] == [
        "`keep_at_rules` is deprecated",
        "`remove_unused_at_rules` is deprecated",
    ]


@pytest.mark.parametrize(
    ("option", "default"),
    [
        ("inline_style_tags", True),
        ("keep_style_tags", False),
        ("remove_inlined_selectors", False),
        ("keep_link_tags", False),
        ("load_remote_stylesheets", True),
        ("keep_at_rules", False),
        ("remove_unused_at_rules", False),
    ],
)
def test_deprecated_option_with_default_value_warns(option, default):
    caught = warnings_in_new_process(f"css_inline.CSSInliner(**{{{option!r}: {default!r}}})")
    assert caught == [deprecated(option, 'style_tags="inline", link_tags="inline", keep_uninlined_css="none"')]


DEFAULT_CHANGES = (
    "FutureWarning",
    "This output depends on defaults that change in css-inline 1.0; to keep it, pass `{}`",
)
MEDIA_RULE_HTML = (
    "<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style></head>"
    "<body><h1>a</h1></body></html>"
)
PRINT_LINK_HTML = (
    '<html><head><link rel="stylesheet" media="print" href="print.css"></head><body><h1>a</h1></body></html>'
)
LOADED_LINK_HTML = (
    '<html><head><link rel="stylesheet" href="../css-inline/tests/external.css"></head><body><h1>a</h1></body></html>'
)


@pytest.mark.parametrize(
    ("html", "kwargs", "call"),
    [
        (MEDIA_RULE_HTML, {}, 'keep_uninlined_css="none"'),
        (PRINT_LINK_HTML, {}, 'keep_uninlined_css="none", link_tags="inline"'),
        (LOADED_LINK_HTML, {}, 'link_tags="inline"'),
        (MEDIA_RULE_HTML, {"style_tags": "inline"}, 'keep_uninlined_css="none"'),
        (PRINT_LINK_HTML, {"keep_uninlined_css": "none"}, 'link_tags="inline"'),
        (MEDIA_RULE_HTML, {"keep_uninlined_css": "none"}, None),
        (MEDIA_RULE_HTML, {"keep_at_rules": False}, None),
        (PRINT_LINK_HTML, {"link_tags": "inline", "keep_uninlined_css": "none"}, None),
    ],
)
def test_default_changes_warning(html, kwargs, call):
    caught = warnings_in_new_process(f"css_inline.inline({html!r}, **{kwargs!r})")
    caught = [warning for warning in caught if "is deprecated" not in warning[1]]
    assert caught == ([] if call is None else [(DEFAULT_CHANGES[0], DEFAULT_CHANGES[1].format(call))])


@pytest.mark.parametrize(
    "code",
    [
        "css_inline.inline(HTML)",
        "css_inline.inline_fragment(HTML, '')",
        "css_inline.inline_many([HTML])",
        "css_inline.inline_many_fragments([HTML], '')",
        "css_inline.CSSInliner().inline(HTML)",
        "css_inline.CSSInliner().inline_fragment(HTML, '')",
        "css_inline.CSSInliner().inline_many([HTML])",
        "css_inline.CSSInliner().inline_many_fragments([HTML], '')",
        "import asyncio; asyncio.run(css_inline.CSSInliner().inline_async(HTML))",
        "import asyncio; asyncio.run(css_inline.CSSInliner().inline_fragment_async(HTML, ''))",
    ],
)
def test_default_changes_warning_once_per_process(code):
    caught = warnings_in_new_process(
        f"HTML = {MEDIA_RULE_HTML!r}\n{code}\n{code}\ncss_inline.inline({PRINT_LINK_HTML!r})"
    )
    assert caught == [(DEFAULT_CHANGES[0], DEFAULT_CHANGES[1].format('keep_uninlined_css="none"'))]


def test_no_deprecation_warning_by_default(recwarn):
    css_inline.inline(TAG_HANDLING_HTML)
    css_inline.CSSInliner()
    assert not recwarn.list


KEEP_AT_RULES_HTML = (
    "<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style></head>"
    "<body><h1>T</h1></body></html>"
)


def test_keep_at_rules_without_new_options():
    assert css_inline.inline(KEEP_AT_RULES_HTML, keep_at_rules=True) == (
        "<html><head><style>@media (max-width: 600px) { h1 { color: red; } } </style></head>"
        '<body><h1 style="color: blue;">T</h1></body></html>'
    )


def test_keep_at_rules_with_new_options():
    assert css_inline.inline(KEEP_AT_RULES_HTML, keep_at_rules=True, style_tags="inline") == css_inline.inline(
        KEEP_AT_RULES_HTML, keep_uninlined_css="at_rules"
    )


@pytest.mark.parametrize(
    ("kwargs", "message"),
    [
        (
            {"keep_at_rules": False, "keep_uninlined_css": "at_rules"},
            '`keep_at_rules=false` conflicts with `keep_uninlined_css="at_rules"`; remove `keep_at_rules`',
        ),
        (
            {"keep_link_tags": True, "style_tags": "inline"},
            "`keep_link_tags=true` without `load_remote_stylesheets=false` needs `link_tags`",
        ),
    ],
)
@pytest.mark.filterwarnings("ignore::FutureWarning")
def test_deprecated_options_conflicting_with_new_options(kwargs, message):
    with pytest.raises(ValueError, match=re.escape(message)):
        css_inline.inline(KEEP_AT_RULES_HTML, **kwargs)
    with pytest.raises(ValueError, match=re.escape(message)):
        css_inline.CSSInliner(**kwargs).inline(KEEP_AT_RULES_HTML)


ABSOLUTE_URLS_HTML = '<html><head></head><body><a href="page.html"><img src="/logo.png"></a></body></html>'
ABSOLUTE_URLS_EXPECTED = (
    '<html><head></head><body><a href="https://example.com/mail/page.html">'
    '<img src="https://example.com/logo.png"></a></body></html>'
)


def test_rewrite_urls_against():
    inliner = css_inline.CSSInliner(rewrite_urls_against="https://example.com/mail/")
    assert inliner.inline(ABSOLUTE_URLS_HTML) == ABSOLUTE_URLS_EXPECTED


@pytest.mark.parametrize(
    "url, message",
    (
        ("mail/", "relative URL without a base: mail/"),
        ("data:text/html,x", "relative URL with a cannot-be-a-base base: data:text/html,x"),
    ),
)
def test_invalid_rewrite_urls_against(url, message):
    with pytest.raises(css_inline.InvalidUrlError, match=message):
        css_inline.CSSInliner(rewrite_urls_against=url)


def test_resolve_css_variables_default():
    result = css_inline.inline(CSS_VARIABLES_HTML)
    assert result == '<html style="--c: red;"><head></head><body><h1 style="color: var(--c);">Test</h1></body></html>'


def test_resolve_css_variables():
    result = css_inline.inline(CSS_VARIABLES_HTML, resolve_css_variables=True)
    assert result == '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>'
    assert "var(" not in result
    assert "--c" not in result


def test_resolve_css_variables_inliner():
    inliner = css_inline.CSSInliner(resolve_css_variables=True)
    result = inliner.inline(CSS_VARIABLES_HTML)
    assert result == '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>'


def test_media_type():
    html = "<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>"
    result = css_inline.inline(html, media_type="print")
    assert result == '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>'
    assert css_inline.CSSInliner(media_type="print").inline(html) == result


@given(
    document=st.text(),
    keep_style_tags=st.booleans() | st.none(),
    base_url=provisional.urls() | st.none(),
    load_remote_stylesheets=st.booleans() | st.none(),
    extra_css=st.text() | st.none(),
)
@settings(max_examples=1000)
def test_random_input(
    document,
    keep_style_tags,
    base_url,
    load_remote_stylesheets,
    extra_css,
):
    with suppress(ValueError):
        inliner = css_inline.CSSInliner(
            keep_style_tags=keep_style_tags,
            base_url=base_url,
            load_remote_stylesheets=load_remote_stylesheets,
            extra_css=extra_css,
        )
        inliner.inline(document)


@pytest.mark.parametrize(
    "name",
    (
        "CSSInliner",
        "StylesheetCache",
        "InlineError",
        "inline",
        "inline_fragment",
        "inline_many",
        "inline_many_fragments",
    ),
)
def test_module_name(name):
    assert getattr(css_inline, name).__module__ == "css_inline"


@pytest.mark.parametrize(
    "func",
    (
        lambda htmls: css_inline.inline_many(htmls),
        lambda htmls: css_inline.CSSInliner().inline_many(htmls),
        lambda htmls: css_inline.inline_many_fragments(htmls, ""),
        lambda htmls: css_inline.CSSInliner().inline_many_fragments(htmls, ""),
    ),
)
@pytest.mark.parametrize(
    "make_htmls",
    (
        lambda htmls: tuple(htmls),
        lambda htmls: (html for html in htmls),
    ),
    ids=("tuple", "generator"),
)
def test_inline_many_iterables(func, make_htmls):
    htmls = ["<h1>a</h1>", "<h2>b</h2>"]
    assert func(make_htmls(htmls)) == func(htmls)


@pytest.mark.parametrize(
    "func",
    (
        lambda: css_inline.inline_many("<h1>a</h1>"),
        lambda: css_inline.CSSInliner().inline_many("<h1>a</h1>"),
        lambda: css_inline.inline_many_fragments("<h1>a</h1>", ""),
        lambda: css_inline.CSSInliner().inline_many_fragments("<h1>a</h1>", ""),
    ),
)
def test_inline_many_rejects_str(func):
    with pytest.raises(TypeError):
        func()


@pytest.mark.parametrize(
    "func",
    (
        css_inline.inline_many,
        css_inline.CSSInliner().inline_many,
        lambda htmls: css_inline.inline_many_fragments(htmls, ""),
        lambda htmls: css_inline.CSSInliner().inline_many_fragments(htmls, ""),
    ),
)
def test_inline_many_error_names_document(func):
    htmls = ["<p></p>"] * 50
    htmls[7] = '<link href="tests/missing-7.css" rel="stylesheet">'
    htmls[30] = '<link href="tests/missing-30.css" rel="stylesheet">'
    with pytest.raises(
        css_inline.MissingStylesheetError, match=r"^htmls\[7\]: Missing stylesheet file: tests/missing-7.css$"
    ):
        func(htmls)


SAME_PROCESS_SERVER = """
import sys
import threading
from http.server import BaseHTTPRequestHandler
from socketserver import ThreadingTCPServer

import css_inline


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"h1 { color: blue; }"
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


# Not `ThreadingHTTPServer`: its reverse DNS lookup of the host can exceed the timeout on macOS
server = ThreadingTCPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
html = f'<link href="http://127.0.0.1:{server.server_address[1]}/style.css" rel="stylesheet"><h1>a</h1>'
print(eval(sys.argv[1]))
"""


# The stylesheet is served by a thread of the same process, so inlining must not hold the GIL while it loads
@pytest.mark.parametrize(
    "call",
    (
        "css_inline.inline(html)",
        "css_inline.CSSInliner().inline(html)",
        "css_inline.inline_many([html])",
        "css_inline.CSSInliner().inline_many([html])",
    ),
)
def test_stylesheet_from_same_process_server(call):
    result = subprocess.run(
        [sys.executable, "-c", SAME_PROCESS_SERVER, call], capture_output=True, text=True, timeout=10, check=True
    )
    assert '<h1 style="color: blue;">a</h1>' in result.stdout
