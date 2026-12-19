#![allow(deprecated)]
use std::{borrow::Cow, error::Error, io, sync::Arc};

#[macro_use]
mod utils;

#[cfg(feature = "stylesheet-cache")]
use css_inline::StylesheetCache;
use css_inline::{
    inline, CssInliner, InlineError, InlineOptions, KeepUninlinedCss, StylesheetResolver,
    TagHandling, TemplateSyntax, Url,
};
#[cfg(feature = "stylesheet-cache")]
use std::num::NonZeroUsize;
use test_case::{test_case, test_matrix};

/// The messages an error reporter prints: the error and each of its sources.
fn error_chain(error: &dyn Error) -> Vec<String> {
    let mut messages = vec![error.to_string()];
    let mut source = error.source();
    while let Some(error) = source {
        messages.push(error.to_string());
        source = error.source();
    }
    messages
}

#[cfg(not(feature = "file"))]
fn assert_file_error(inlined: Result<String, css_inline::InlineError>) {
    assert_eq!(
        inlined.expect_err("Should fail").to_string(),
        "Loading local files requires the `file` feature"
    );
}

#[allow(unused_variables)]
fn assert_file(inlined: Result<String, css_inline::InlineError>, expected: &str) {
    #[cfg(feature = "file")]
    {
        assert!(inlined.expect("Inlining failed").ends_with(expected));
    }
    #[cfg(not(feature = "file"))]
    {
        assert_file_error(inlined)
    }
}

#[allow(unused_variables)]
fn assert_http(inlined: Result<String, css_inline::InlineError>, expected: &str) {
    #[cfg(feature = "http")]
    {
        assert!(inlined.expect("Inlining failed").ends_with(expected));
    }
    #[cfg(not(feature = "http"))]
    {
        let error = inlined.expect_err("Should fail");
        assert_eq!(
            error_chain(&error),
            ["Loading external URLs requires the `http` feature"]
        );
    }
}

#[test]
fn no_existing_style() {
    // When no "style" attributes exist
    assert_inlined!(
        style = r#"h1, h2 { color:red; }
strong { text-decoration:none }
p { font-size:2px }
p.footer { font-size: 1px}"#,
        body = r#"<h1>Big Text</h1>
<p><strong>Yes!</strong></p>
<p class="footer">Foot notes</p>"#,
        // Then all styles should be added to new "style" attributes
        expected = r#"<h1 style="color: red;">Big Text</h1>
<p style="font-size: 2px;"><strong style="text-decoration: none;">Yes!</strong></p>
<p class="footer" style="font-size: 1px;">Foot notes</p>"#
    )
}

#[test]
fn ignore_inlining_attribute_tag() {
    // When an HTML tag contains `data-css-inline="ignore"`
    assert_inlined!(
        style = "h1 { color:blue; }",
        body = r#"<h1 data-css-inline="ignore">Big Text</h1>"#,
        // Then it should be skipped
        expected = r#"<h1 data-css-inline="ignore">Big Text</h1>"#
    )
}

#[test]
fn ignore_inlining_attribute_style() {
    // When a `style` tag contains `data-css-inline="ignore"`
    let html = r#"
<html>
<head>
<style data-css-inline="ignore">
h1 { color: blue; }
</style>
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"#;
    let result = inline(html).unwrap();
    // Then it should be skipped
    assert!(result.ends_with(
        r#"<body>
<h1>Big Text</h1>

</body></html>"#
    ))
}

#[test]
fn keep_attribute_style() {
    // When a `style` tag contains `data-css-inline="keep"`
    let html = r#"
<html>
<head>
<style data-css-inline="keep">
h1 { color: blue; }
</style>
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"#;
    let result = inline(html).unwrap();
    // Then it should be kept as is even if the configuration implies removing style tags
    assert_eq!(
        result,
        r#"<html><head>
<style data-css-inline="keep">
h1 { color: blue; }
</style>
</head>
<body>
<h1 style="color: blue;">Big Text</h1>

</body></html>"#
    );
}

#[test]
fn ignore_inlining_attribute_link() {
    // When a `link` tag contains `data-css-inline="ignore"`
    let html = r#"
<html>
<head>
<link href="tests/external.css" rel="stylesheet" data-css-inline="ignore">
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"#;
    let result = inline(html).unwrap();
    // Then it should be skipped
    assert!(result.ends_with(
        r#"<body>
<h1>Big Text</h1>

</body></html>"#
    ))
}

#[test]
fn specificity_same_selector() {
    assert_inlined!(
        style = r#"
.test-class {
    padding-top: 15px;
    padding: 10px;
    padding-left: 12px;
}"#,
        body = r#"<a class="test-class">Test</a>"#,
        // Then the final style should come from the more specific selector
        expected = r#"<a class="test-class" style="padding-top: 15px;padding: 10px;padding-left: 12px;">Test</a>"#
    )
}

#[test]
fn specificity_different_selectors() {
    assert_inlined!(
        style = r#"
.test { padding-left: 16px; }
h1 { padding: 0; }"#,
        body = r#"<h1 class="test"></h1>"#,
        expected = r#"<h1 class="test" style="padding: 0;padding-left: 16px;"></h1>"#
    )
}

#[test]
fn specificity_different_selectors_existing_style() {
    assert_inlined!(
        style = r#"
.test { padding-left: 16px; }
h1 { padding: 0; }"#,
        body = r#"<h1 class="test" style="color: blue;"></h1>"#,
        expected = r#"<h1 class="test" style="padding: 0;padding-left: 16px;color: blue"></h1>"#
    )
}

#[test]
fn specificity_merge_with_existing_style() {
    assert_inlined!(
        style = ".test { padding: 0; }",
        body = r#"<h1 class="test" style="padding-left: 16px"></h1>"#,
        expected = r#"<h1 class="test" style="padding: 0;padding-left: 16px"></h1>"#
    )
}

#[test]
fn overlap_styles() {
    // When two selectors match the same element
    assert_inlined!(
        style = r#"
.test-class {
    color: #ffffff;
}
a {
    color: #17bebb;
}"#,
        body = r#"<a class="test-class" href="https://example.com">Test</a>"#,
        // Then the final style should come from the more specific selector
        expected =
            r#"<a class="test-class" href="https://example.com" style="color: #ffffff;">Test</a>"#
    )
}

#[test]
fn simple_merge() {
    // When "style" attributes exist and collides with values defined in "style" tag
    let style = "h1 { color:red; }";
    let html = html!(style, r#"<h1 style="font-size: 1px">Big Text</h1>"#);
    let inlined = inline(&html).unwrap();
    // Then new styles should be merged with the existing ones
    let option_1 = html!(r#"<h1 style="font-size: 1px;color: red">Big Text</h1>"#);
    let option_2 = html!(r#"<h1 style="color: red;font-size: 1px">Big Text</h1>"#);
    let valid = (inlined == option_1) || (inlined == option_2);
    assert!(valid, "{}", inlined);
}

#[test]
fn overloaded_styles() {
    // When there is a style, applied to an ID
    assert_inlined!(
        style = "h1 { color: red; } #test { color: blue; }",
        body = r#"<h1 id="test">Hello world!</h1>"#,
        // Then it should be preferred over a more generic style
        expected = r#"<h1 id="test" style="color: blue;">Hello world!</h1>"#
    )
}

#[test]
fn important() {
    // `!important` rules should override existing inline styles
    assert_inlined!(
        style = "h1 { color: blue !important; }",
        body = r#"<h1 style="color: red;">Big Text</h1>"#,
        expected = r#"<h1 style="color: blue !important">Big Text</h1>"#
    )
}

#[test]
fn important_with_space_at_the_end() {
    assert_inlined!(
        style = "h1 { color: blue !important  ; }",
        body = r#"<h1 style="color: red;">Big Text</h1>"#,
        expected = r#"<h1 style="color: blue !important">Big Text</h1>"#
    )
}

#[test_case(":root { --c: blue } h1 { color: var(--c)!IMPORTANT }", r#"<h1 style="color: blue !important;">T</h1>"#; "uppercase")]
#[test_case(":root { --c: blue } h1 { color: var(--c)!important }", r#"<h1 style="color: blue !important;">T</h1>"#; "no space")]
fn important_spelling_with_resolved_variables(style: &str, expected: &str) {
    let html = html!(style, "<h1>T</h1>");
    let inlined = CssInliner::options()
        .resolve_css_variables(true)
        .build()
        .inline(&html)
        .unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test]
fn important_no_rule_exists() {
    // `!important` rules should be added with the flag preserved
    assert_inlined!(
        style = "h1 { color: blue !important; }",
        body = r#"<h1 style="margin:0">Big Text</h1>"#,
        expected = r#"<h1 style="color: blue !important;margin: 0">Big Text</h1>"#
    )
}

#[test]
fn important_multiple_rules() {
    // `!important` rules should override other rules with the same specificity.
    assert_inlined!(
        style = ".blue { color: blue !important; } .reset { color: unset }",
        body = r#"<h1 class="blue reset">Big Text</h1>"#,
        expected = r#"<h1 class="blue reset" style="color: blue !important;">Big Text</h1>"#
    );
    // check in both directions
    assert_inlined!(
        style = ".reset { color: unset } .blue { color: blue !important; }",
        body = r#"<h1 class="blue reset">Big Text</h1>"#,
        expected = r#"<h1 class="blue reset" style="color: blue !important;">Big Text</h1>"#
    );
}

#[test]
fn important_more_specific() {
    // `!important` rules should override other important rules with less specificity.
    assert_inlined!(
        style = "h1 { color: unset !important } #title { color: blue !important; }",
        body = r#"<h1 id="title">Big Text</h1>"#,
        expected = r#"<h1 id="title" style="color: blue !important;">Big Text</h1>"#
    );
}

#[test]
fn important_inline_wins_over_stylesheet_important() {
    // Inline `!important` rules should override stylesheet `!important` rules.
    // Per CSS spec: "Inline important styles take precedence over all other important author styles"
    // See: https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/important#inline_styles
    assert_inlined!(
        style = "h1 { color: blue !important; }",
        body = r#"<h1 style="color: red !important;">Big Text</h1>"#,
        expected = r#"<h1 style="color: red !important">Big Text</h1>"#
    );
}

#[test_case("p{color:red !IMPORTANT} p{color:blue}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "uppercase")]
#[test_case("p{color:red !Important} p{color:blue}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "mixed case")]
#[test_case("p{color:red ! important} p{color:blue}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "space after bang")]
#[test_case("p{color:red !/**/important} p{color:blue}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "comment after bang")]
#[test_case("p{color:red !important /* c */} p{color:blue}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "trailing comment")]
#[test_case("p{color:red !important} p{color:blue}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "lowercase")]
#[test_case("p{color:blue !important} p{color:red !IMPORTANT}", "<p>x</p>", r#"<p style="color: red !important;">x</p>"#; "both important later wins")]
#[test_case("p{font-family:important} p{font-family:serif}", "<p>x</p>", r#"<p style="font-family: serif;">x</p>"#; "ident without bang")]
#[test_case("p{color:red !important blue} p{color:blue}", "<p>x</p>", r#"<p style="color: blue;">x</p>"#; "bang not last")]
#[test_case("p{color:blue !important}", r#"<p style="color:red !IMPORTANT">x</p>"#, r#"<p style="color: red !important">x</p>"#; "inline uppercase beats stylesheet important")]
#[test_case("p{color:blue ! Important}", r#"<p style="color:red !important">x</p>"#, r#"<p style="color: red !important">x</p>"#; "inline beats stylesheet spaced important")]
#[test_case("p{color:blue !IMPORTANT}", r#"<p style="color:red">x</p>"#, r#"<p style="color: blue !important">x</p>"#; "stylesheet uppercase beats inline")]
#[test_case("p{color:blue !/**/important /**/}", r#"<p style="color:red">x</p>"#, r#"<p style="color: blue !important">x</p>"#; "stylesheet comments beats inline")]
#[test_case("p{color:blue}", r#"<p style="color:red !Important">x</p>"#, r#"<p style="color: red !important">x</p>"#; "inline mixed case beats stylesheet")]
#[test_case("p{font-family:important}", r#"<p style="font-family:serif">x</p>"#, r#"<p style="font-family: serif">x</p>"#; "stylesheet ident without bang loses to inline")]
#[test_case("div { color: r0 !important } div { COLOR: r1 !important }", r#"<div style="color: i">x</div>"#, r#"<div style="COLOR: r1 !important">x</div>"#; "property case both important later wins")]
#[test_case("p{color:a} p{COLOR:b}", "<p>x</p>", r#"<p style="COLOR: b;">x</p>"#; "property case later rule wins")]
#[test_case("p{COLOR:a} p{color:b}", "<p>x</p>", r#"<p style="color: b;">x</p>"#; "property case later rule wins reversed")]
#[test_case(".x{color:a} p{COLOR:b}", r#"<p class="x">x</p>"#, r#"<p class="x" style="color: a;">x</p>"#; "property case higher specificity wins")]
#[test_case("p{COLOR:blue}", r#"<p style="color:red">x</p>"#, r#"<p style="color: red">x</p>"#; "property case inline beats stylesheet")]
#[test_case("p{COLOR:blue !important}", r#"<p style="color:red">x</p>"#, r#"<p style="COLOR: blue !important">x</p>"#; "property case stylesheet important beats inline")]
#[test_case("p{color:blue !important}", r#"<p style="COLOR:red !important">x</p>"#, r#"<p style="COLOR: red !important">x</p>"#; "property case inline important beats stylesheet important")]
#[test_case("p{--Foo:a} p{--foo:b}", "<p>x</p>", r#"<p style="--Foo: a;--foo: b;">x</p>"#; "custom property case is distinct")]
#[test_case("p{--Foo:a}", r#"<p style="--foo:b">x</p>"#, r#"<p style="--Foo: a;--foo: b">x</p>"#; "custom property case is distinct from inline")]
#[test_case("h1 { color: blue!important }", "<h1>T</h1>", r#"<h1 style="color: blue !important;">T</h1>"#; "no space before bang")]
#[test_case("h1 { color: blue !important }", r#"<h1 style="margin: 0!IMPORTANT">T</h1>"#, r#"<h1 style="color: blue !important;margin: 0 !important">T</h1>"#; "inline lowercased and spaced")]
fn important_spelling(style: &str, body: &str, expected: &str) {
    assert_inlined!(style = style, body = body, expected = expected);
}

#[test_case("img{width:100px !IMPORTANT}", r#"<img width="100" style="width: 100px !important;">"#; "uppercase")]
#[test_case("img{width:100px ! important}", r#"<img width="100" style="width: 100px !important;">"#; "space after bang")]
fn apply_width_important_spelling(style: &str, expected: &str) {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let inlined = inliner.inline(&html!(style, "<img>")).unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test]
fn important_override_with_minify_css() {
    // With minify_css enabled, `!important` should still be preserved when overriding inline styles.
    // Regression: the property lookup used ": " (non-minified separator) even when styles were
    // stored with ":" (minified), causing duplicated properties and lost `!important` flags.
    let inliner = CssInliner::options().minify_css(true).build();
    let html = r#"<html><head><style>h1 { color: blue !important; }</style></head><body><h1 style="color: red;">Big Text</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(
        result.contains("style=\"color:blue !important\""),
        "Expected `color:blue !important` with minified separator. Got: {}",
        result
    );
    assert_eq!(
        result.matches("color").count(),
        1,
        "Property should not be duplicated. Got: {}",
        result
    );
}

#[test]
fn important_no_rule_exists_with_minify_css() {
    // With minify_css enabled, `!important` should be preserved when adding new rules
    let inliner = CssInliner::options().minify_css(true).build();
    let html = r#"<html><head><style>h1 { color: blue !important; }</style></head><body><h1 style="margin:0">Big Text</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(
        result.contains("color:blue !important"),
        "Expected `color:blue !important`. Got: {}",
        result
    );
    assert!(
        result.contains("margin:0"),
        "Existing margin should be preserved. Got: {}",
        result
    );
}

#[test]
fn important_multiple_properties_with_existing_inline() {
    // Multiple `!important` properties from a stylesheet should all be preserved when merging
    // with an element that has existing inline styles
    let inliner = CssInliner::options().build();
    let html = r##"<html><head><style>.btn a { display: inline-block !important; padding: 12px 20px !important; text-decoration: none !important; }</style></head><body><div class="btn"><a href="#" style="display: block; color: #fff;">Click</a></div></body></html>"##;
    let result = inliner.inline(html).unwrap();
    assert!(
        result.contains("display: inline-block !important"),
        "display should have !important. Got: {}",
        result
    );
    assert!(
        result.contains("padding: 12px 20px !important"),
        "padding should have !important. Got: {}",
        result
    );
    assert!(
        result.contains("text-decoration: none !important"),
        "text-decoration should have !important. Got: {}",
        result
    );
    assert!(
        result.contains("color: #fff"),
        "Existing color should be preserved. Got: {}",
        result
    );
}

#[test]
fn font_family_quoted() {
    // When property value contains double quotes
    assert_inlined!(
        style = r#"h1 { font-family: "Open Sans", sans-serif; }"#,
        body = r#"<h1>Hello world!</h1>"#,
        // Then it should be replaced with single quotes
        expected = r#"<h1 style="font-family: 'Open Sans', sans-serif;">Hello world!</h1>"#
    )
}

#[test]
fn font_family_quoted_with_existing_inline_style() {
    // When property value contains double quotes
    assert_inlined!(
        style = r#"h1 { font-family: "Open Sans", sans-serif; }"#,
        body = r#"<h1 style="whitespace: nowrap">Hello world!</h1>"#,
        // Then it should be replaced with single quotes
        expected = r#"<h1 style="font-family: 'Open Sans', sans-serif;whitespace: nowrap">Hello world!</h1>"#
    )
}

#[test]
fn font_family_quoted_with_inline_style_override() {
    // When property value contains double quotes
    assert_inlined!(
        style = r#"h1 { font-family: "Open Sans", sans-serif !important; }"#,
        body = r#"<h1 style="font-family: Helvetica; whitespace: nowrap">Hello world!</h1>"#,
        // Then it should be replaced with single quotes
        expected = r#"<h1 style="font-family: 'Open Sans', sans-serif !important;whitespace: nowrap">Hello world!</h1>"#
    )
}

#[test]
fn other_property_quoted() {
    // When property value contains double quotes
    assert_inlined!(
        style = r#"h1 { --bs-font-sant-serif: system-ui,-applie-system,"helvetica neue"; }"#,
        body = r#"<h1>Hello world!</h1>"#,
        // Then it should be replaced with single quotes
        expected = r#"<h1 style="--bs-font-sant-serif: system-ui,-applie-system,'helvetica neue';">Hello world!</h1>"#
    )
}

#[test_case(r#"h1 { background: url("a'b.png") }"#, r#"<h1 style="background: url('a\'b.png');">x</h1>"#; "single quote in double-quoted url")]
#[test_case(r#"h1 { content: "Don't" }"#, r#"<h1 style="content: 'Don\'t';">x</h1>"#; "single quote in double-quoted string")]
#[test_case(r#"h1 { content: '"' }"#, r#"<h1 style="content: '&quot;';">x</h1>"#; "double quote in single-quoted string")]
#[test_case(r#"h1 { content: "a\"b" }"#, r#"<h1 style="content: 'a&quot;b';">x</h1>"#; "escaped double quote")]
#[test_case(r#"h1 { content: "a\\" }"#, r#"<h1 style="content: 'a\\';">x</h1>"#; "escaped backslash before closing quote")]
#[test_case(r#"h1 { content: "it\'s" }"#, r#"<h1 style="content: 'it\'s';">x</h1>"#; "escaped single quote in double-quoted string")]
#[test_case(r#"h1 { font-family: "Open Sans", 'Kunstler\'s' }"#, r#"<h1 style="font-family: 'Open Sans', 'Kunstler\'s';">x</h1>"#; "mixed strings")]
fn quotes_inside_css_strings(style: &str, expected: &str) {
    let html = format!("<html><head><style>{style}</style></head><body><h1>x</h1></body></html>");
    let inlined = inline(&html).expect("Inlining failed");
    assert_eq!(
        inlined,
        format!("<html><head></head><body>{expected}</body></html>")
    );
}

#[test_case(r#"h1 { content: "a<b>c" }"#, r#"<h1 style="content: 'a&lt;b&gt;c';">x</h1>"#; "angle brackets")]
#[test_case(r#"h1 { content: "&amp;" }"#, r#"<h1 style="content: '&amp;amp;';">x</h1>"#; "ampersand")]
#[test_case(r#"h1 { content: "a\"<" }"#, r#"<h1 style="content: 'a&quot;&lt;';">x</h1>"#; "with escaped double quote")]
#[test_case(r#"h1 { --c: "<"; content: var(--c) }"#, r#"<h1 style="content: '&lt;';">x</h1>"#; "resolved variable")]
#[test_case(r#"h1 { content: "a\<b" }"#, r#"<h1 style="content: 'a\&lt;b';">x</h1>"#; "escaped angle bracket")]
fn markup_characters_in_inlined_values_with_template_syntax(style: &str, expected: &str) {
    let inliner = CssInliner::options()
        .template_syntax([TemplateSyntax::Erb])
        .resolve_css_variables(true)
        .build();
    let html = format!("<html><head><style>{style}</style></head><body><h1>x</h1></body></html>");
    assert_eq!(
        inliner.inline(&html).unwrap(),
        format!("<html><head></head><body>{expected}</body></html>")
    );
}

#[test_case(r#"<p title="a&lt;b&gt;c">x</p>"#, r#"<p title="a&lt;b&gt;c" style="color: red;">x</p>"#; "other attribute")]
#[test_case(r#"<p style="content: &quot;&lt;b&gt;&quot;">x</p>"#, r#"<p style="color: red;content: '&lt;b&gt;'">x</p>"#; "merged style attribute")]
#[test_case(r#"<p style="content: '&amp;lt;'">x</p>"#, r#"<p style="color: red;content: '&amp;lt;'">x</p>"#; "merged style attribute ampersand")]
#[test_case(r#"<p title="a <%= x > 1 %>">x</p>"#, r#"<p title="a <%= x > 1 %>" style="color: red;">x</p>"#; "template code")]
#[test_case(r#"<p style="width: <%= a && b %>px">x</p>"#, r#"<p style="color: red;width: <%= a && b %>px">x</p>"#; "template code in merged style attribute")]
#[test_case("<p title='a\"b'>x</p>", r#"<p title="a&quot;b" style="color: red;">x</p>"#; "double quote")]
#[test_case("<p title=\"a\u{a0}b\">x</p>", r#"<p title="a&nbsp;b" style="color: red;">x</p>"#; "non-breaking space")]
fn markup_characters_in_attributes_with_template_syntax(body: &str, expected: &str) {
    let inliner = CssInliner::options()
        .template_syntax([TemplateSyntax::Erb])
        .build();
    let html =
        format!("<html><head><style>p {{ color: red }}</style></head><body>{body}</body></html>");
    assert_eq!(
        inliner.inline(&html).unwrap(),
        format!("<html><head></head><body>{expected}</body></html>")
    );
}

#[test]
fn href_attribute_unchanged() {
    // All HTML attributes should be serialized as is
    let html = r#"<html>
<head>
    <style>h1 { color:blue; }</style>
</head>
<body>
    <h1>Big Text</h1>
    <a href="https://example.org/test?a=b&c=d">Link</a>
</body>
</html>"#;
    let inlined = inline(html).unwrap();
    assert_eq!(
        inlined,
        r#"<html><head>
    
</head>
<body>
    <h1 style="color: blue;">Big Text</h1>
    <a href="https://example.org/test?a=b&amp;c=d">Link</a>

</body></html>"#
    );
}

#[test]
fn complex_child_selector() {
    let html = r#"<html>
   <head>
      <style>.parent {
         overflow: hidden;
         box-shadow: 0 4px 10px 0px rgba(0, 0, 0, 0.1);
         }
         .parent > table > tbody > tr > td,
         .parent > table > tbody > tr > td > div {
         border-radius: 3px;
         }
      </style>
   </head>
   <body>
      <div class="parent">
         <table>
            <tbody>
               <tr>
                  <td>
                     <div>
                        Test
                     </div>
                  </td>
               </tr>
            </tbody>
         </table>
      </div></body></html>"#;
    let inlined = inline(html).unwrap();
    assert_eq!(
        inlined,
        r#"<html><head>
      
   </head>
   <body>
      <div class="parent" style="overflow: hidden;box-shadow: 0 4px 10px 0px rgba(0, 0, 0, 0.1);">
         <table>
            <tbody>
               <tr>
                  <td style="border-radius: 3px;">
                     <div style="border-radius: 3px;">
                        Test
                     </div>
                  </td>
               </tr>
            </tbody>
         </table>
      </div></body></html>"#
    );
}

#[test]
fn existing_styles() {
    // When there is a `style` attribute on a tag that contains a rule
    // And the `style` tag contains the same rule applicable to that tag
    assert_inlined!(
        style = "h1 { color: red; }",
        body = r#"<h1 style="color: blue">Hello world!</h1>"#,
        // Then the existing rule should be preferred
        expected = r#"<h1 style="color: blue">Hello world!</h1>"#
    )
}

#[test]
fn existing_styles_multiple_tags() {
    // When there are `style` attribute on tags that contains rules
    // And the `style` tag contains the same rule applicable to those tags
    assert_inlined!(
        style = "h1 { color: red; }",
        body =
            r#"<h1 style="color: blue">Hello world!</h1><h1 style="color: blue">Hello world!</h1>"#,
        // Then the existing rule should be preferred
        expected =
            r#"<h1 style="color: blue">Hello world!</h1><h1 style="color: blue">Hello world!</h1>"#
    )
}

#[test]
fn existing_styles_with_merge() {
    // When there is a `style` attribute on a tag that contains a rule
    // And the `style` tag contains the same rule applicable to that tag
    // And there is a new rule in the `style` tag
    assert_inlined!(
        style = "h1 { color: red; font-size:14px; }",
        body = r#"<h1 style="color: blue">Hello world!</h1>"#,
        // Then the existing rule should be preferred
        // And the new style should be merged
        expected = r#"<h1 style="font-size: 14px;color: blue">Hello world!</h1>"#
    )
}

#[test]
fn existing_styles_with_merge_multiple_tags() {
    // When there are non-empty `style` attributes on tags
    // And the `style` tag contains the same rule applicable to those tags
    // And there is a new rule in the `style` tag
    assert_inlined!(
        style = "h1 { color: red; font-size:14px; }",
        body =
            r#"<h1 style="color: blue">Hello world!</h1><h1 style="color: blue">Hello world!</h1>"#,
        // Then the existing rule should be preferred
        // And the new style should be merged
        expected = r#"<h1 style="font-size: 14px;color: blue">Hello world!</h1><h1 style="font-size: 14px;color: blue">Hello world!</h1>"#
    )
}

#[test]
fn remove_multiple_style_tags_without_inlining() {
    let html = r#"
<html>
<head>
<style>
h1 {
    text-decoration: none;
}
</style>
<style>
.test-class {
        color: #ffffff;
}
a {
        color: #17bebb;
}
</style>
</head>
<body>
<a class="test-class" href="https://example.com">Test</a>
<h1>Test</h1>
</body>
</html>
    "#;
    let inliner = CssInliner::options()
        .keep_style_tags(false)
        .inline_style_tags(false)
        .build();
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        r#"<html><head>


</head>
<body>
<a class="test-class" href="https://example.com">Test</a>
<h1>Test</h1>


    </body></html>"#
    )
}

#[test]
fn do_not_process_style_tag() {
    let html = html!(
        "@media (max-width: 767px) { padding: 0;} h1 {background-color: blue;}",
        "<h1>Hello world!</h1>"
    );
    let options = InlineOptions::default()
        .inline_style_tags(false)
        .keep_style_tags(true);
    let inliner = CssInliner::new(options);
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>@media (max-width: 767px) { padding: 0;} h1 {background-color: blue;}</style></head><body><h1>Hello world!</h1></body></html>"
    )
}

#[test]
fn do_not_process_and_remove_style_tag() {
    let html = html!(
        "@media (max-width: 767px) { padding: 0;} h1 {background-color: blue;}",
        "<h1>Hello world!</h1>"
    );
    let options = InlineOptions::default()
        .keep_style_tags(false)
        .inline_style_tags(false);
    let inliner = CssInliner::new(options);
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        "<html><head></head><body><h1>Hello world!</h1></body></html>"
    )
}

#[test]
fn do_not_process_and_remove_style_tag_but_keep_at_rules() {
    let html = html!(
        "@media (max-width: 767px) { padding: 0;} h1 {background-color: blue;}",
        "<h1>Hello world!</h1>"
    );
    let options = InlineOptions::default()
        .keep_style_tags(false)
        .inline_style_tags(false)
        .keep_at_rules(true);
    let inliner = CssInliner::new(options);
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>@media (max-width: 767px) { padding: 0;} </style></head><body><h1>Hello world!</h1></body></html>"
    )
}

#[test_case(false, "<html><head></head><body><h1 style=\"color: red;\">Hello world!</h1></body></html>"; "without keep_at_rules")]
#[test_case(true, "<html><head><style>@media (max-width: 767px) { h1 { padding: 0; } } @media print { h1 { margin: 0; } } </style></head><body><h1 style=\"color: red;\">Hello world!</h1></body></html>"; "with keep_at_rules")]
fn do_not_process_style_tag_but_inline_extra_css(keep_at_rules: bool, expected: &str) {
    let html = html!(
        "@media (max-width: 767px) { h1 { padding: 0; } } h1 { background-color: blue; }",
        "<h1>Hello world!</h1>"
    );
    let inliner = CssInliner::options()
        .inline_style_tags(false)
        .keep_at_rules(keep_at_rules)
        .extra_css(Some(
            "h1 { color: red; } @media print { h1 { margin: 0; } }".into(),
        ))
        .build();
    assert_eq!(inliner.inline(&html).unwrap(), expected);
}

#[test_case(false; "without keep_at_rules")]
#[test_case(true; "with keep_at_rules")]
fn do_not_process_style_tag_but_inline_linked_stylesheet(keep_at_rules: bool) {
    let html = r#"<html><head><link href="tests/external.css" rel="stylesheet"><style>h1 { background-color: blue; }</style></head><body><h1>Hello world!</h1></body></html>"#;
    let inliner = CssInliner::options()
        .inline_style_tags(false)
        .keep_at_rules(keep_at_rules)
        .build();
    assert_file(
        inliner.inline(html),
        r#"<body><h1 style="color: blue;">Hello world!</h1></body></html>"#,
    );
}

#[test]
fn do_not_process_style_tag_but_inline_fragment_css() {
    let inliner = CssInliner::options().inline_style_tags(false).build();
    assert_eq!(
        inliner
            .inline_fragment(
                "<style>p { color: blue; }</style><p>Hi</p>",
                "p { margin: 0 }"
            )
            .unwrap(),
        r#"<p style="margin: 0;">Hi</p>"#
    );
}

#[test]
fn empty_style() {
    // When the style tag is empty
    assert_inlined!(
        style = "",
        body = r#"<h1>Hello world!</h1>"#,
        // Then the body should remain the same
        expected = r#"<h1>Hello world!</h1>"#
    )
}

#[test]
fn media_query_ignore() {
    // When the style value includes @media query
    assert_inlined!(
        style = r#"@media screen and (max-width: 992px) {
  body {
    background-color: blue;
  }
}"#,
        body = "<h1>Hello world!</h1>",
        expected = "<h1>Hello world!</h1>"
    )
}

#[test_case("@wrong { color: --- }", "background-color: blue"; "at-rule block")]
#[test_case("ttt { 123 }", "background-color: blue"; "rule block")]
#[test_case("@wrong;", "background-color: blue"; "at-rule statement")]
#[test_case("color: red; @foo {}", "background-color: blue;color: red"; "valid then at-rule")]
#[test_case("@-x-y{a:b}", "background-color: blue"; "vendor at-rule")]
#[test_case("a {{{{", "background-color: blue"; "unclosed blocks")]
#[test_case("----", "background-color: blue"; "custom property without value")]
#[test_case(": red", "background-color: blue"; "missing property name")]
#[test_case("color:blue; red", "background-color: blue;color: blue"; "valid then missing colon")]
#[test_case("red; color: green", "background-color: blue;color: green"; "missing colon then valid")]
fn invalid_inline_declarations_skipped(style: &str, expected: &str) {
    assert_inlined!(
        style = "h1 {background-color: blue;}",
        body = format!(r#"<h1 style="{style}">Hello world!</h1>"#),
        expected = format!(r#"<h1 style="{expected}">Hello world!</h1>"#)
    )
}

#[test]
fn remove_style_tag() {
    let html = html!(
        "@media (max-width: 600px) { h1 { font-size: 18px; } }\nh1 {background-color: blue;}",
        "<h1>Hello world!</h1>"
    );
    let result = inline(&html).unwrap();
    assert_eq!(result, "<html><head></head><body><h1 style=\"background-color: blue;\">Hello world!</h1></body></html>")
}

#[test]
fn remove_multiple_style_tags() {
    let html = r#"
<html>
<head>
<style>
h1 {
    text-decoration: none;
}
@media (max-width: 600px) { h1 { font-size: 18px; } }
</style>
<style>
.test-class {
        color: #ffffff;
}
a {
        color: #17bebb;
}
</style>
</head>
<body>
<a class="test-class" href="https://example.com">Test</a>
<h1>Test</h1>
</body>
</html>
    "#;
    let result = inline(html).unwrap();
    assert_eq!(
        result,
        r#"<html><head>


</head>
<body>
<a class="test-class" href="https://example.com" style="color: #ffffff;">Test</a>
<h1 style="text-decoration: none;">Test</h1>


    </body></html>"#
    )
}

#[test_case("p { color: red", r#"<p style="color: red;">a</p>"#; "block")]
#[test_case("p { color: red } /* comment", r#"<p style="color: red;">a</p>"#; "comment")]
#[test_case("@media screen { p { color: red }", "<p>a</p>"; "media")]
fn unclosed_style_tag(style: &str, paragraph: &str) {
    let html = format!("<html><head><style>{style}</style><style>div {{ color: blue }}</style></head><body><p>a</p><div>b</div></body></html>");
    let inlined = inline(&html).unwrap();
    assert_eq!(
        inlined,
        format!(
            r#"<html><head></head><body>{paragraph}<div style="color: blue;">b</div></body></html>"#
        )
    );
}

#[test_case(true, false, r#"<html><head><style>@media print { p { color: green } } </style></head><body><p style="color: red;">a</p><div style="color: blue;">b</div></body></html>"#; "keep at-rules")]
#[test_case(false, true, r#"<html><head><style>@media print { p { color: green } }</style></head><body><p style="color: red;">a</p><div style="color: blue;">b</div></body></html>"#; "remove inlined selectors")]
fn unclosed_style_tag_with_options(
    keep_at_rules: bool,
    remove_inlined_selectors: bool,
    expected: &str,
) {
    let html = "<html><head><style>@media print { p { color: green } } p { color: red</style><style>div { color: blue }</style></head><body><p>a</p><div>b</div></body></html>";
    let inliner = CssInliner::options()
        .keep_at_rules(keep_at_rules)
        .remove_inlined_selectors(remove_inlined_selectors)
        .build();
    assert_eq!(inliner.inline(html).unwrap(), expected);
}

#[test]
fn unclosed_style_tag_before_extra_css() {
    let inliner = CssInliner::options()
        .extra_css(Some("div { color: blue }".into()))
        .remove_inlined_selectors(true)
        .build();
    let inlined = inliner
        .inline("<html><head><style>p { color: red</style></head><body><p>a</p><div>b</div></body></html>")
        .unwrap();
    assert_eq!(
        inlined,
        r#"<html><head></head><body><p style="color: red;">a</p><div style="color: blue;">b</div></body></html>"#
    );
}

#[test]
fn unclosed_style_tag_before_fragment_css() {
    let inlined = css_inline::inline_fragment(
        "<style>p { color: red</style><p>a</p><div>b</div>",
        "div { color: blue }",
    )
    .unwrap();
    assert_eq!(
        inlined,
        r#"<p style="color: red;">a</p><div style="color: blue;">b</div>"#
    );
}

#[test]
fn keep_multiple_at_rules() {
    let html = r#"
<html>
<head>
<style>
@media (max-width: 600px) { h1 { font-size: 18px; } }
@media (max-width: 400px) { h1 { font-size: 12px; } }
</style>
<style>
@media (max-width: 200px) { h1 { font-size: 8px; } }
</style>
</head>
<body>
<h1>Test</h1>
</body>
</html>
    "#;

    let options = InlineOptions::default().keep_at_rules(true);
    let inliner = CssInliner::new(options);
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        r#"<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } } @media (max-width: 400px) { h1 { font-size: 12px; } } @media (max-width: 200px) { h1 { font-size: 8px; } } </style>


</head>
<body>
<h1>Test</h1>


    </body></html>"#
    )
}

#[test]
fn keep_at_rules_without_block() {
    // At-rules terminated by a semicolon instead of a block (e.g. `@import`)
    // must keep their prelude and terminator; otherwise the bare `@import`
    // fuses with the following rule and browsers discard the whole sheet.
    let html = r#"
<html>
<head>
<style>
@import url("print.css");
@media (max-width: 600px) { h1 { font-size: 18px; } }
</style>
</head>
<body>
<h1>Test</h1>
</body>
</html>
    "#;

    let options = InlineOptions::default().keep_at_rules(true);
    let inliner = CssInliner::new(options);
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        r#"<html><head><style>@import url("print.css"); @media (max-width: 600px) { h1 { font-size: 18px; } } </style>

</head>
<body>
<h1>Test</h1>


    </body></html>"#
    )
}

#[test_case(InlineOptions::default().extra_css(Some("h1 {background-color: green;}".into())); "option")]
#[test_case(InlineOptions::default().extra_css(String::from("h1 {background-color: green;}")); "string")]
#[test_case(InlineOptions::default().extra_css(Cow::Borrowed("h1 {background-color: green;}")); "cow")]
fn extra_css(options: InlineOptions<'static>) {
    let html = html!("h1 {background-color: blue;}", "<h1>Hello world!</h1>");
    let inliner = CssInliner::new(options.inline_style_tags(false));
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        "<html><head></head><body><h1 style=\"background-color: green;\">Hello world!</h1></body></html>"
    )
}

#[test]
fn extra_css_from_string_reference() {
    let css = String::from("h1 { color: green; }");
    let inliner = CssInliner::options().extra_css(&css).build();
    assert_eq!(
        inliner.inline(&html!("<h1>A</h1>")).unwrap(),
        html!(r#"<h1 style="color: green;">A</h1>"#)
    );
}

#[test]
fn extra_css_with_escaped_property_name() {
    let inliner = CssInliner::options()
        .extra_css(Some(r"h1 { c\olor: green }".into()))
        .build();
    assert_eq!(
        inliner.inline(&html!("<h1>Hello</h1>")).unwrap(),
        html!(r#"<h1 style="color: green;">Hello</h1>"#)
    );
}

#[test]
fn remote_file_stylesheet() {
    let html = r#"
<html>
<head>
<link href="tests/external.css" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;
    let inlined = inline(html);
    assert_file(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#,
    );
}

#[test_case("tests/missing.css"; "relative path")]
#[test_case("httpdocs/missing.css"; "relative path starting with http")]
#[test_case("https-assets/missing.css"; "relative path starting with https")]
fn missing_stylesheet(href: &str) {
    let html = format!(
        r#"
<html>
<head>
<link href="{href}" rel="stylesheet">
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"#
    );
    let inlined = inline(&html);
    #[cfg(feature = "file")]
    {
        let error = inlined.expect_err("Should be an error");
        assert_eq!(
            error.to_string(),
            format!("Missing stylesheet file: {href}")
        );
        assert!(error.source().is_none());
    }
    #[cfg(not(feature = "file"))]
    {
        assert_file_error(inlined);
    }
}

#[test]
fn directory_as_stylesheet() {
    let inlined =
        inline(r#"<html><head><link href="tests" rel="stylesheet"></head><body></body></html>"#);
    #[cfg(feature = "file")]
    {
        let error = inlined.expect_err("Should be an error");
        assert!(matches!(error, InlineError::Io(_)), "{error:?}");
    }
    #[cfg(not(feature = "file"))]
    {
        assert_file_error(inlined);
    }
}

#[test]
fn io_error_message_appears_once_in_error_chain() {
    let error = InlineError::Io(io::Error::other("disk failure"));
    assert_eq!(error_chain(&error), ["disk failure"]);
}

#[test]
fn remote_file_stylesheet_disable() {
    let html = r#"
<html>
<head>
<link href="tests/external.css" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;
    let inlined = inline(html);
    assert_file(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#,
    );
}

#[test_case("http"; "lowercase scheme")]
#[test_case("HTTP"; "uppercase scheme")]
fn remote_network_stylesheet(scheme: &str) {
    let html = format!(
        r#"
<html>
<head>
<link href="{scheme}://127.0.0.1:1234/external.css" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 {{ color: red; }}
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#
    );
    let inlined = inline(&html);
    assert_http(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#,
    );
}

#[test]
fn remote_network_stylesheet_invalid_url() {
    let html = r#"
<html>
<head>
<link href="http:" rel="stylesheet">
</head>
<body>
</body>
</html>"#;
    let error = inline(html).expect_err("Should fail");
    #[cfg(feature = "http")]
    let expected = ["builder error: http:", "empty host"].as_slice();
    #[cfg(not(feature = "http"))]
    let expected = ["Loading external URLs requires the `http` feature"].as_slice();
    assert_eq!(error_chain(&error), expected);
}

#[test]
#[cfg(feature = "http")]
fn remote_network_stylesheet_not_found() {
    let html = r#"<html><head><link href="http://127.0.0.1:1234/missing.css" rel="stylesheet"></head><body></body></html>"#;
    let error = inline(html).expect_err("Should fail");
    assert_eq!(
        error.to_string(),
        "HTTP status client error (404 Not Found) for url (http://127.0.0.1:1234/missing.css): http://127.0.0.1:1234/missing.css"
    );
}

#[test]
fn remote_network_stylesheet_same_scheme() {
    let html = r#"
<html>
<head>
<link href="//127.0.0.1:1234/external.css" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;
    let inliner = CssInliner::options()
        .base_url(Some(Url::parse("http://127.0.0.1:1234").unwrap()))
        .build();
    let inlined = inliner.inline(html);
    assert_http(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#,
    );
}

#[test]
fn remote_network_relative_stylesheet() {
    let html = r#"
<html>
<head>
<link href="external.css" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;
    let inliner = CssInliner::options()
        .base_url(Some(Url::parse("http://127.0.0.1:1234").unwrap()))
        .build();
    let inlined = inliner.inline(html);
    assert_http(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#,
    );
}

#[test_case("file://tests/"; "directory")]
#[test_case("file://tests/with%20space/"; "percent-encoded directory")]
fn file_scheme(base_url: &str) {
    let html = r#"
<html>
<head>
<link href="external.css" rel="stylesheet">
<link rel="alternate" type="application/rss+xml" title="RSS" href="/rss.xml">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;
    let options = InlineOptions::default().base_url(Url::parse(base_url).unwrap());
    let inliner = CssInliner::new(options);
    let inlined = inliner.inline(html);
    assert_file(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#,
    );
}

#[test]
fn file_scheme_absolute_path() {
    // Directory name contains a space, so its URL form is percent-encoded.
    // On Windows the URL also carries a drive letter (`file:///C:/...`).
    let dir = std::env::temp_dir().join("css inline tests");
    std::fs::create_dir_all(&dir).expect("Failed to create directory");
    std::fs::write(dir.join("external.css"), "h1 { color: blue; }").expect("Failed to write CSS");
    let base_url = Url::from_directory_path(&dir).expect("Failed to build base URL");

    let html = r#"
<html>
<head>
<link href="external.css" rel="stylesheet">
</head>
<body>
<h1>Big Text</h1>
</body>
</html>"#;
    let options = InlineOptions::default().base_url(Some(base_url));
    let inlined = CssInliner::new(options).inline(html);
    assert_file(
        inlined,
        r#"<body>
<h1 style="color: blue;">Big Text</h1>

</body></html>"#,
    );
}

#[test]
fn use_builder() {
    let url = Url::parse("https://api.example.com").unwrap();
    let _ = CssInliner::options()
        .keep_style_tags(true)
        .base_url(Some(url))
        .load_remote_stylesheets(false)
        .extra_css(Some("h1 {color: green}".into()))
        .build();
}

#[test]
fn inline_to() {
    let html = html!("h1 { color: blue }", r#"<h1>Big Text</h1>"#);
    let mut out = Vec::new();
    css_inline::inline_to(&html, &mut out).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out),
        "<html><head></head><body><h1 style=\"color: blue;\">Big Text</h1></body></html>"
    )
}

#[test]
fn keep_style_tags() {
    let inliner = CssInliner::options().keep_style_tags(true).build();
    let html = r#"
<html>
<head>
<style>
@media (max-width: 600px) { h1 { font-size: 18px; } }
h2 { color: red; }
</style>
</head>
<body>
<h2></h2>
</body>
</html>"#;
    let inlined = inliner.inline(html).unwrap();
    assert_eq!(inlined, "<html><head>\n<style>\n@media (max-width: 600px) { h1 { font-size: 18px; } }\nh2 { color: red; }\n</style>\n</head>\n<body>\n<h2 style=\"color: red;\"></h2>\n\n</body></html>");
}

#[test_case(false, r#"<html><head></head><body><svg><rect class="bar" style="fill: red;"></rect></svg><p class="bar" style="fill: red;"></p></body></html>"#; "removed")]
#[test_case(true, r#"<html><head></head><body><svg><style>.bar { fill: red; }</style><rect class="bar" style="fill: red;"></rect></svg><p class="bar" style="fill: red;"></p></body></html>"#; "kept")]
fn svg_style_tag(keep_style_tags: bool, expected: &str) {
    let inliner = CssInliner::options()
        .keep_style_tags(keep_style_tags)
        .build();
    let html = r#"<html><head></head><body><svg><style>.bar { fill: red; }</style><rect class="bar"></rect></svg><p class="bar"></p></body></html>"#;
    assert_eq!(inliner.inline(html).unwrap(), expected);
}

#[test]
fn keep_link_tags() {
    let inliner = CssInliner::options()
        .base_url(Some(Url::parse("http://127.0.0.1:1234").unwrap()))
        .keep_link_tags(true)
        .build();
    let html = r#"
<html>
<head>
<link href="external.css" rel="stylesheet">
</head>
<body>
<h1></h1>
</body>
</html>"#;
    let inlined = inliner.inline(html);
    assert_http(
        inlined,
        "<html><head>\n<link href=\"external.css\" rel=\"stylesheet\">\n</head>\n<body>\n<h1 style=\"color: blue;\"></h1>\n\n</body></html>",
    );
}

#[test]
fn keep_at_rules() {
    let inliner = CssInliner::options().keep_at_rules(true).build();
    let html = r#"
<html>
<head>
<style>
h1 { color: blue; }
@media (max-width: 600px) { h1 { font-size: 18px; } }
p { margin: 10px; }
</style>
</head>
<body>
<h1>Hello</h1><p>World</p>
</body>
</html>"#;
    let inlined = inliner.inline(html).unwrap();
    let expected = "<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } } </style>\n\n</head>\n<body>\n<h1 style=\"color: blue;\">Hello</h1><p style=\"margin: 10px;\">World</p>\n\n</body></html>";
    assert_eq!(inlined, expected);
}

#[test]
fn keep_at_rules_from_extra_css_with_reused_inliner() {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .extra_css(Some("@media (max-width: 600px) { p { margin: 0 } }".into()))
        .build();
    // Documents with `<style>` tags of different lengths
    assert_eq!(
        inliner
            .inline(&html!("p { color: red }", "<p>x</p>"))
            .unwrap(),
        r#"<html><head><style>@media (max-width: 600px) { p { margin: 0 } } </style></head><body><p style="color: red;">x</p></body></html>"#
    );
    assert_eq!(
        inliner
            .inline(&html!("h1 { color: blue } p { color: red }", "<p>x</p>"))
            .unwrap(),
        r#"<html><head><style>@media (max-width: 600px) { p { margin: 0 } } </style></head><body><p style="color: red;">x</p></body></html>"#
    );
}

#[test]
fn minify_css() {
    let inliner = CssInliner::options().minify_css(true).build();
    let html = r#"
<html>
<head>
<style>
h1 {
  color: blue;
  font-weight: bold;
}
</style>
</head>
<body>
<h1>Hello</h1>
</body>
</html>"#;
    let inlined = inliner.inline(html).unwrap();
    let expected = "<html><head>\n\n</head>\n<body>\n<h1 style=\"color:blue;font-weight:bold\">Hello</h1>\n\n</body></html>";
    assert_eq!(inlined, expected);
}

#[test]
fn nth_child_selector() {
    let html = r#"
<html>
<head>
<style>tbody tr:nth-child(odd) td {background-color:grey;}</style>
</head>
<body>
<table>
   <tbody>
      <tr>
         <td>Test</td>
         <td>Test</td>
      </tr>
      <tr>
         <td>Test</td>
         <td>Test</td>
      </tr>
      <tr>
         <td>Test</td>
         <td>Test</td>
      </tr>
      <tr>
         <td>Test</td>
         <td>Test</td>
      </tr>
   </tbody>
</table>
</body>
</html>"#;
    let inlined = inline(html).expect("Failed to inline");
    assert_eq!(
        inlined,
        r#"<html><head>

</head>
<body>
<table>
   <tbody>
      <tr>
         <td style="background-color: grey;">Test</td>
         <td style="background-color: grey;">Test</td>
      </tr>
      <tr>
         <td>Test</td>
         <td>Test</td>
      </tr>
      <tr>
         <td style="background-color: grey;">Test</td>
         <td style="background-color: grey;">Test</td>
      </tr>
      <tr>
         <td>Test</td>
         <td>Test</td>
      </tr>
   </tbody>
</table>

</body></html>"#
    );
}

#[test]
#[cfg(feature = "stylesheet-cache")]
fn test_cache() {
    use std::{
        num::NonZeroUsize,
        sync::{Arc, Mutex},
    };

    let html = r#"
<html>
<head>
<link href="http://127.0.0.1:1234/external.css" rel="stylesheet">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;

    #[derive(Debug, Default)]
    pub struct CustomStylesheetResolver {
        hits: Arc<Mutex<usize>>,
    }

    impl css_inline::StylesheetResolver for CustomStylesheetResolver {
        fn retrieve(&self, _: &str) -> css_inline::Result<String> {
            let mut hits = self.hits.lock().expect("Lock is poisoned");
            *hits += 1;
            Ok("h1 { color: blue; }".to_string())
        }
    }

    let hits = Arc::new(Mutex::new(0));

    let inliner = CssInliner::options()
        .resolver(Arc::new(CustomStylesheetResolver { hits: hits.clone() }))
        .cache(css_inline::StylesheetCache::new(
            NonZeroUsize::new(3).unwrap(),
        ))
        .build();
    for _ in 0..5 {
        let inlined = inliner.inline(html);
        let expected = r#"<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>"#;
        assert!(inlined.expect("Inlining failed").ends_with(expected));
    }

    let hits = hits.lock().expect("Lock is poisoned");
    assert_eq!(*hits, 1);
}

#[test]
#[cfg(feature = "stylesheet-cache")]
fn debug_output_with_cache() {
    let inliner = CssInliner::options()
        .cache(StylesheetCache::new(NonZeroUsize::new(3).unwrap()))
        .build();
    assert!(format!("{inliner:?}").contains("cache: Some(StylesheetCache { size: 3 })"));
}

#[test]
#[cfg(feature = "stylesheet-cache")]
fn test_disable_cache() {
    use std::num::NonZeroUsize;

    let inliner = CssInliner::options()
        .cache(css_inline::StylesheetCache::new(
            NonZeroUsize::new(3).unwrap(),
        ))
        .cache(None)
        .build();
    let debug = format!("{inliner:?}");
    assert_eq!(debug, "CssInliner { options: InlineOptions { inline_style_tags: None, keep_style_tags: None, keep_link_tags: None, base_url: None, load_remote_stylesheets: None, cache: None, extra_css: None, preallocate_node_capacity: 32, remove_inlined_selectors: None, remove_unused_at_rules: None, css_to_attributes: false, apply_width_attributes: false, apply_height_attributes: false, resolve_css_variables: false, media_type: None, keep_classes: true, keep_ids: true, keep_important: true, rewrite_urls_against: None, template_syntax: [], style_tags: None, link_tags: None, keep_uninlined_css: None, .. } }");
}

#[derive(Debug)]
struct FailingStylesheetResolver {
    network: bool,
}

impl css_inline::StylesheetResolver for FailingStylesheetResolver {
    fn retrieve(&self, location: &str) -> css_inline::Result<String> {
        if self.network {
            Err(InlineError::network("connection refused", location))
        } else {
            Err(InlineError::missing_stylesheet(location))
        }
    }
}

#[test_case(false, "Missing stylesheet file: style.css" ; "missing stylesheet")]
#[test_case(true, "connection refused: style.css" ; "network")]
fn custom_resolver_errors(network: bool, expected: &str) {
    let inliner = CssInliner::options()
        .resolver(Arc::new(FailingStylesheetResolver { network }))
        .build();
    let error = inliner
        .inline(r#"<html><head><link href="style.css" rel="stylesheet"></head></html>"#)
        .expect_err("Should fail");
    assert_eq!(error_chain(&error), [expected]);
}

#[test]
fn test_resolver_without_implementation() {
    let html = r#"
<html>
<head>
<link href="http://127.0.0.1:1234/external.css" rel="stylesheet">
</head>
</html>"#;

    #[derive(Debug, Default)]
    pub struct CustomStylesheetResolver;

    impl css_inline::StylesheetResolver for CustomStylesheetResolver {}

    let inliner = CssInliner::options()
        .resolver(Arc::new(CustomStylesheetResolver))
        .build();

    let error = inliner.inline(html).expect_err("Should fail");
    #[cfg(feature = "http")]
    let expected = "Loading external URLs is not supported: http://127.0.0.1:1234/external.css";
    #[cfg(not(feature = "http"))]
    let expected = "Loading external URLs requires the `http` feature";
    assert_eq!(error_chain(&error), [expected]);
}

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
const EXPECTED_INLINED_FRAGMENT: &str = "<main>\n<h1 style=\"color: blue;\">Hello</h1>\n<section>\n<p style=\"color: red;\">who am i</p>\n</section>\n</main>";

#[test]
fn inline_fragment() {
    let inlined = css_inline::inline_fragment(FRAGMENT, CSS).unwrap();
    assert_eq!(inlined, EXPECTED_INLINED_FRAGMENT);
}

#[test]
fn inline_fragment_to() {
    let mut out = Vec::new();
    css_inline::inline_fragment_to(FRAGMENT, CSS, &mut out).unwrap();
    assert_eq!(String::from_utf8_lossy(&out), EXPECTED_INLINED_FRAGMENT)
}

#[test]
fn inline_non_ascii() {
    let html = r#"<html><head><style>p { color: red; }</style></head><body><p>Grüße, 日本語 🎉</p></body></html>"#;
    let inlined = inline(html).unwrap();
    let mut out = Vec::new();
    css_inline::inline_to(html, &mut out).unwrap();
    assert_eq!(inlined.as_bytes(), out);
    assert!(inlined.contains(r#"<p style="color: red;">Grüße, 日本語 🎉</p>"#));
}

#[test]
fn inline_fragment_non_ascii() {
    let inlined =
        css_inline::inline_fragment("<p>Grüße, 日本語 🎉</p>", "p { color: red; }").unwrap();
    assert_eq!(inlined, r#"<p style="color: red;">Grüße, 日本語 🎉</p>"#);
}

#[test_case(
    r#"<html><head><style>.café { font-family: "日本語 🎉"; }</style></head><body><p class="café" title="é 中文 🎉">Grüße</p></body></html>"#,
    "",
    r#"<html><head></head><body><p class="café" title="é 中文 🎉" style="font-family: '日本語 🎉';">Grüße</p></body></html>"#;
    "document"
)]
#[test_case(
    r#"<style>.café { font-family: "日本語 🎉"; }</style><p class="café" title="é 中文 🎉">Grüße</p>"#,
    "p[title^='é'] { color: red; }",
    r#"<p class="café" title="é 中文 🎉" style="font-family: '日本語 🎉';color: red;">Grüße</p>"#;
    "fragment"
)]
fn non_ascii_attributes_and_styles(html: &str, css: &str, expected: &str) {
    let inlined = if css.is_empty() {
        inline(html).unwrap()
    } else {
        css_inline::inline_fragment(html, css).unwrap()
    };
    assert_eq!(inlined, expected);
}

#[test_case("<pre>\n\nx</pre>", "<pre>\n\nx</pre>"; "pre leading blank line")]
#[test_case("<pre>\nx</pre>", "<pre>x</pre>"; "pre leading newline")]
#[test_case("<pre>x\n</pre>", "<pre>x\n</pre>"; "pre without leading newline")]
#[test_case("<pre></pre>", "<pre></pre>"; "pre empty")]
#[test_case("<pre>\n</pre>", "<pre></pre>"; "pre only newline")]
#[test_case("<pre>\n\n</pre>", "<pre>\n\n</pre>"; "pre only blank line")]
#[test_case("<pre>\r\n\r\nx</pre>", "<pre>\n\nx</pre>"; "pre leading blank line with crlf")]
#[test_case("<pre>\n\nx&amp;y</pre>", "<pre>\n\nx&amp;y</pre>"; "pre leading blank line with entity")]
#[test_case("<textarea>\n\nx</textarea>", "<textarea>\n\nx</textarea>"; "textarea leading blank line")]
#[test_case("<textarea>x</textarea>", "<textarea>x</textarea>"; "textarea without leading newline")]
#[test_case("<textarea></textarea>", "<textarea></textarea>"; "textarea empty")]
#[test_case("<listing>\n\nx</listing>", "<listing>\n\nx</listing>"; "listing leading blank line")]
#[test_case("<listing>x</listing>", "<listing>x</listing>"; "listing without leading newline")]
#[test_case("<listing></listing>", "<listing></listing>"; "listing empty")]
fn leading_newline_in_pre_textarea_listing(body: &str, expected: &str) {
    let html = format!("<html><head></head><body>{body}</body></html>");
    let inlined = inline(&html).unwrap();
    assert_eq!(
        inlined,
        format!("<html><head></head><body>{expected}</body></html>")
    );
    assert_eq!(inline(&inlined).unwrap(), inlined);
}

#[test]
fn inline_fragment_empty() {
    let inlined = css_inline::inline_fragment("", "").unwrap();
    assert_eq!(inlined, "");
}

#[test]
fn renamed_inliner_alias() {
    let inliner = css_inline::CSSInliner::options().build();
    assert_eq!(
        inliner
            .inline_fragment("<h1>a</h1>", "h1 { color: blue; }")
            .unwrap(),
        r#"<h1 style="color: blue;">a</h1>"#
    );
}

#[test]
fn inline_fragment_keep_at_rules() {
    let inliner = CssInliner::options().keep_at_rules(true).build();
    let error = inliner.inline_fragment(FRAGMENT, CSS).unwrap_err();
    assert_eq!(
        error.to_string(),
        "`keep_at_rules` is not supported for fragment inlining"
    );
}

#[test]
fn inline_fragment_keep_at_rules_with_new_options() {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .style_tags(TagHandling::Inline)
        .build();
    let inlined = inliner
        .inline_fragment(
            "<style>h1 { color: blue; } @media print { h1 { color: red; } }</style><h1>a</h1>",
            "",
        )
        .unwrap();
    assert_eq!(
        inlined,
        r#"<style>@media print { h1 { color: red; } }</style><h1 style="color: blue;">a</h1>"#
    );
}

#[test]
fn inline_fragment_conflicting_options() {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .keep_uninlined_css(KeepUninlinedCss::None)
        .build();
    let error = inliner.inline_fragment(FRAGMENT, CSS).unwrap_err();
    assert!(matches!(error, InlineError::ConflictingOptions { .. }));
}

#[test]
fn inline_fragment_keep_style_and_link_tags() {
    let inliner = CssInliner::options()
        .keep_style_tags(true)
        .keep_link_tags(true)
        .load_remote_stylesheets(false)
        .build();
    let inlined = inliner
        .inline_fragment(
            r#"<link rel="stylesheet" href="a.css"><style>p { color: red; }</style><p>Hi</p>"#,
            "",
        )
        .unwrap();
    assert_eq!(
        inlined,
        r#"<link rel="stylesheet" href="a.css"><style>p { color: red; }</style><p style="color: red;">Hi</p>"#
    );
}

// Padding to ensure documents exceed the 1024-byte threshold for indexed lookups
const PADDING: &str = "                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  ";

#[test]
fn indexed_id_selector_large_document() {
    // ID selector on large document should use O(1) lookup
    let html = format!(
        r#"<html><head><style>#target {{ color: blue; }}</style></head><body>
<!--{PADDING}-->
<div id="target">Target Element</div>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<div id="target" style="color: blue;">Target Element</div>"#));
}

#[test]
fn indexed_class_selector_large_document() {
    // Class selector on large document should use indexed lookup
    let html = format!(
        r#"<html><head><style>.target {{ color: red; }}</style></head><body>
<!--{PADDING}-->
<p class="target">Target Element</p>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<p class="target" style="color: red;">Target Element</p>"#));
}

#[test]
fn indexed_tag_selector_large_document() {
    // Tag selector on large document should use indexed lookup
    let html = format!(
        r#"<html><head><style>article {{ font-weight: bold; }}</style></head><body>
<!--{PADDING}-->
<article>Target Element</article>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<article style="font-weight: bold;">Target Element</article>"#));
}

#[test]
fn indexed_descendant_selector_large_document() {
    // Descendant selector should use rightmost anchor
    let html = format!(
        r#"<html><head><style>.container .target {{ color: green; }}</style></head><body>
<!--{PADDING}-->
<div class="container"><span class="target">Nested Target</span></div>
<span class="target">Not nested - should NOT match</span>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<span class="target" style="color: green;">Nested Target</span>"#));
    assert!(inlined.contains(r#"<span class="target">Not nested - should NOT match</span>"#));
}

#[test]
fn indexed_child_selector_large_document() {
    // Child selector should use rightmost anchor
    let html = format!(
        r#"<html><head><style>#menu > li {{ padding: 10px; }}</style></head><body>
<!--{PADDING}-->
<ul id="menu"><li>Item 1</li><li>Item 2</li></ul>
<ul id="other"><li>Other Item</li></ul>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<li style="padding: 10px;">Item 1</li>"#));
    assert!(inlined.contains(r#"<li style="padding: 10px;">Item 2</li>"#));
    assert!(inlined.contains(r#"<li>Other Item</li>"#));
}

#[test]
fn indexed_multiple_selectors_fallback_large_document() {
    // Multiple selectors (comma-separated) should fallback to scanning all elements
    let html = format!(
        r#"<html><head><style>#target, .target {{ text-decoration: underline; }}</style></head><body>
<!--{PADDING}-->
<div id="target">ID Target</div>
<p class="target">Class Target</p>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(
        inlined.contains(r#"<div id="target" style="text-decoration: underline;">ID Target</div>"#)
    );
    assert!(inlined
        .contains(r#"<p class="target" style="text-decoration: underline;">Class Target</p>"#));
}

#[test]
fn indexed_multiple_elements_same_class_large_document() {
    // Multiple elements with the same class should all get styled
    let html = format!(
        r#"<html><head><style>.item {{ display: inline-block; }}</style></head><body>
<!--{PADDING}-->
<span class="item">Item 1</span>
<span class="item">Item 2</span>
<span class="item">Item 3</span>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    let count = inlined.matches(r#"style="display: inline-block;""#).count();
    assert_eq!(count, 3);
}

// Only CSS whitespace separates classes; NBSP and VT are part of the class name
#[test_case(r".a\a0 b", "a\u{a0}b", true; "nbsp")]
#[test_case(r"p.a\a0 b", "a\u{a0}b", true; "nbsp compound")]
#[test_case(r"p.a\b b", "a\u{b}b", true; "vt compound")]
#[test_case(".a", "a\u{a0}b", false; "nbsp prefix")]
#[test_case(r".a\62", "ab", true; "escaped anchor")]
#[test_case(".aé", "aé", true; "non-ascii anchor")]
fn class_names_same_in_small_and_large_documents(selector: &str, class: &str, matches: bool) {
    let html = |padding: &str| {
        format!(
            r#"<html><head><style>{selector} {{ color: red; }}</style></head><body>{padding}<p class="{class}">x</p></body></html>"#
        )
    };
    let small = inline(&html("")).unwrap();
    let padding = format!("<!--{PADDING}-->");
    let large = inline(&html(&padding)).unwrap();
    assert_eq!(small.contains(r#"style="color: red;""#), matches);
    assert_eq!(large.replace(&padding, ""), small);
}

#[test_case("ARTICLE", "article", true; "uppercase selector")]
#[test_case("X-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "x-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", true; "long uppercase selector")]
#[test_case("X-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "x-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab", false; "long uppercase selector of another element")]
fn tag_names_same_in_small_and_large_documents(selector: &str, tag: &str, matches: bool) {
    let html = |padding: &str| {
        format!(
            r#"<html><head><style>{selector} {{ color: red; }}</style></head><body>{padding}<{tag}>x</{tag}></body></html>"#
        )
    };
    let small = inline(&html("")).unwrap();
    let padding = format!("<!--{PADDING}-->");
    let large = inline(&html(&padding)).unwrap();
    assert_eq!(small.contains(r#"style="color: red;""#), matches);
    assert_eq!(large.replace(&padding, ""), small);
}

#[test]
fn indexed_pseudo_class_selector_large_document() {
    // Pseudo-class selectors should still work with indexing
    let html = format!(
        r#"<html><head><style>.nav li:first-child {{ font-weight: bold; }}</style></head><body>
<!--{PADDING}-->
<ul class="nav"><li>First</li><li>Second</li><li>Third</li></ul>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<li style="font-weight: bold;">First</li>"#));
    assert!(inlined.contains("<li>Second</li>"));
    assert!(inlined.contains("<li>Third</li>"));
}

#[test]
fn indexed_compound_tag_class_large_document() {
    // Compound selector like tag.class should match correctly
    let html = format!(
        r#"<html><head><style>p.highlight {{ background: yellow; }}</style></head><body>
<!--{PADDING}-->
<p class="highlight">Highlighted paragraph</p>
<span class="highlight">Highlighted span - NOT matched</span>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined
        .contains(r#"<p class="highlight" style="background: yellow;">Highlighted paragraph</p>"#));
    assert!(inlined.contains(r#"<span class="highlight">Highlighted span - NOT matched</span>"#));
}

#[test]
fn indexed_attribute_selector_large_document() {
    // Attribute selectors should use the attribute name index
    let html = format!(
        r#"<html><head><style>[data-role=button] {{ cursor: pointer; }} [title] {{ color: red; }}</style></head><body>
<!--{PADDING}-->
<a data-role="button">Button</a>
<a data-role="link">Link - should NOT match</a>
<p title="Hint">Titled</p>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<a data-role="button" style="cursor: pointer;">Button</a>"#));
    assert!(inlined.contains(r#"<a data-role="link">Link - should NOT match</a>"#));
    assert!(inlined.contains(r#"<p title="Hint" style="color: red;">Titled</p>"#));
}

#[test]
fn indexed_mixed_case_attribute_selector_large_document() {
    // Mixed-case attribute names are not looked up in the index
    let html = format!(
        r#"<html><head><style>[viewBox] {{ fill: red; }}</style></head><body>
<!--{PADDING}-->
<svg viewBox="0 0 10 10"></svg>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<svg viewBox="0 0 10 10" style="fill: red;"></svg>"#));
}

#[test_case("H1", "<h1>A</h1>", r#"<h1 style="color: red;">A</h1>"#; "uppercase tag")]
#[test_case("DIV.item", r#"<div class="item">A</div>"#, r#"<div class="item" style="color: red;">A</div>"#; "uppercase tag with class")]
#[test_case("svg foreignObject", "<svg><foreignObject>A</foreignObject></svg>", r#"<foreignObject style="color: red;">A</foreignObject>"#; "svg exact case")]
#[test_case("svg FOREIGNOBJECT", "<svg><foreignObject><foreignobject>A</foreignobject></foreignObject></svg>", r#"<foreignobject style="color: red;">A</foreignobject>"#; "html element under uppercase")]
fn tag_selector_case(selector: &str, body: &str, expected: &str) {
    for padding in ["", PADDING] {
        let html = format!(
            "<html><head><style>{selector} {{ color: red; }}</style></head><body><!--{padding}-->{body}</body></html>"
        );
        let inlined = inline(&html).unwrap();
        assert!(
            inlined.contains(expected),
            "{} bytes: {inlined}",
            html.len()
        );
    }
}

#[test]
fn indexed_missing_names_large_document() {
    // A class, ID or tag missing from the document anywhere in a selector means it can't match
    let html = format!(
        r#"<html><head><style>h1.missing {{ color: red; }} body .missing h1 {{ color: blue; }} h1#missing {{ color: green; }} h1:not(.missing) {{ font-weight: bold; }}</style></head><body>
<!--{PADDING}-->
<h1 class="exists">Title</h1>
</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<h1 class="exists" style="font-weight: bold;">Title</h1>"#));
}

#[test_case("[class]", "", false; "exists")]
#[test_case("[class=\"col-6 big\"]", "", false; "equals")]
#[test_case("[class=\"COL-6 BIG\" i]", "", false; "equals case-insensitive")]
#[test_case("[class~=big]", "", false; "includes")]
#[test_case("[class|=col]", "", false; "dash-match")]
#[test_case("[class^=\"col-\"]", "", false; "prefix")]
#[test_case("[class$=big]", "", false; "suffix")]
#[test_case("[class*=\"l-6\"]", "", false; "substring")]
#[test_case("[class]", PADDING, true; "exists large")]
#[test_case("[class=\"col-6 big\"]", PADDING, true; "equals large")]
#[test_case("[class=\"COL-6 BIG\" i]", PADDING, true; "equals case-insensitive large")]
#[test_case("[class~=big]", PADDING, true; "includes large")]
#[test_case("[class|=col]", PADDING, true; "dash-match large")]
#[test_case("[class^=\"col-\"]", PADDING, true; "prefix large")]
#[test_case("[class$=big]", PADDING, true; "suffix large")]
#[test_case("[class*=\"l-6\"]", PADDING, true; "substring large")]
fn class_attribute_selector(selector: &str, padding: &str, large: bool) {
    let html = format!(
        r#"<html><head><style>{selector} {{ color: red; }}</style></head><body>
<!--{padding}-->
<div class="col-6 big">Matched</div>
<div class="other">Not matched</div>
<div>No class</div>
</body></html>"#
    );
    assert_eq!(html.len() >= 1024, large);
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(r#"<div class="col-6 big" style="color: red;">Matched</div>"#));
    let other = if selector == "[class]" {
        r#"<div class="other" style="color: red;">Not matched</div>"#
    } else {
        r#"<div class="other">Not matched</div>"#
    };
    assert!(inlined.contains(other));
    assert!(inlined.contains(r#"<div>No class</div>"#));
}

#[test_case(""; "small")]
#[test_case(PADDING; "large")]
fn remove_inlined_selectors_class_attribute_substring(padding: &str) {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = format!(
        r#"<html><head><style>[class*="col-"] {{ color: red; }}</style></head><body><!--{padding}--><div class="col-6">Test</div></body></html>"#
    );
    let result = inliner.inline(&html).unwrap();
    assert!(!result.contains("[class*="));
    assert!(result.contains(r#"<div class="col-6" style="color: red;">Test</div>"#));
}

#[test]
fn keep_classes_document() {
    let inliner = CssInliner::options().keep_classes(false).build();
    let html = r#"<html><head><style>.a { color: blue; }</style></head><body><h1 class="a b">Test</h1><p class="c">Text</p></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        r#"<html><head></head><body><h1 style="color: blue;">Test</h1><p>Text</p></body></html>"#
    );
}

#[test]
fn keep_classes_fragment() {
    let inliner = CssInliner::options().keep_classes(false).build();
    let result = inliner
        .inline_fragment(
            r#"<main class="m"><h1 class="a">Test</h1></main>"#,
            ".m .a { color: blue; }",
        )
        .unwrap();
    assert_eq!(result, r#"<main><h1 style="color: blue;">Test</h1></main>"#);
}

#[test_case(
    r#"<html><head><style>#a { color: blue; }</style></head><body><h1 id="a" class="b">Test</h1></body></html>"#,
    r#"<html><head></head><body><h1 class="b" style="color: blue;">Test</h1></body></html>"#;
    "id selector"
)]
#[test_case(
    r#"<html><head></head><body><p title="t" id="b" style="margin: 0">Text</p></body></html>"#,
    r#"<html><head></head><body><p title="t" style="margin: 0">Text</p></body></html>"#;
    "between attributes"
)]
fn keep_ids_document(html: &str, expected: &str) {
    let inliner = CssInliner::options().keep_ids(false).build();
    assert_eq!(inliner.inline(html).unwrap(), expected);
}

#[test]
fn keep_ids_fragment() {
    let inliner = CssInliner::options().keep_ids(false).build();
    let result = inliner
        .inline_fragment(
            r#"<main id="m"><h1 id="a">Test</h1></main>"#,
            "#m #a { color: blue; }",
        )
        .unwrap();
    assert_eq!(result, r#"<main><h1 style="color: blue;">Test</h1></main>"#);
}

#[test_case("h1 { color: blue !important }", "<h1>T</h1>", r#"<h1 style="color: blue;">T</h1>"#; "stylesheet")]
#[test_case("h1 { color: blue !important }", r#"<h1 style="color: red">T</h1>"#, r#"<h1 style="color: blue">T</h1>"#; "stylesheet beats style attribute")]
#[test_case("h1 { color: blue !important }", r#"<h1 style="margin: 0">T</h1>"#, r#"<h1 style="color: blue;margin: 0">T</h1>"#; "merged with style attribute")]
#[test_case("h1 { color: blue }", r#"<h1 style="color: red !important">T</h1>"#, r#"<h1 style="color: red !important">T</h1>"#; "style attribute kept")]
#[test_case("h1 { color: blue !important }", r#"<h1 style="color: red !important">T</h1>"#, r#"<h1 style="color: red !important">T</h1>"#; "style attribute beats stylesheet")]
#[test_case("h1 { --c: blue; color: var(--c) !important }", "<h1>T</h1>", r#"<h1 style="--c: blue;color: var(--c);">T</h1>"#; "with var")]
fn keep_important_disabled(style: &str, body: &str, expected: &str) {
    let inliner = CssInliner::options().keep_important(false).build();
    let inlined = inliner.inline(&html!(style, body)).unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test]
fn keep_important_disabled_with_resolved_variables() {
    let inliner = CssInliner::options()
        .keep_important(false)
        .resolve_css_variables(true)
        .build();
    let inlined = inliner
        .inline(&html!(
            ":root { --c: blue } h1 { color: var(--c) !important }",
            "<h1>T</h1>"
        ))
        .unwrap();
    assert_eq!(inlined, html!(r#"<h1 style="color: blue;">T</h1>"#));
}

#[test]
fn keep_important_disabled_kept_rules() {
    let inliner = CssInliner::options()
        .keep_important(false)
        .remove_inlined_selectors(true)
        .keep_at_rules(true)
        .build();
    let inlined = inliner
        .inline(&html!(
            "h1 { color: blue !important } h1:hover { color: red !important } @media (max-width: 600px) { h1 { color: green !important } }",
            "<h1>T</h1>"
        ))
        .unwrap();
    assert!(
        inlined.contains("h1:hover { color: red !important; }"),
        "{inlined}"
    );
    assert!(inlined.contains("color: green !important"), "{inlined}");
    assert!(
        inlined.contains(r#"<h1 style="color: blue;">T</h1>"#),
        "{inlined}"
    );
}

#[test]
fn keep_important_disabled_fragment() {
    let inliner = CssInliner::options().keep_important(false).build();
    let inlined = inliner
        .inline_fragment("<h1>T</h1>", "h1 { color: blue !important }")
        .unwrap();
    assert_eq!(inlined, r#"<h1 style="color: blue;">T</h1>"#);
}

fn absolute_urls_inliner() -> CssInliner<'static> {
    CssInliner::options()
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/mail/").expect("Invalid URL"),
        ))
        .build()
}

#[test_case(r#"<img src="images/a.png">"#, r#"<img src="https://example.com/mail/images/a.png">"#; "relative path")]
#[test_case(r#"<a href="/about">A</a>"#, r#"<a href="https://example.com/about">A</a>"#; "root relative")]
#[test_case(r#"<a href="../about">A</a>"#, r#"<a href="https://example.com/about">A</a>"#; "parent directory")]
#[test_case(r#"<img src="//cdn.example.org/a.png">"#, r#"<img src="https://cdn.example.org/a.png">"#; "protocol relative")]
#[test_case(r#"<a href="?page=2&amp;sort=asc">A</a>"#, r#"<a href="?page=2&amp;sort=asc">A</a>"#; "query only")]
#[test_case(r#"<table><tbody><tr><td background="bg.png">A</td></tr></tbody></table>"#, r#"<table><tbody><tr><td background="https://example.com/mail/bg.png">A</td></tr></tbody></table>"#; "background attribute")]
#[test_case(r#"<video poster="p.png" src="v.mp4"></video>"#, r#"<video poster="https://example.com/mail/p.png" src="https://example.com/mail/v.mp4"></video>"#; "poster attribute")]
#[test_case(r#"<img srcset="a.png">"#, r#"<img srcset="https://example.com/mail/a.png">"#; "srcset single candidate")]
#[test_case(r#"<img srcset="a.png 1x, /b.png 2x">"#, r#"<img srcset="https://example.com/mail/a.png 1x, https://example.com/b.png 2x">"#; "srcset density descriptors")]
#[test_case(r#"<picture><source srcset=" a.png 480w,  https://cdn.org/b.png 800w "><img src="a.png"></picture>"#, r#"<picture><source srcset=" https://example.com/mail/a.png 480w,  https://cdn.org/b.png 800w "><img src="https://example.com/mail/a.png"></picture>"#; "srcset width descriptors with absolute candidate")]
#[test_case(r#"<img srcset="a.png, b.png 2x">"#, r#"<img srcset="https://example.com/mail/a.png, https://example.com/mail/b.png 2x">"#; "srcset trailing comma separates")]
#[test_case(r#"<img srcset="data:image/png;base64,AAAA 1x, b.png 2x">"#, r#"<img srcset="data:image/png;base64,AAAA 1x, https://example.com/mail/b.png 2x">"#; "srcset data candidate")]
#[test_case(r#"<img srcset="{{ small }} 1x, b.png 2x">"#, r#"<img srcset="{{ small }} 1x, https://example.com/mail/b.png 2x">"#; "srcset template candidate")]
#[test_case(r#"<img data-css-inline="ignore" src="a.png" srcset="a.png 1x">"#, r#"<img data-css-inline="ignore" src="a.png" srcset="a.png 1x">"#; "ignored element")]
#[test_case(r#"<a data-css-inline="ignore" href="a.html" style="background: url(a.png)">A</a>"#, r#"<a data-css-inline="ignore" href="a.html" style="background: url(a.png)">A</a>"#; "ignored element style attribute")]
#[test_case(r#"<a href="https://other.org/a">A</a>"#, r#"<a href="https://other.org/a">A</a>"#; "absolute https")]
#[test_case(r#"<a href="mailto:user@example.com">A</a>"#, r#"<a href="mailto:user@example.com">A</a>"#; "mailto")]
#[test_case(r#"<a href="tel:+123">A</a>"#, r#"<a href="tel:+123">A</a>"#; "tel")]
#[test_case(r#"<img src="data:image/png;base64,AAAA">"#, r#"<img src="data:image/png;base64,AAAA">"#; "data")]
#[test_case(r#"<img src="cid:logo">"#, r#"<img src="cid:logo">"#; "cid")]
#[test_case(r##"<a href="#top">A</a>"##, r##"<a href="#top">A</a>"##; "fragment only")]
#[test_case(r#"<a href="">A</a>"#, r#"<a href="">A</a>"#; "empty")]
#[test_case(r#"<a href="{{ url }}">A</a>"#, r#"<a href="{{ url }}">A</a>"#; "double brace template")]
#[test_case(r#"<a href="{% url 'home' %}">A</a>"#, r#"<a href="{% url 'home' %}">A</a>"#; "brace percent template")]
#[test_case(r#"<a href="<%= root_path %>">A</a>"#, r#"<a href="<%= root_path %>">A</a>"#; "angle percent template")]
#[test_case(r#"<a title="a.png" href="a.png">A</a>"#, r#"<a title="a.png" href="https://example.com/mail/a.png">A</a>"#; "other attributes untouched")]
#[test_case(r#"<div style="background: url(a.png)">A</div>"#, r#"<div style="background: url(https://example.com/mail/a.png)">A</div>"#; "style attribute unquoted")]
#[test_case(r#"<div style="background: url('a.png')">A</div>"#, r#"<div style="background: url('https://example.com/mail/a.png')">A</div>"#; "style attribute single quotes")]
#[test_case(r#"<div style='background: url("a.png")'>A</div>"#, r#"<div style="background: url(&quot;https://example.com/mail/a.png&quot;)">A</div>"#; "style attribute double quotes")]
#[test_case(r#"<div style="background: URL( a.png )">A</div>"#, r#"<div style="background: URL( https://example.com/mail/a.png )">A</div>"#; "style attribute uppercase with spaces")]
#[test_case(r#"<div style="background: url(a.png), url(https://other.org/b.png), url(data:image/png;base64,AAAA)">A</div>"#, r#"<div style="background: url(https://example.com/mail/a.png), url(https://other.org/b.png), url(data:image/png;base64,AAAA)">A</div>"#; "style attribute several urls")]
#[test_case(r#"<div style="background: url(a.png?x=1&amp;y=2)">A</div>"#, r#"<div style="background: url(https://example.com/mail/a.png?x=1&amp;y=2)">A</div>"#; "style attribute ampersand")]
#[test_case(r#"<div style="background: url({{ image }})">A</div>"#, r#"<div style="background: url({{ image }})">A</div>"#; "style attribute template")]
#[test_case(r#"<div style="background: myurl(a.png)">A</div>"#, r#"<div style="background: myurl(a.png)">A</div>"#; "style attribute other function")]
#[test_case(r#"<div style="background: url(a\).png)">A</div>"#, r#"<div style="background: url(a\).png)">A</div>"#; "style attribute escaped parenthesis")]
#[test_case(r#"<div style="background: url('a\'b.png'), url(c.png)">A</div>"#, r#"<div style="background: url('a\'b.png'), url(https://example.com/mail/c.png)">A</div>"#; "style attribute escaped quote")]
#[test_case(r#"<div style="background: url(a\ b.png)">A</div>"#, r#"<div style="background: url(a\ b.png)">A</div>"#; "style attribute escaped space")]
#[test_case(r#"<div style='content: "url(a.png)"; background: url(b.png)'>A</div>"#, r#"<div style="content: &quot;url(a.png)&quot;; background: url(https://example.com/mail/b.png)">A</div>"#; "style attribute url in double quoted string")]
#[test_case(r#"<div style="content: 'url(a.png)'">A</div>"#, r#"<div style="content: 'url(a.png)'">A</div>"#; "style attribute url in single quoted string")]
#[test_case(r#"<div style="/* url(a.png) */ background: url(b.png)">A</div>"#, r#"<div style="/* url(a.png) */ background: url(https://example.com/mail/b.png)">A</div>"#; "style attribute url in comment")]
#[test_case(r#"<div style="background: url(a.png">A</div>"#, r#"<div style="background: url(a.png">A</div>"#; "style attribute unterminated")]
#[test_case(r#"<div style="background: -webkit-image-set(url(a.png) 1x, url('b.png') 2x)">A</div>"#, r#"<div style="background: -webkit-image-set(url(https://example.com/mail/a.png) 1x, url('https://example.com/mail/b.png') 2x)">A</div>"#; "style attribute image set")]
#[test_case(r#"<div style="background: url(#filter)">A</div>"#, r#"<div style="background: url(#filter)">A</div>"#; "style attribute fragment only")]
#[test_case(r#"<a href="my file.png">A</a>"#, r#"<a href="https://example.com/mail/my%20file.png">A</a>"#; "space percent encoded")]
#[test_case(r#"<a href="a%20b.png">A</a>"#, r#"<a href="https://example.com/mail/a%20b.png">A</a>"#; "percent encoded kept")]
#[test_case(r#"<a href="ü.png">A</a>"#, r#"<a href="https://example.com/mail/%C3%BC.png">A</a>"#; "non ascii percent encoded")]
#[test_case(r#"<a href="a\b.png">A</a>"#, r#"<a href="https://example.com/mail/a/b.png">A</a>"#; "backslash as slash")]
#[test_case(r#"<a href="../../../x">A</a>"#, r#"<a href="https://example.com/x">A</a>"#; "parent beyond root")]
#[test_case(r#"<a href="a?x=1&amp;y=&quot;2&quot;#f">A</a>"#, r#"<a href="https://example.com/mail/a?x=1&amp;y=%222%22#f">A</a>"#; "query and fragment escaped once")]
#[test_case(r##"<a href="page#">A</a>"##, r##"<a href="https://example.com/mail/page#">A</a>"##; "empty fragment")]
#[test_case(r#"<a href=" a.png
">A</a>"#, r#"<a href="https://example.com/mail/a.png">A</a>"#; "surrounding whitespace")]
#[test_case(r#"<a href="   ">A</a>"#, r#"<a href="   ">A</a>"#; "whitespace only")]
#[test_case(r#"<a href="//münchen.de/a">A</a>"#, r#"<a href="https://xn--mnchen-3ya.de/a">A</a>"#; "protocol relative idn")]
#[test_case(r#"<a href="HTTPS://Other.org/X">A</a>"#, r#"<a href="HTTPS://Other.org/X">A</a>"#; "uppercase scheme")]
#[test_case(r#"<a href="javascript:void(0)">A</a>"#, r#"<a href="javascript:void(0)">A</a>"#; "javascript")]
#[test_case(r#"<a href="myapp://open">A</a>"#, r#"<a href="myapp://open">A</a>"#; "custom scheme")]
#[test_case(r#"<a href="C:\a.png">A</a>"#, r#"<a href="C:\a.png">A</a>"#; "single letter scheme")]
#[test_case(r#"<img srcset="a,b.png 1x, c.png 2x">"#, r#"<img srcset="https://example.com/mail/a,b.png 1x, https://example.com/mail/c.png 2x">"#; "srcset comma inside url")]
#[test_case(r#"<img srcset="data:image/png;base64,AAAA, b.png 2x">"#, r#"<img srcset="data:image/png;base64,AAAA, https://example.com/mail/b.png 2x">"#; "srcset data candidate without descriptor")]
#[test_case("<img srcset=\"\n a.png\n 1x,,\n b.png 2x\n\">", "<img srcset=\"\n https://example.com/mail/a.png\n 1x,,\n https://example.com/mail/b.png 2x\n\">"; "srcset newlines and empty candidates")]
#[test_case(r#"<form action="f"><input type="image" src="i.png"></form>"#, r#"<form action="f"><input type="image" src="https://example.com/mail/i.png"></form>"#; "form action untouched")]
#[test_case(r#"<svg><image xlink:href="a.png" href="b.png"></image></svg>"#, r#"<svg><image xlink:href="https://example.com/mail/a.png" href="https://example.com/mail/b.png"></image></svg>"#; "svg xlink href")]
#[test_case(r#"<a href="*|ARCHIVE|*">A</a>"#, r#"<a href="*|ARCHIVE|*">A</a>"#; "merge tag pipe")]
#[test_case(r#"<a href="[unsubscribe]">A</a>"#, r#"<a href="[unsubscribe]">A</a>"#; "merge tag brackets")]
#[test_case(r#"<a href="%%view_email_url%%">A</a>"#, r#"<a href="%%view_email_url%%">A</a>"#; "merge tag double percent")]
#[test_case(r#"<a href="%recipient.unsub%">A</a>"#, r#"<a href="%recipient.unsub%">A</a>"#; "merge tag percent")]
#[test_case(r#"<a href="${url}">A</a>"#, r#"<a href="${url}">A</a>"#; "merge tag dollar")]
#[test_case(r#"<a href="<?php echo $url; ?>">A</a>"#, r#"<a href="<?php echo $url; ?>">A</a>"#; "merge tag angle")]
#[test_case(r#"<img srcset="a.png 1x (x, y), b.png 2x">"#, r#"<img srcset="https://example.com/mail/a.png 1x (x, y), https://example.com/mail/b.png 2x">"#; "srcset comma inside descriptor parentheses")]
#[test_case(r#"<img srcset="*|IMG|* 1x, b.png 2x">"#, r#"<img srcset="*|IMG|* 1x, https://example.com/mail/b.png 2x">"#; "srcset merge tag")]
#[test_case(r#"<div style="background: url(*|IMG|*)">A</div>"#, r#"<div style="background: url(*|IMG|*)">A</div>"#; "style attribute merge tag")]
#[test_case(r#"<div style="background: url('a&quot;b.png')">A</div>"#, r#"<div style="background: url('https://example.com/mail/a%22b.png')">A</div>"#; "style attribute escaped quote resolved unescaped")]
#[test_case("<div style=\"background: url('a\u{a0}b.png')\">A</div>", r#"<div style="background: url('https://example.com/mail/a%C2%A0b.png')">A</div>"#; "style attribute non breaking space resolved unescaped")]
#[test_case(r#"<div style="font-family: A\,B; background: url(a.png)">A</div>"#, r#"<div style="font-family: A\,B; background: url(https://example.com/mail/a.png)">A</div>"#; "style attribute escaped character")]
#[test_case(r#"<div style="font-family: 'A; background: url(a.png)">A</div>"#, r#"<div style="font-family: 'A; background: url(a.png)">A</div>"#; "style attribute unterminated string")]
#[test_case(r#"<div style="background: url('a.png">A</div>"#, r#"<div style="background: url('a.png">A</div>"#; "style attribute unterminated url string")]
#[test_case(r#"<base href="assets/">"#, r#"<base href="https://example.com/mail/assets/">"#; "base element")]
#[test_case(r#"<v:image src="a.png"></v:image>"#, r#"<v:image src="https://example.com/mail/a.png"></v:image>"#; "vml element")]
#[test_case(r#"<!--[if mso]><v:fill src="a.png"/><![endif]-->"#, r#"<!--[if mso]><v:fill src="a.png"/><![endif]-->"#; "conditional comment untouched")]
fn rewrite_urls_against_attributes(fragment: &str, expected: &str) {
    let result = absolute_urls_inliner()
        .inline_fragment(fragment, "")
        .expect("Inlining failed");
    assert_eq!(result, expected);
}

#[test_case(r#"<div class="a">A</div>"#, ".a { background: url(img/a.png) }", r#"<div class="a" style="background: url(img/a.png);">A</div>"#; "inlined rule")]
#[test_case(r#"<div class="a" style="color: red">A</div>"#, r#".a { background: url("img/a.png") }"#, r#"<div class="a" style="background: url('img/a.png');color: red">A</div>"#; "merged with existing style")]
fn rewrite_urls_against_unset(fragment: &str, css: &str, expected: &str) {
    let result = CssInliner::default()
        .inline_fragment(fragment, css)
        .expect("Inlining failed");
    assert_eq!(result, expected);
}

#[test_case(r#"<div class="a">A</div>"#, ".a { background: url(img/a.png) }", r#"<div class="a" style="background: url(https://example.com/mail/img/a.png);">A</div>"#; "inlined rule")]
#[test_case(r#"<div class="a" style="color: red">A</div>"#, r#".a { background: url("img/a.png") }"#, r#"<div class="a" style="background: url('https://example.com/mail/img/a.png');color: red">A</div>"#; "merged with existing style")]
fn rewrite_urls_against_inlined_styles(fragment: &str, css: &str, expected: &str) {
    let result = absolute_urls_inliner()
        .inline_fragment(fragment, css)
        .expect("Inlining failed");
    assert_eq!(result, expected);
}

#[test]
fn rewrite_urls_against_document() {
    let inliner = CssInliner::options()
        .keep_style_tags(true)
        .rewrite_urls_against(Url::parse("https://example.com/mail/").expect("Invalid URL"))
        .build();
    let html = r#"<html><head><style>h1 { background: url(bg.png) }</style></head><body><h1><a href="page.html"><img src="/logo.png"></a></h1></body></html>"#;
    let result = inliner.inline(html).expect("Inlining failed");
    assert_eq!(
        result,
        r#"<html><head><style>h1 { background: url(https://example.com/mail/bg.png) }</style></head><body><h1 style="background: url(https://example.com/mail/bg.png);"><a href="https://example.com/mail/page.html"><img src="https://example.com/logo.png"></a></h1></body></html>"#
    );
}

#[test]
fn rewrite_urls_against_ignored_style_tag() {
    let inliner = CssInliner::options()
        .keep_style_tags(true)
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/mail/").expect("Invalid URL"),
        ))
        .build();
    let html = r#"<html><head><style data-css-inline="ignore">h1 { background: url(bg.png) }</style></head><body><h1>A</h1></body></html>"#;
    let result = inliner.inline(html).expect("Inlining failed");
    assert_eq!(
        result,
        r#"<html><head><style data-css-inline="ignore">h1 { background: url(bg.png) }</style></head><body><h1>A</h1></body></html>"#
    );
}

#[test]
fn rewrite_urls_against_kept_style_tag_strings_and_comments() {
    let inliner = CssInliner::options()
        .keep_style_tags(true)
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/mail/").expect("Invalid URL"),
        ))
        .build();
    let html = r#"<html><head><style>@import "x.css"; @IMPORT 'y.css' screen; @import url(z.css); @font-face { src: url(a.woff) format("woff") } h1 { content: "url(x.png)"; background: url(a\).png) } /* url(c.png) */ h2 { background: url("&quot;.png") }</style></head><body></body></html>"#;
    let result = inliner.inline(html).expect("Inlining failed");
    assert_eq!(
        result,
        r#"<html><head><style>@import "https://example.com/mail/x.css"; @IMPORT 'https://example.com/mail/y.css' screen; @import url(https://example.com/mail/z.css); @font-face { src: url(https://example.com/mail/a.woff) format("woff") } h1 { content: "url(x.png)"; background: url(a\).png) } /* url(c.png) */ h2 { background: url("https://example.com/mail/&quot;.png") }</style></head><body></body></html>"#
    );
}

#[test]
fn rewrite_urls_against_kept_style_tag_string_with_newline() {
    // A newline ends a string as invalid, and the `'` after it opens a string up to the end
    let inliner = CssInliner::options()
        .keep_style_tags(true)
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/mail/").expect("Invalid URL"),
        ))
        .build();
    let html = "<html><head><style>h1 { content: 'a\nb'; background: url(a.png) }</style></head><body></body></html>";
    let result = inliner.inline(html).expect("Inlining failed");
    assert_eq!(result, html);
}

#[test_case(r#"<div style="background: url(a.png)">A</div>"#, r#"<div style="background: url(https://example.com/it\'s\(1\)/a&amp;b/a.png)">A</div>"#; "unquoted")]
#[test_case(r#"<div style="background: url('a.png')">A</div>"#, r#"<div style="background: url('https://example.com/it\'s(1)/a&amp;b/a.png')">A</div>"#; "single quotes")]
#[test_case(r#"<div style='background: url("a.png")'>A</div>"#, r#"<div style="background: url(&quot;https://example.com/it's(1)/a&amp;b/a.png&quot;)">A</div>"#; "double quotes")]
#[test_case(r#"<a href="a.png">A</a>"#, r#"<a href="https://example.com/it's(1)/a&amp;b/a.png">A</a>"#; "attribute")]
fn rewrite_urls_against_base_with_css_delimiters(fragment: &str, expected: &str) {
    let result = CssInliner::options()
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/it's(1)/a&b/").expect("Invalid URL"),
        ))
        .build()
        .inline_fragment(fragment, "")
        .expect("Inlining failed");
    assert_eq!(result, expected);
}

#[test]
fn rewrite_urls_against_at_rules() {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/mail/").expect("Invalid URL"),
        ))
        .build();
    let html = r#"<html><head><style>@media (max-width: 600px) { h1 { background: url('m.png') } }</style></head><body><h1>A</h1></body></html>"#;
    let result = inliner.inline(html).expect("Inlining failed");
    assert_eq!(
        result,
        r#"<html><head><style>@media (max-width: 600px) { h1 { background: url('https://example.com/mail/m.png') } } </style></head><body><h1>A</h1></body></html>"#
    );
}

#[test]
fn remove_inlined_selectors_basic() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html =
        r#"<html><head><style>h1 { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        r#"<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>"#
    );
}

#[test]
fn remove_inlined_selectors_drops_empty_rule() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html =
        "<html><head><style>p {} h2 { color: red; }</style></head><body><h1>A</h1></body></html>";
    assert_eq!(
        inliner.inline(html).unwrap(),
        "<html><head><style>h2 { color: red; }</style></head><body><h1>A</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_partial() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>
h1 { color: blue; }
h2 { color: red; }
</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>h2 { color: red; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_multiple_blocks() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head>
<style>h1 { color: blue; }</style>
<style>h2 { color: red; }</style>
</head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head>\n\n<style>h2 { color: red; }</style>\n</head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test_case("h1 { color: blue; }"; "every rule inlined")]
#[test_case("h1 { color: blue; } h2 { color: red; }"; "some rules inlined")]
#[test_case("h1 { color: blue; } h1:hover { color: red; }"; "rule that cannot be inlined")]
fn remove_inlined_selectors_keeps_style_with_keep_attribute(css: &str) {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = format!(
        r#"<html><head><style data-css-inline="keep">{css}</style></head><body><h1>Test</h1></body></html>"#
    );
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        format!(
            r#"<html><head><style data-css-inline="keep">{css}</style></head><body><h1 style="color: blue;">Test</h1></body></html>"#
        )
    );
}

#[test]
fn remove_inlined_selectors_comma_separated() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>.a, .b { color: blue; }</style></head><body><div class="a">Test</div></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>.b { color: blue; }</style></head><body><div class=\"a\" style=\"color: blue;\">Test</div></body></html>"
    );
}

#[test_case("h1 { color: blue; }", ""; "every rule inlined")]
#[test_case(
    "h1 { color: blue; } h1:hover { color: red; }",
    "<style>h1:hover { color: red; }</style>";
    "rule that cannot be inlined"
)]
fn remove_inlined_selectors_removes_ignored_style(css: &str, kept: &str) {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = format!(
        r#"<html><head><style data-css-inline="ignore">h1 {{ color: green; }}</style><style>{css}</style></head><body><h1>Test</h1></body></html>"#
    );
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        format!(
            r#"<html><head>{kept}</head><body><h1 style="color: blue;">Test</h1></body></html>"#
        )
    );
}

#[test]
fn remove_inlined_selectors_with_at_rules() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_at_rules(true)
        .build();
    let html = r#"<html><head><style>
h1 { color: blue; }
@media (max-width: 600px) { h1 { font-size: 18px; } }
</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test_case(
    "<style>@media screen { .x { color: red } } p { color: blue }</style>",
    false,
    "<style>@media screen { .x { color: red } }</style>";
    "media"
)]
#[test_case(
    "<style>@media screen { .x { color: red } } p { color: blue }</style>",
    true,
    "<style>@media screen { .x { color: red } }</style>";
    "media with keep_style_tags"
)]
#[test_case(
    "<style>@font-face { font-family: X; src: url(x.woff) } p { color: blue } p:hover { color: red }</style>",
    false,
    "<style>@font-face { font-family: X; src: url(x.woff) }\np:hover { color: red; }</style>";
    "font face"
)]
#[test_case(
    "<style>p { color: blue }</style><style>@media print { p { color: red } }</style>",
    false,
    "<style>@media print { p { color: red } }</style>";
    "all normal rules inlined"
)]
#[test_case(
    "<style>p { color: blue }</style><style>@media print { p { color: red } }</style>",
    true,
    "<style></style><style>@media print { p { color: red } }</style>";
    "all normal rules inlined with keep_style_tags"
)]
fn remove_inlined_selectors_with_keep_at_rules_writes_at_rules_once(
    head: &str,
    keep_style_tags: bool,
    expected_head: &str,
) {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .remove_inlined_selectors(true)
        .keep_style_tags(keep_style_tags)
        .build();
    let html = format!("<html><head>{head}</head><body><p>t</p></body></html>");
    assert_eq!(
        inliner.inline(&html).unwrap(),
        format!(
            "<html><head>{expected_head}</head><body><p style=\"color: blue;\">t</p></body></html>"
        )
    );
}

#[test]
fn remove_inlined_selectors_with_keep_at_rules_keeps_extra_css_at_rules() {
    // `extra_css` has no `<style>` block, so its `@`-rules still go to a new one.
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .remove_inlined_selectors(true)
        .extra_css(Some("@media print { p { color: red } }".into()))
        .build();
    let html = "<html><head><style>@media screen { .x { color: red } } p { color: blue }</style></head><body><p>t</p></body></html>";
    assert_eq!(
        inliner.inline(html).unwrap(),
        "<html><head><style>@media print { p { color: red } } </style><style>@media screen { .x { color: red } }</style></head><body><p style=\"color: blue;\">t</p></body></html>"
    );
}

#[test_case(
    "@media screen { .x { color: red } } p { color: blue }",
    true,
    r#"<p style="color: blue;">t</p>"#;
    "media"
)]
#[test_case(
    "@font-face { font-family: X; src: url(x.woff) } p { color: blue }",
    true,
    r#"<p style="color: blue;">t</p>"#;
    "font face"
)]
#[test_case(
    "@media screen { .x { color: red } } p { color: blue }",
    false,
    "<p>t</p>";
    "without inlining style tags"
)]
#[allow(deprecated)]
fn keep_style_tags_with_keep_at_rules_writes_at_rules_once(
    style: &str,
    inline_style_tags: bool,
    expected_body: &str,
) {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .keep_style_tags(true)
        .inline_style_tags(inline_style_tags)
        .build();
    let html = format!("<html><head><style>{style}</style></head><body><p>t</p></body></html>");
    assert_eq!(
        inliner.inline(&html).unwrap(),
        format!("<html><head><style>{style}</style></head><body>{expected_body}</body></html>")
    );
}

#[test]
fn keep_style_tags_with_keep_at_rules_keeps_extra_css_at_rules() {
    // `extra_css` has no `<style>` block, so its `@`-rules still go to a new one.
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .keep_style_tags(true)
        .extra_css(Some("@media print { p { color: red } }".into()))
        .build();
    let html = "<html><head><style>@media screen { .x { color: red } } p { color: blue }</style></head><body><p>t</p></body></html>";
    assert_eq!(
        inliner.inline(html).unwrap(),
        "<html><head><style>@media print { p { color: red } } </style><style>@media screen { .x { color: red } } p { color: blue }</style></head><body><p style=\"color: blue;\">t</p></body></html>"
    );
}

#[test]
fn keep_style_tags_and_remove_inlined_selectors_with_keep_at_rules_keeps_extra_css_at_rules() {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .keep_style_tags(true)
        .remove_inlined_selectors(true)
        .extra_css(Some("@media print { p { color: red } }".into()))
        .build();
    let html = "<html><head><style>@media screen { .x { color: red } } p { color: blue }</style></head><body><p>t</p></body></html>";
    assert_eq!(
        inliner.inline(html).unwrap(),
        "<html><head><style>@media print { p { color: red } } </style><style>@media screen { .x { color: red } }</style></head><body><p style=\"color: blue;\">t</p></body></html>"
    );
}

#[test_case(
    false,
    "p { color: blue } p:hover { color: red }",
    "<style>p:hover { color: red; } </style>";
    "pseudo class"
)]
#[test_case(
    false,
    "p { color: blue } @media (max-width: 600px) { p { color: red } }",
    "<style>@media (max-width: 600px) { p { color: red } } </style>";
    "media query"
)]
#[test_case(
    true,
    "p { color: blue } a:hover { color: red } @media (max-width: 600px) { p { color: red } }",
    "<style>a:hover { color: red; } @media (max-width: 600px) { p { color: red } } </style>";
    "with keep at rules"
)]
#[test_case(
    false,
    "p { color: blue }",
    "";
    "everything inlined"
)]
fn remove_inlined_selectors_keeps_extra_css_leftovers(
    keep_at_rules: bool,
    extra_css: &str,
    expected_head: &str,
) {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_at_rules(keep_at_rules)
        .extra_css(extra_css)
        .build();
    assert_eq!(
        inliner
            .inline("<html><head></head><body><p>t</p></body></html>")
            .unwrap(),
        format!(
            r#"<html><head>{expected_head}</head><body><p style="color: blue;">t</p></body></html>"#
        )
    );
}

#[derive(Debug)]
struct FixedStylesheetResolver(&'static str);

impl css_inline::StylesheetResolver for FixedStylesheetResolver {
    fn retrieve(&self, _: &str) -> css_inline::Result<String> {
        Ok(self.0.to_string())
    }
}

#[test]
fn remove_inlined_selectors_keeps_linked_stylesheet_leftovers() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .resolver(Arc::new(FixedStylesheetResolver(
            "p { color: blue } p:hover { color: red }",
        )))
        .build();
    assert_eq!(
        inliner
            .inline(r#"<html><head><link rel="stylesheet" href="https://example.com/a.css"></head><body><p>t</p></body></html>"#)
            .unwrap(),
        r#"<html><head><style>p:hover { color: red; } </style></head><body><p style="color: blue;">t</p></body></html>"#
    );
}

#[test]
fn remove_inlined_selectors_with_at_rules_in_fragment() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_style_tags(true)
        .build();
    let html = r#"<style>
p { color: black; }
@media (prefers-color-scheme: dark) { p { color: white !important; } }
</style><p>Example</p>"#;
    let result = inliner.inline_fragment(html, "").unwrap();
    assert_eq!(
        result,
        "<style>@media (prefers-color-scheme: dark) { p { color: white !important; } }</style><p style=\"color: black;\">Example</p>"
    );
}

#[test]
fn remove_inlined_selectors_with_keep_style_tags() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_style_tags(true)
        .build();
    let html =
        r#"<html><head><style>h1 { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style></style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_empty_result() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h1 { color: blue; } p { color: red; }</style></head><body><h1>Test</h1><p>Para</p></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head></head><body><h1 style=\"color: blue;\">Test</h1><p style=\"color: red;\">Para</p></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_no_match() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>.nonexistent { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>.nonexistent { color: blue; }</style></head><body><h1>Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_disabled() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(false)
        .build();
    let html =
        r#"<html><head><style>h1 { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_multiple_unmatched_after_removal() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    // h1 matches and gets removed, .a and .b don't match and need to be comma-joined
    let html = r#"<html><head><style>h1, .a, .b { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>.a, .b { color: blue; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_empty_selector_in_list() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>.a, , .b { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>.a, .b { color: blue; }</style></head><body><h1>Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_only_at_rules() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_at_rules(true)
        .build();
    let html = r#"<html><head><style>@media print { h1 { color: blue; } }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains("@media print"));
}

#[test]
fn remove_inlined_selectors_no_style_tags() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head></head><body><h1>Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_all_matched_removes_style() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h1, p { color: blue; }</style></head><body><h1>Title</h1><p>Text</p></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head></head><body><h1 style=\"color: blue;\">Title</h1><p style=\"color: blue;\">Text</p></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_keep_style_tags_partial() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_style_tags(true)
        .build();
    let html = r#"<html><head><style>h1 { color: blue; } .unmatched { color: red; }</style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style>.unmatched { color: red; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test_case(
    "<style>@media print { p { color: red } } h1 { color: blue } .x { color: red }</style>",
    true, false, false,
    "<html><head><style>@media print { p { color: red } }\n.x { color: red; }</style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "at-rule first and rule last"
)]
#[test_case(
    "<style>@media print { p { color: red } } h1 { color: blue } .x { color: red }</style>",
    false, false, false,
    "<html><head><style>@media print { p { color: red } }\n.x { color: red; }</style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "at-rule first and rule last without keep_at_rules"
)]
#[test_case(
    "<style>.y { color: red }\n@font-face { font-family: X }\n</style>",
    true, false, false,
    "<html><head><style>.y { color: red; }\n@font-face { font-family: X }</style></head><body><h1>t</h1></body></html>";
    "rule first and at-rule last"
)]
#[test_case(
    "<style>@layer base { h1 { color: blue } .x { color: red } } .y { margin: 0 }</style>",
    true, false, false,
    "<html><head><style>@layer base {\n.x { color: red; }\n}\n.y { margin: 0; }</style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "layer block with remaining rules"
)]
#[test_case(
    "<style>@layer a, b; @layer a { h1 { color: blue } } @layer b { .x { color: red } }</style>",
    true, false, false,
    "<html><head><style>@layer a, b;\n@layer b {\n.x { color: red; }\n}</style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "layer statement and emptied layer block"
)]
#[test_case(
    "<style>@layer { .x { color: red } h1 { color: blue } }</style>",
    true, false, false,
    "<html><head><style>@layer {\n.x { color: red; }\n}</style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "anonymous layer block"
)]
#[test_case(
    "<style>h1 { color: blue }</style>",
    true, false, false,
    "<html><head></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "all rules removed"
)]
#[test_case(
    "<style>h1 { color: blue }</style>",
    true, true, false,
    "<html><head><style></style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "all rules removed with keep_style_tags"
)]
#[test_case(
    "<style>\n  h1 { color: blue }\n  \n</style>",
    true, true, false,
    "<html><head><style></style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "whitespace-only remainder"
)]
#[test_case(
    "<style>\n  .x { color: red }\n  h1 { color: blue }\n</style>",
    true, false, false,
    "<html><head><style>.x { color: red; }</style></head><body><h1 style=\"color: blue;\">t</h1></body></html>";
    "surrounding whitespace"
)]
#[test_case(
    "<style>.x, .z { color: red; margin: 0 } h1 { color: blue }</style><style>h1 { padding: 0 }</style><style>.y { color: green }</style>",
    true, false, false,
    "<html><head><style>.x, .z { color: red; margin: 0; }</style><style>.y { color: green; }</style></head><body><h1 style=\"color: blue;padding: 0;\">t</h1></body></html>";
    "multiple style tags"
)]
#[test_case(
    "<style>.x { color: red } h1 { color: blue; margin: 0 }</style>",
    true, false, true,
    "<html><head><style>.x { color: red; }</style></head><body><h1 style=\"color:blue;margin:0\">t</h1></body></html>";
    "minify_css"
)]
fn remove_inlined_selectors_rebuilds_style_content(
    head: &str,
    keep_at_rules: bool,
    keep_style_tags: bool,
    minify_css: bool,
    expected: &str,
) {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_at_rules(keep_at_rules)
        .keep_style_tags(keep_style_tags)
        .minify_css(minify_css)
        .build();
    let html = format!("<html><head>{head}</head><body><h1>t</h1></body></html>");
    assert_eq!(inliner.inline(&html).unwrap(), expected);
}

#[test]
fn remove_inlined_selectors_empty_style_tag() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_style_tags(true)
        .build();
    let html = r#"<html><head><style></style></head><body><h1>Test</h1></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert_eq!(
        result,
        "<html><head><style></style></head><body><h1>Test</h1></body></html>"
    );
}

// Tests for anchor_exists fast path with remove_inlined_selectors.
// These require documents >= 1024 bytes to trigger index building.

fn make_large_html(style: &str) -> String {
    // Create HTML >= 1024 bytes to enable index-based optimizations
    let padding = "x".repeat(1000);
    format!(
        r#"<html><head><style>{style}</style></head><body><h1 class="exists">Test</h1><!-- {padding} --></body></html>"#
    )
}

#[test]
fn remove_inlined_selectors_nonexistent_class_with_indexes() {
    // Tests the anchor_exists fast path for class selectors
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = make_large_html(".nonexistent { color: blue; }");
    let result = inliner.inline(&html).unwrap();
    // Class doesn't exist, selector should be kept
    assert!(result.contains(".nonexistent { color: blue; }"));
}

#[test]
fn remove_inlined_selectors_nonexistent_id_with_indexes() {
    // Tests the anchor_exists fast path for ID selectors
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = make_large_html("#nonexistent { color: blue; }");
    let result = inliner.inline(&html).unwrap();
    // ID doesn't exist, selector should be kept
    assert!(result.contains("#nonexistent { color: blue; }"));
}

#[test]
fn remove_inlined_selectors_nonexistent_tag_with_indexes() {
    // Tests the anchor_exists fast path for tag selectors
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = make_large_html("article { color: blue; }");
    let result = inliner.inline(&html).unwrap();
    // Tag doesn't exist, selector should be kept
    assert!(result.contains("article { color: blue; }"));
}

#[test]
fn remove_inlined_selectors_mixed_existent_nonexistent_with_indexes() {
    // Tests mixed selectors: one matches via anchor_exists, one doesn't
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = make_large_html("h1 { color: blue; } .nonexistent { color: red; }");
    let result = inliner.inline(&html).unwrap();
    // h1 exists and matches, so its selector is removed and style is inlined
    assert!(result.contains(r#"style="color: blue;""#));
    // .nonexistent doesn't exist, so its selector is kept
    assert!(result.contains(".nonexistent { color: red; }"));
}

#[test]
fn remove_inlined_selectors_comma_list_with_nonexistent_anchor() {
    // Tests comma-separated selectors where one anchor doesn't exist
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = make_large_html("h1, .nonexistent { color: blue; }");
    let result = inliner.inline(&html).unwrap();
    // h1 matches and gets inlined
    assert!(result.contains(r#"style="color: blue;""#));
    // .nonexistent doesn't exist, so that part of selector is kept
    assert!(result.contains(".nonexistent { color: blue; }"));
}

#[test]
fn remove_inlined_selectors_universal_and_attribute_selectors_with_indexes() {
    // Tests selectors that hit the `_ => true` branch in anchor_exists:
    // universal (*), attribute ([), pseudo-class (:)
    // These all return true from anchor_exists, so they proceed to normal matching
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();

    // Universal selector - matches all elements, gets inlined and removed
    let html = make_large_html("* { margin: 0; }");
    let result = inliner.inline(&html).unwrap();
    assert!(result.contains(r#"style="margin: 0;""#));
    assert!(!result.contains("* { margin: 0; }"));

    // Attribute selector - matches `class="exists"`, gets inlined and removed
    let html = make_large_html("[class] { font-weight: bold; }");
    let result = inliner.inline(&html).unwrap();
    assert!(result.contains(r#"<h1 class="exists" style="font-weight: bold;">"#));
    assert!(!result.contains("[class]"));

    // Pure pseudo-class selector starting with colon
    let html = make_large_html(":hover { color: red; }");
    let result = inliner.inline(&html).unwrap();
    // :hover can't be inlined, check it doesn't panic
    assert!(result.contains(":hover"));
}

#[test]
fn remove_inlined_selectors_nonexistent_attribute_with_indexes() {
    // No element has the attribute, so the index has no candidates
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = make_large_html("[data-nonexistent] { color: blue; }");
    let result = inliner.inline(&html).unwrap();
    assert!(result.contains("[data-nonexistent] { color: blue; }"));
    assert!(!result.contains(r#"style="color: blue;""#));
}

#[test]
fn remove_inlined_selectors_nonexistent_inner_names_with_indexes() {
    // The leftmost part exists, but a later one does not
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html =
        make_large_html("h1.nonexistent { color: blue; } body .nonexistent h1 { color: red; }");
    let result = inliner.inline(&html).unwrap();
    assert!(result.contains("h1.nonexistent { color: blue; }"));
    assert!(result.contains("body .nonexistent h1 { color: red; }"));
    assert!(!result.contains("style="));
}

#[test]
fn remove_inlined_selectors_invalid_identifier_with_indexes() {
    // Tests edge case where selector starts with . or # but has no valid identifier
    // CSS parser may reject these, but anchor_exists handles them defensively
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();

    // Empty class name after dot - extract_identifier returns None, anchor_exists returns true
    // These are invalid CSS but we handle them gracefully
    let html = make_large_html(". { color: red; }");
    let result = inliner.inline(&html).unwrap();
    // Should not panic, invalid CSS is ignored
    assert!(!result.contains(r#"style="color: red;""#));
}

#[test_case("td { background-color: #ff0000 }", "<table><tr><td>a</td></tr></table>", r##"<td bgcolor="#ff0000" style="background-color: #ff0000;">"##; "background color")]
#[test_case("td { background-color: #f00 !important }", "<table><tr><td>a</td></tr></table>", r##"<td bgcolor="#ff0000" style="background-color: #f00 !important;">"##; "short hex color")]
#[test_case("table { background-color: White }", "<table><tr><td>a</td></tr></table>", r#"<table bgcolor="white" style="background-color: White;">"#; "named color")]
#[test_case("tr { text-align: CENTER }", "<table><tr><td>a</td></tr></table>", r#"<tr align="center" style="text-align: CENTER;">"#; "text align on row")]
#[test_case("p { text-align: justify }", "<p>a</p>", r#"<p align="justify" style="text-align: justify;">"#; "text align on paragraph")]
#[test_case("th { vertical-align: top }", "<table><tr><th>a</th></tr></table>", r#"<th valign="top" style="vertical-align: top;">"#; "vertical align")]
#[test_case("img { float: right }", r#"<img src="a.png">"#, r#"<img align="right" src="a.png" style="float: right;">"#; "float on image")]
#[test_case("table { margin: 0 auto }", "<table><tr><td>a</td></tr></table>", r#"<table align="center" style="margin: 0 auto;">"#; "centered table")]
#[test_case("img { margin: auto }", r#"<img src="a.png">"#, r#"<img align="center" src="a.png" style="margin: auto;">"#; "centered image")]
#[test_case("table { margin: 10px auto 0 }", "<table><tr><td>a</td></tr></table>", r#"<table align="center" style="margin: 10px auto 0;">"#; "centered table with three margins")]
#[test_case("table { float: left; margin: 0 auto }", "<table><tr><td>a</td></tr></table>", r#"<table align="left" style="float: left;margin: 0 auto;">"#; "float wins over centering")]
#[test_case("table { border-spacing: 4px }", "<table><tr><td>a</td></tr></table>", r#"<table cellspacing="4" style="border-spacing: 4px;">"#; "border spacing")]
#[test_case("img { border: none }", r#"<img src="a.png">"#, r#"<img border="0" src="a.png" style="border: none;">"#; "no border on image")]
#[test_case("table { border: 0 }", "<table><tr><td>a</td></tr></table>", r#"<table border="0" style="border: 0;">"#; "zero border on table")]
#[test_case("img { width: 100px; height: 50px }", r#"<img src="a.png">"#, r#"<img width="100" height="50" src="a.png" style="width: 100px;height: 50px;">"#; "width and height")]
fn css_to_attributes(css: &str, body: &str, expected: &str) {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let result = inliner.inline_fragment(body, css).unwrap();
    assert!(result.contains(expected), "{result}");
}

#[test_case("td { background-color: rgb(255, 0, 0) }", "<table><tr><td>a</td></tr></table>"; "rgb color")]
#[test_case("td { background-color: transparent }", "<table><tr><td>a</td></tr></table>"; "transparent")]
#[test_case("td { background-color: var(--c) }", "<table><tr><td>a</td></tr></table>"; "variable color")]
#[test_case("td { background-color: #ff00 }", "<table><tr><td>a</td></tr></table>"; "invalid hex color")]
#[test_case("td { background-color: #ggg }", "<table><tr><td>a</td></tr></table>"; "non-hex digits")]
#[test_case("table { margin: 0 auto 0 auto 0 }", "<table><tr><td>a</td></tr></table>"; "too many margins")]
#[test_case("p { background-color: #ff0000 }", "<p>a</p>"; "background color on paragraph")]
#[test_case("td { text-align: start }", "<table><tr><td>a</td></tr></table>"; "text align keyword without attribute")]
#[test_case("table { text-align: center }", "<table><tr><td>a</td></tr></table>"; "text align on table")]
#[test_case("p { vertical-align: top }", "<p>a</p>"; "vertical align on paragraph")]
#[test_case("img { float: none }", r#"<img src="a.png">"#; "no float")]
#[test_case("p { margin: 0 auto }", "<p>a</p>"; "centered paragraph")]
#[test_case("table { margin: 0 auto 0 10px }", "<table><tr><td>a</td></tr></table>"; "auto on one side")]
#[test_case("table { border-spacing: 4px 2px }", "<table><tr><td>a</td></tr></table>"; "two border spacings")]
#[test_case("table { border: 1px solid red }", "<table><tr><td>a</td></tr></table>"; "visible border")]
fn css_to_attributes_skipped(css: &str, body: &str) {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let result = inliner.inline_fragment(body, css).unwrap();
    for attribute in [
        " bgcolor=",
        " align=",
        " valign=",
        " cellspacing=",
        " border=",
    ] {
        assert!(!result.contains(attribute), "{result}");
    }
}

#[test_case(r##"<table bgcolor="#000000"><tr><td>a</td></tr></table>"##, "table { background-color: #ffffff }", r##"<table bgcolor="#000000" style="background-color: #ffffff;">"##; "background color")]
#[test_case(r#"<table align="left"><tr><td>a</td></tr></table>"#, "table { margin: 0 auto }", r#"<table align="left" style="margin: 0 auto;">"#; "alignment")]
fn css_to_attributes_keeps_existing_attributes(body: &str, css: &str, expected: &str) {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let result = inliner.inline_fragment(body, css).unwrap();
    assert!(result.contains(expected), "{result}");
}

#[test]
fn css_to_attributes_from_style_attribute() {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let result = inliner
        .inline_fragment(
            r#"<table style="margin: 0 auto"><tr><td style="vertical-align: middle">a</td></tr></table>"#,
            "",
        )
        .unwrap();
    assert_eq!(
        result,
        r#"<table align="center" style="margin: 0 auto"><tbody><tr><td valign="middle" style="vertical-align: middle">a</td></tr></tbody></table>"#
    );
}

#[test]
fn css_to_attributes_disabled_by_default() {
    let result = css_inline::inline_fragment(
        "<table><tr><td>a</td></tr></table>",
        "table { margin: 0 auto } td { background-color: #ff0000 }",
    )
    .unwrap();
    assert!(!result.contains(" align="), "{result}");
    assert!(!result.contains(" bgcolor="), "{result}");
}

#[test]
#[allow(deprecated)]
fn deprecated_dimension_options_add_only_their_attribute() {
    let inliner = CssInliner::options().apply_width_attributes(true).build();
    let result = inliner
        .inline_fragment(
            r#"<table><tr><td>a</td></tr></table>"#,
            "table { width: 100px; height: 50px; margin: 0 auto }",
        )
        .unwrap();
    assert_eq!(
        result,
        r#"<table width="100" style="width: 100px;height: 50px;margin: 0 auto;"><tbody><tr><td>a</td></tr></tbody></table>"#
    );
}

// Tests for `width` and `height` attributes

#[test]
fn apply_width_attribute_img() {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 100px; }</style></head><body><img src="test.jpg"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="100""#));
    assert!(result.contains(r#"style="width: 100px;""#));
}

#[test]
fn apply_height_attribute_img() {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { height: 50px; }</style></head><body><img src="test.jpg"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"height="50""#));
    assert!(result.contains(r#"style="height: 50px;""#));
}

#[test_case("table{WIDTH:100px}", r#"width="100""#; "uppercase width")]
#[test_case("table{Width:100px}", r#"width="100""#; "mixed case width")]
#[test_case("table{HEIGHT:40px}", r#"height="40""#; "uppercase height")]
#[test_case("table{Height:40px}", r#"height="40""#; "mixed case height")]
fn apply_dimension_attributes_case_insensitive_property(css: &str, expected: &str) {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html =
        format!("<html><head><style>{css}</style></head><body><table></table></body></html>");
    let result = inliner.inline(&html).unwrap();
    assert!(result.contains(expected), "{result}");
}

#[test]
fn apply_both_dimension_attributes_img() {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 200px; height: 100px; }</style></head><body><img src="test.jpg"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="200""#));
    assert!(result.contains(r#"height="100""#));
}

#[test]
fn apply_width_percent_table() {
    // Tables support percentages
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>table { width: 100%; }</style></head><body><table></table></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="100%""#));
}

#[test]
fn apply_width_percent_td() {
    // TD supports percentages
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>td { width: 50%; }</style></head><body><table><tr><td></td></tr></table></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="50%""#));
}

#[test]
fn apply_width_percent_th() {
    // TH supports percentages
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>th { width: 25%; }</style></head><body><table><tr><th></th></tr></table></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="25%""#));
}

#[test]
fn apply_width_percent_img_ignored() {
    // IMG does NOT support percentages - should not add attribute
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 100%; }</style></head><body><img src="test.jpg"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));
    // But the style should still be inlined
    assert!(result.contains(r#"style="width: 100%;""#));
}

#[test]
fn skip_existing_width_attribute() {
    // Don't override existing HTML attributes
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 100px; }</style></head><body><img width="200"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="200""#));
    assert!(!result.contains(r#"width="100""#));
}

#[test]
fn skip_existing_height_attribute() {
    // Don't override existing HTML attributes
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { height: 100px; }</style></head><body><img height="200"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"height="200""#));
    assert!(!result.contains(r#"height="100""#));
}

#[test]
fn ignore_complex_css_values() {
    // calc(), em, rem, etc. are not converted
    let inliner = CssInliner::options().css_to_attributes(true).build();

    // calc() - not supported
    let html = r#"<html><head><style>img { width: calc(100% - 20px); }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));

    // em - not supported
    let html = r#"<html><head><style>img { width: 10em; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));

    // rem - not supported
    let html =
        r#"<html><head><style>img { width: 10rem; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));

    // vh - not supported
    let html = r#"<html><head><style>img { width: 50vh; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));

    // vw - not supported
    let html = r#"<html><head><style>img { width: 50vw; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));
}

#[test_case("img { width: auto; }", "", r#"width="auto""#; "width auto")]
#[test_case("img { width: AUTO; }", "", r#"width="auto""#; "width uppercase auto")]
#[test_case("img { width: auto !important; }", "", r#"width="auto""#; "width auto important")]
#[test_case("", "width: auto !important", r#"width="auto""#; "width inline auto important")]
#[test_case("img { width: 100PX; }", "", r#"width="100""#; "width uppercase unit")]
#[test_case("img { width: 100Px; }", "", r#"width="100""#; "width mixed case unit")]
#[test_case("img { height: auto; }", "", r#"height="auto""#; "height auto")]
#[test_case("img { height: AUTO; }", "", r#"height="auto""#; "height uppercase auto")]
#[test_case("img { height: auto !important; }", "", r#"height="auto""#; "height auto important")]
#[test_case("", "height: auto !important", r#"height="auto""#; "height inline auto important")]
#[test_case("img { height: 100PX; }", "", r#"height="100""#; "height uppercase unit")]
#[test_case("img { height: 100Px; }", "", r#"height="100""#; "height mixed case unit")]
fn apply_dimension_value(stylesheet: &str, inline_style: &str, expected: &str) {
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = format!(
        r#"<html><head><style>{stylesheet}</style></head><body><img style="{inline_style}"></body></html>"#
    );
    let result = inliner.inline(&html).unwrap();
    assert!(result.contains(expected), "{result}");
}

#[test]
fn apply_unitless_width() {
    // Unitless values should work (treated as pixels)
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 100; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="100""#));
}

#[test]
fn dimension_attributes_disabled_by_default() {
    let html = r#"<html><head><style>img { width: 100px; height: 50px; }</style></head><body><img></body></html>"#;
    let result = inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));
    assert!(!result.contains(r#" height=""#));
    // But styles should still be inlined
    assert!(result.contains(r#"style="width: 100px;height: 50px;""#));
}

#[test]
fn dimension_attributes_on_unsupported_elements() {
    // Only table, td, th, img support dimension attributes
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>div { width: 100px; height: 50px; }</style></head><body><div></div></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));
    assert!(!result.contains(r#" height=""#));
}

#[test]
fn dimension_attributes_decimal_values() {
    // Decimal values should work
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html =
        r#"<html><head><style>img { width: 100.5px; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="100.5""#));
}

#[test]
fn dimension_attributes_negative_values() {
    // Negative values are passed through (let the browser handle validity)
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html =
        r#"<html><head><style>img { width: -10px; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="-10""#));
}

#[test]
fn outlook_compatibility_example() {
    // Test simulating Outlook-compatible email HTML
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>
        img { width: 600px; height: 400px; }
        table { width: 100%; }
        td { width: 50%; height: 100px; }
    </style></head><body>
        <table><tr><td><img src="photo.jpg"></td></tr></table>
    </body></html>"#;
    let result = inliner.inline(html).unwrap();
    // Verify: width="600" height="400" on img
    assert!(result.contains(r#"width="600""#));
    assert!(result.contains(r#"height="400""#));
    // Verify: width="100%" on table
    assert!(result.contains(r#"width="100%""#));
    // Verify: width="50%" height="100" on td
    assert!(result.contains(r#"width="50%""#));
    assert!(result.contains(r#"height="100""#));
}

#[test]
fn apply_dimensions_all_supported_elements() {
    // Verify all supported elements (table, td, th, img) work together
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>
        table { width: 600px; height: 400px; }
        td { width: 200px; height: 100px; }
        th { width: 150px; height: 50px; }
        img { width: 100px; height: 75px; }
    </style></head><body>
        <table><tr><th></th></tr><tr><td><img src="test.jpg"></td></tr></table>
    </body></html>"#;
    let result = inliner.inline(html).unwrap();
    // table
    assert!(result.contains(r#"width="600""#));
    assert!(result.contains(r#"height="400""#));
    // td
    assert!(result.contains(r#"width="200""#));
    assert!(result.contains(r#"height="100""#));
    // th
    assert!(result.contains(r#"width="150""#));
    assert!(result.contains(r#"height="50""#));
    // img
    assert!(result.contains(r#"width="100""#));
    assert!(result.contains(r#"height="75""#));
}

#[test]
fn apply_zero_width_height() {
    // Zero values should be applied
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 0px; height: 0; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="0""#));
    assert!(result.contains(r#"height="0""#));
}

#[test]
fn apply_width_with_important() {
    // !important declarations are converted to attributes (with !important stripped from the attribute value)
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 100px !important; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    // Width attribute is added with the numeric value (no !important)
    assert!(result.contains(r#"width="100""#));
    // The style attribute still contains the full value with !important
    assert!(result.contains(r#"style="width: 100px !important;""#));
}

#[test]
fn apply_width_percent_with_important() {
    // !important percentage values for table elements
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>table { width: 50% !important; }</style></head><body><table></table></body></html>"#;
    let result = inliner.inline(html).unwrap();
    // Width attribute is added with the percentage value (no !important)
    assert!(result.contains(r#"width="50%""#));
    // The style attribute still contains the full value with !important
    assert!(result.contains(r#"style="width: 50% !important;""#));
}

#[test]
fn apply_width_specificity() {
    // More specific selector should win
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>
        img { width: 50px; }
        img.large { width: 200px; }
    </style></head><body><img class="large"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    // Should use the more specific rule
    assert!(result.contains(r#"width="200""#));
    assert!(!result.contains(r#"width="50""#));
}

#[test]
fn apply_width_from_inline_style() {
    // Inline `style` wins over stylesheet rules (CSS cascade), and the dimension attribute
    // reflects that effective value.
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 50px; }</style></head><body><img style="width: 100px;"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    // Effective (inline) value is used for the attribute
    assert!(result.contains(r#"width="100""#));
    assert!(result.contains(r#"style="width: 100px""#));
}

#[test]
fn apply_dimension_from_inline_style_only() {
    // Dimensions present only in the element's inline `style` attribute (no stylesheet rule)
    // still produce width/height attributes. See GH-725.
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html =
        r#"<html><body><img src="t.jpg" style="width: 600px; height: 400px;"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="600""#));
    assert!(result.contains(r#"height="400""#));
}

#[test]
fn apply_width_stylesheet_important_beats_inline() {
    // Cascade: stylesheet `!important` beats a normal inline declaration, so the
    // attribute reflects the stylesheet value (not the inline one).
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 50px !important; }</style></head><body><img style="width: 100px;"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="50""#));
}

#[test]
fn apply_width_inline_important_beats_stylesheet_important() {
    // Inline `!important` wins over stylesheet `!important`.
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html = r#"<html><head><style>img { width: 50px !important; }</style></head><body><img style="width: 100px !important;"></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(result.contains(r#"width="100""#));
}

#[test]
fn ignore_shorthand_dimensions() {
    // Ensure we don't accidentally process shorthands like `border-width`
    let inliner = CssInliner::options().css_to_attributes(true).build();
    let html =
        r#"<html><head><style>img { border-width: 5px; }</style></head><body><img></body></html>"#;
    let result = inliner.inline(html).unwrap();
    assert!(!result.contains(r#" width=""#));
}

// Fragments with leading/trailing whitespace were silently returning only the whitespace.
// See GH-692
#[test_case(" <h1>Hello World!</h1>", " <h1 style=\"color: blue;\">Hello World!</h1>"; "one-space")]
#[test_case("\n<h1>Hello World!</h1>", "\n<h1 style=\"color: blue;\">Hello World!</h1>"; "newline")]
#[test_case("  <h1>Hello World!</h1>  ", "  <h1 style=\"color: blue;\">Hello World!</h1>  "; "two-spaces")]
fn inline_fragment_surrounding_whitespace(input: &str, expected: &str) {
    let inlined = css_inline::inline_fragment(input, "h1 { color: blue; }").unwrap();
    assert_eq!(inlined, expected);
}

// Fragments containing structural HTML tags (<html>, <head>, <body>, <style>) should be handled
// correctly: structural tags are stripped and content is inlined as expected.
// See GH-693
#[test_case("<body><h1>Hello</h1></body>", "", "<h1>Hello</h1>"; "body-tag")]
#[test_case("<body><style>h1 { color: red; }</style><h1>Hello</h1></body>", "", "<h1 style=\"color: red;\">Hello</h1>"; "body-with-style")]
#[test_case("<head></head><body><h1>Hello</h1></body>", "h1 { color: red; }", "<h1 style=\"color: red;\">Hello</h1>"; "head-and-body")]
#[test_case("<style>h1 { color: red; }</style><h1>Hello</h1>", "", "<h1 style=\"color: red;\">Hello</h1>"; "style-tag-and-content")]
#[test_case("<html><head><style>h1 { color: red; }</style></head><body><h1>Hello</h1></body></html>", "", "<h1 style=\"color: red;\">Hello</h1>"; "full-html-page")]
fn inline_fragment_structural_tags(input: &str, css: &str, expected: &str) {
    let inlined = css_inline::inline_fragment(input, css).unwrap();
    assert_eq!(inlined, expected);
}

#[test_case("<tr><td>a</td></tr>", r#"<tr style="color: blue;"><td style="color: red;">a</td></tr>"#; "row")]
#[test_case("<tr><td>a</td></tr><tr><td>b</td></tr>", r#"<tr style="color: blue;"><td style="color: red;">a</td></tr><tr style="color: blue;"><td style="color: red;">b</td></tr>"#; "rows")]
#[test_case("<td>a</td><td>b</td>", r#"<td style="color: red;">a</td><td style="color: red;">b</td>"#; "cells")]
#[test_case("<tbody><tr><td>a</td></tr></tbody>", r#"<tbody><tr style="color: blue;"><td style="color: red;">a</td></tr></tbody>"#; "table body")]
#[test_case("<style>td { font-weight: bold }</style><tr><td>a</td></tr>", r#"<tr style="color: blue;"><td style="font-weight: bold;color: red;">a</td></tr>"#; "style tag before row")]
#[test_case("<p>a</p><table><tr><td>b</td></tr></table>", r#"<p>a</p><table><tbody><tr style="color: blue;"><td style="color: red;">b</td></tr></tbody></table>"#; "whole table")]
fn inline_fragment_table_parts(input: &str, expected: &str) {
    let inlined =
        css_inline::inline_fragment(input, "td { color: red } tr { color: blue }").unwrap();
    assert_eq!(inlined, expected);
}

#[test]
fn remove_inlined_selectors_keeps_at_rules() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1>Test</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1 style="color: blue;">Test</h1></body></html>"#
    );
}

#[test]
fn remove_inlined_selectors_keeps_at_rules_with_keep_style_tags() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .keep_style_tags(true)
        .build();
    let html = r#"<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1>Test</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1 style="color: blue;">Test</h1></body></html>"#
    );
}

#[test]
fn remove_inlined_selectors_keeps_source_order_with_at_rules() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h2 { color: red; } @media (max-width: 600px) { h1 { font-size: 18px; } } h3 { color: green; } h1 { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        "<html><head><style>h2 { color: red; }\n@media (max-width: 600px) { h1 { font-size: 18px; } }\nh3 { color: green; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>"
    );
}

#[test]
fn remove_inlined_selectors_keeps_at_rules_without_block() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>@import url("print.css"); h1 { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style>@import url("print.css");</style></head><body><h1 style="color: blue;">Test</h1></body></html>"#
    );
}

#[test]
#[allow(deprecated)]
fn remove_inlined_selectors_without_inlining_style_tags_keeps_blocks() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .inline_style_tags(false)
        .keep_at_rules(true)
        .keep_style_tags(true)
        .build();
    let html = r#"<html><head><style>h1 { color: blue } @media (x) { h1 { color: red } }</style></head><body><h1>T</h1></body></html>"#;
    assert_eq!(inliner.inline(html).unwrap(), html);
}

#[test]
fn remove_inlined_selectors_keeps_at_rules_after_comments() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h1 { color: blue; } /* mobile */ @media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1>Test</h1></body></html>"#;
    let inlined = inliner.inline(html).unwrap();
    assert!(
        inlined.contains("@media (max-width: 600px) { h1 { font-size: 18px; } }</style>"),
        "{inlined}"
    );
}

#[test]
fn remove_inlined_selectors_keeps_at_rules_outside_style_tags() {
    let inliner = CssInliner::options()
        .remove_inlined_selectors(true)
        .extra_css(Some(
            "@media (max-width: 600px) { h1 { font-size: 18px; } }".into(),
        ))
        .build();
    let html = r#"<html><head><style></style><style>h1 { color: blue; }</style></head><body><h1>Test</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } } </style></head><body><h1 style="color: blue;">Test</h1></body></html>"#
    );
}

#[test]
fn remove_inlined_selectors_ends_unterminated_at_rules_with_their_block() {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; }</style><style>h2 { color: green; }</style></head><body><h1>Test</h1><h2>Test</h2></body></html>"#;
    let inlined = inliner.inline(html).unwrap();
    assert!(
        inlined.contains("<style>@media (max-width: 600px) { h1 { font-size: 18px; }</style>"),
        "{inlined}"
    );
}

#[test]
fn remove_inlined_selectors_ignores_rejected_qualified_rules() {
    // A trailing selector without a block is rejected by the parser but is not an `@`-rule.
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = r#"<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } } h2</style></head><body><h1>Test</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style>@media (max-width: 600px) { h1 { font-size: 18px; } }</style></head><body><h1 style="color: blue;">Test</h1></body></html>"#
    );
}

fn assert_ancestor_selector(css: &str, body: &str, expected: &str, padding: &str) {
    let html = format!(
        r#"<html><head><style>{css}</style></head><body><!--{padding}-->{body}</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(
        inlined.contains(&format!("<!--{padding}-->{expected}</body>")),
        "{inlined}"
    );
}

fn assert_ancestor_selector_fragment(css: &str, body: &str, expected: &str, padding: &str) {
    let inlined = css_inline::inline_fragment(&format!("<!--{padding}-->{body}"), css).unwrap();
    assert_eq!(inlined, format!("<!--{padding}-->{expected}"));
}

#[test_case(".a .x { color: red; }", "<div class=\"a\"><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div class=\"a\"><p class=\"x\" style=\"color: red;\">1</p></div><p class=\"x\">2</p>"; "class present and absent")]
#[test_case(".missing .x { color: red; }", "<div class=\"a\"><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div class=\"a\"><p class=\"x\">1</p></div><p class=\"x\">2</p>"; "missing class")]
#[test_case("#i > .x { color: red; }", "<div id=\"i\"><p class=\"x\">1</p><div><p class=\"x\">2</p></div></div>", "<div id=\"i\"><p class=\"x\" style=\"color: red;\">1</p><div><p class=\"x\">2</p></div></div>"; "id child")]
#[test_case("#missing .x { color: red; }", "<div id=\"i\"><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div id=\"i\"><p class=\"x\">1</p></div><p class=\"x\">2</p>"; "missing id")]
#[test_case("section p { color: red; }", "<section><div><p>1</p></div></section><p>2</p>", "<section><div><p style=\"color: red;\">1</p></div></section><p>2</p>"; "tags")]
#[test_case(".a.b .x { color: red; }", "<div class=\"b  a c\"><p class=\"x\">1</p></div><div class=\"a\"><p class=\"x\">2</p></div>", "<div class=\"b  a c\"><p class=\"x\" style=\"color: red;\">1</p></div><div class=\"a\"><p class=\"x\">2</p></div>"; "multi class ancestor")]
#[test_case(".a .b .x { color: red; }", "<div class=\"a\"><div class=\"b\"><p class=\"x\">1</p></div></div><div class=\"b\"><p class=\"x\">2</p></div>", "<div class=\"a\"><div class=\"b\"><p class=\"x\" style=\"color: red;\">1</p></div></div><div class=\"b\"><p class=\"x\">2</p></div>"; "two ancestors")]
#[test_case(".a .x { color: red; }", "<div class=\"a\u{A0}b\"><p class=\"x\">1</p></div><div class=\"b a\"><p class=\"x\">2</p></div>", "<div class=\"a&nbsp;b\"><p class=\"x\">1</p></div><div class=\"b a\"><p class=\"x\" style=\"color: red;\">2</p></div>"; "non css whitespace in class")]
#[test_case(".a\\a0 b .x { color: red; }", "<div class=\"a\u{A0}b\"><p class=\"x\">1</p></div><div class=\"b a\"><p class=\"x\">2</p></div>", "<div class=\"a&nbsp;b\"><p class=\"x\" style=\"color: red;\">1</p></div><div class=\"b a\"><p class=\"x\">2</p></div>"; "escaped non css whitespace in class")]
#[test_case(".b .x { color: red; }", "<div class=\"a\x0Cb\"><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div class=\"a\x0Cb\"><p class=\"x\" style=\"color: red;\">1</p></div><p class=\"x\">2</p>"; "form feed in class")]
#[test_case(".a\\:b .x { color: red; }", "<div class=\"a:b\"><p class=\"x\">1</p></div><div class=\"a\"><p class=\"x\">2</p></div>", "<div class=\"a:b\"><p class=\"x\" style=\"color: red;\">1</p></div><div class=\"a\"><p class=\"x\">2</p></div>"; "escaped class")]
#[test_case("DIV .x { color: red; }", "<div><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div><p class=\"x\" style=\"color: red;\">1</p></div><p class=\"x\">2</p>"; "uppercase tag")]
#[test_case("DIV > P { color: red; }", "<div><p>1</p></div><p>2</p>", "<div><p style=\"color: red;\">1</p></div><p>2</p>"; "uppercase tags")]
#[test_case("foreignObject .x { color: red; }", "<svg><foreignObject><p class=\"x\">1</p></foreignObject></svg><p class=\"x\">2</p>", "<svg><foreignObject><p class=\"x\" style=\"color: red;\">1</p></foreignObject></svg><p class=\"x\">2</p>"; "mixed case foreign tag")]
#[test_case(":not(.a) > .x { color: red; }", "<div class=\"a\"><p class=\"x\">1</p></div><div><p class=\"x\">2</p></div>", "<div class=\"a\"><p class=\"x\">1</p></div><div><p class=\"x\" style=\"color: red;\">2</p></div>"; "negation")]
#[test_case(".a + .b .c { color: red; }", "<p class=\"a\"></p><div class=\"b\"><p class=\"c\">1</p></div><div class=\"b\"><p class=\"c\">2</p></div>", "<p class=\"a\"></p><div class=\"b\"><p class=\"c\" style=\"color: red;\">1</p></div><div class=\"b\"><p class=\"c\">2</p></div>"; "adjacent sibling then descendant")]
#[test_case(".a ~ .b > .c { color: red; }", "<div class=\"b\"><p class=\"c\">1</p></div><p class=\"a\"></p><div class=\"b\"><p class=\"c\">2</p></div><div class=\"b\"><p class=\"c\">3</p></div>", "<div class=\"b\"><p class=\"c\">1</p></div><p class=\"a\"></p><div class=\"b\"><p class=\"c\" style=\"color: red;\">2</p></div><div class=\"b\"><p class=\"c\" style=\"color: red;\">3</p></div>"; "general sibling then child")]
#[test_case(".x .a + .b { color: red; }", "<div class=\"x\"><p class=\"a\"></p><p class=\"b\">1</p></div><p class=\"a\"></p><p class=\"b\">2</p>", "<div class=\"x\"><p class=\"a\"></p><p class=\"b\" style=\"color: red;\">1</p></div><p class=\"a\"></p><p class=\"b\">2</p>"; "descendant then adjacent sibling")]
#[test_case("body > .x { color: red; }", "<p class=\"x\">1</p><div><p class=\"x\">2</p></div>", "<p class=\"x\" style=\"color: red;\">1</p><div><p class=\"x\">2</p></div>"; "root chain")]
fn ancestor_selectors(css: &str, body: &str, expected: &str) {
    assert_ancestor_selector(css, body, expected, "");
    assert_ancestor_selector(css, body, expected, PADDING);
}

#[test_case(".a .x { color: red; }", "<div class=\"a\"><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div class=\"a\"><p class=\"x\" style=\"color: red;\">1</p></div><p class=\"x\">2</p>"; "class present and absent")]
#[test_case(".missing .x { color: red; }", "<div class=\"a\"><p class=\"x\">1</p></div><p class=\"x\">2</p>", "<div class=\"a\"><p class=\"x\">1</p></div><p class=\"x\">2</p>"; "missing class")]
#[test_case("div p { color: red; }", "<p>1</p><div><p>2</p></div>", "<p>1</p><div><p style=\"color: red;\">2</p></div>"; "top level element")]
#[test_case(":not(.a) > .x { color: red; }", "<div class=\"a\"><p class=\"x\">1</p></div><div><p class=\"x\">2</p></div>", "<div class=\"a\"><p class=\"x\">1</p></div><div><p class=\"x\" style=\"color: red;\">2</p></div>"; "negation")]
#[test_case(".a + .b .c { color: red; }", "<p class=\"a\"></p><div class=\"b\"><p class=\"c\">1</p></div><div class=\"b\"><p class=\"c\">2</p></div>", "<p class=\"a\"></p><div class=\"b\"><p class=\"c\" style=\"color: red;\">1</p></div><div class=\"b\"><p class=\"c\">2</p></div>"; "adjacent sibling then descendant")]
fn ancestor_selectors_fragment(css: &str, body: &str, expected: &str) {
    assert_ancestor_selector_fragment(css, body, expected, "");
    assert_ancestor_selector_fragment(css, body, expected, PADDING);
}

#[test_case(".a:not(.missing)", "", r#"<p class="a" style="color: red;">"#; "negation small")]
#[test_case(".a:not(.missing)", PADDING, r#"<p class="a" style="color: red;">"#; "negation large")]
#[test_case(".x [class~=missing]", "", r#"<p class="missing" style="color: red;">"#; "class attribute small")]
#[test_case(".x [class~=missing]", PADDING, r#"<p class="missing" style="color: red;">"#; "class attribute large")]
#[test_case(r".x .mi\73 sing", "", r#"<p class="missing" style="color: red;">"#; "escape small")]
#[test_case(r".x .mi\73 sing", PADDING, r#"<p class="missing" style="color: red;">"#; "escape large")]
#[test_case(".a, .absent", "", r#"<p class="a" style="color: red;">"#; "list small")]
#[test_case(".a, .absent", PADDING, r#"<p class="a" style="color: red;">"#; "list large")]
#[test_case("DIV.x P.a", "", r#"<p class="a" style="color: red;">"#; "uppercase tags small")]
#[test_case("DIV.x P.a", PADDING, r#"<p class="a" style="color: red;">"#; "uppercase tags large")]
fn selectors_with_names_outside_compounds(selector: &str, padding: &str, expected: &str) {
    let html = format!(
        r#"<html><head><style>{selector} {{ color: red; }}</style></head><body><!--{padding}--><div class="x"><p class="a">A</p><p class="missing">B</p></div></body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(inlined.contains(expected), "{inlined}");
}

// Small documents use a linear scan, large ones use element indexes. Both must agree.
fn assert_index_paths_agree(css: &str, body: &str, fragment: bool) {
    let padding = format!("<!--{PADDING}{PADDING}-->");
    for remove_inlined_selectors in [false, true] {
        let inliner = CssInliner::options()
            .remove_inlined_selectors(remove_inlined_selectors)
            .build();
        let run = |pad: &str| {
            let output = if fragment {
                inliner.inline_fragment(&format!("{body}{pad}"), css)
            } else {
                inliner.inline(&format!(
                    "<html><head><style>{css}</style></head><body>{body}{pad}</body></html>"
                ))
            };
            output.unwrap().replace(pad, "")
        };
        assert_eq!(
            run(&padding),
            run(""),
            "remove_inlined_selectors={remove_inlined_selectors}"
        );
    }
}

#[test_case("h1.missing { color: red; } h1.present { color: blue; }", r#"<h1 class="present">A</h1><h1>B</h1>"#; "missing class after tag")]
#[test_case("body .missing h1 { color: red; } body .present h1 { color: blue; }", r#"<div class="present"><h1>A</h1></div><h1>B</h1>"#; "missing class in descendant chain")]
#[test_case("h1#missing { color: red; } h1#present { color: blue; }", r#"<h1 id="present">A</h1><h1>B</h1>"#; "missing id after tag")]
#[test_case("p:not(.missing) { color: red; } p:not(.present) { color: blue; }", r#"<p class="present">A</p><p>B</p>"#; "not missing class")]
#[test_case("svg foreignobject { color: red; }", r#"<svg><foreignObject>A<foreignobject>B</foreignobject></foreignObject></svg><foreignobject>C</foreignobject>"#; "svg lowercase tag")]
#[test_case("svg foreignObject { color: red; }", r#"<svg><foreignObject>A</foreignObject></svg><foreignobject>B</foreignobject>"#; "svg exact case tag")]
#[test_case("[viewbox] { color: red; }", r#"<svg viewBox="0 0 1 1"></svg><div viewbox="1">A</div><div>B</div>"#; "svg lowercase attribute")]
#[test_case("[viewBox] { color: red; }", r#"<svg viewBox="0 0 1 1"></svg><div viewbox="1">A</div><div>B</div>"#; "svg mixed case attribute")]
#[test_case("[hidden] { color: red; } [missing] { color: blue; }", "<p hidden>A</p><p>B</p>"; "boolean attribute")]
#[test_case("[data-role=button] { color: red; }", r#"<a data-role="button">A</a><a data-role="link">B</a><a>C</a>"#; "attribute value")]
#[test_case(".a .x { color: red; } .missing .x { color: blue; } #i > .x { margin: 0; } .a.b > div .x { padding: 0; }", r#"<div class="a b" id="i"><p class="x">A</p><div><p class="x">B</p></div></div><p class="x">C</p><div class="b"><div><p class="x">D</p></div></div>"#; "ancestor classes and ids")]
#[test_case("DIV P { color: red; } foreignObject .x { color: blue; } .a + .b .x { margin: 0; } .a ~ .b > .x { padding: 0; } :not(.a) > .x { border: 0; }", r#"<div class="a"></div><div class="b"><p class="x">A</p></div><svg><foreignObject><p class="x">B</p></foreignObject></svg><div class="b"><p>C</p></div>"#; "ancestor tags and siblings")]
#[test_case(".a .missing { color: red; } .a .b { color: blue; }", r#"<div class="a"><p class="b">A</p><p>B</p></div>"#; "missing class after present class")]
#[test_case(".a:not(.missing) { color: red; }", r#"<p class="a">A</p><p>B</p>"#; "missing class in negation after class")]
#[test_case(".a [class~=missing] { color: red; }", r#"<div class="a"><p class="missing">A</p><p>B</p></div>"#; "class attribute after class")]
#[test_case(r".a .pre\73 ent { color: red; }", r#"<div class="a"><p class="present">A</p><p>B</p></div>"#; "escaped class")]
#[test_case("[data-a][data-b] { color: red; } [data-a][data-missing] { color: blue; }", "<p data-a data-b>A</p><p data-a>B</p><p data-b>C</p>"; "compound attributes")]
#[test_case("#a { color: red; } #b { color: blue; }", r#"<p id="a" id="b">A</p><p id="b" id="a">B</p>"#; "duplicate id attribute")]
#[test_case(".a { color: red; } .b { color: blue; }", r#"<p class="a" class="b">A</p><p class="b" class="a">B</p>"#; "duplicate class attribute")]
fn index_paths_agree(css: &str, body: &str) {
    assert_index_paths_agree(css, body, false);
}

#[test_case("h1.missing { color: red; } h1.present { color: blue; }", r#"<h1 class="present">A</h1><h1>B</h1>"#; "missing class after tag")]
#[test_case("p:not(.missing) { color: red; } p:not(.present) { color: blue; }", r#"<p class="present">A</p><p>B</p>"#; "not missing class")]
#[test_case("svg foreignObject { color: red; }", r#"<svg><foreignObject>A</foreignObject></svg><foreignobject>B</foreignobject>"#; "svg exact case tag")]
#[test_case("[viewBox] { color: red; }", r#"<svg viewBox="0 0 1 1"></svg><div viewbox="1">A</div><div>B</div>"#; "svg mixed case attribute")]
#[test_case(".a .x { color: red; } .missing .x { color: blue; } #i > .x { margin: 0; } .a.b > div .x { padding: 0; }", r#"<div class="a b" id="i"><p class="x">A</p><div><p class="x">B</p></div></div><p class="x">C</p><div class="b"><div><p class="x">D</p></div></div>"#; "ancestor classes and ids")]
#[test_case("DIV P { color: red; } foreignObject .x { color: blue; } .a + .b .x { margin: 0; } .a ~ .b > .x { padding: 0; } :not(.a) > .x { border: 0; }", r#"<div class="a"></div><div class="b"><p class="x">A</p></div><svg><foreignObject><p class="x">B</p></foreignObject></svg><div class="b"><p>C</p></div>"#; "ancestor tags and siblings")]
#[test_case("[data-a][data-b] { color: red; } [data-a][data-missing] { color: blue; }", "<p data-a data-b>A</p><p data-a>B</p><p data-b>C</p>"; "compound attributes")]
fn index_paths_agree_fragment(css: &str, body: &str) {
    assert_index_paths_agree(css, body, true);
}

#[test_case(""; "small")]
#[test_case(PADDING; "large")]
fn repeated_body_tag_adds_missing_attributes(padding: &str) {
    let html = format!(
        r#"<html><head><style>[data-x] {{ color: red; }} .late {{ margin: 0; }} #late {{ padding: 0; }}</style></head><body><p>x</p><!--{padding}--><body data-x="2" class="late" id="late">"#
    );
    let inlined = inline(&html).unwrap();
    assert!(
        inlined.contains(&format!(
            r#"<body class="late" data-x="2" id="late" style="color: red;margin: 0;padding: 0;"><p>x</p><!--{padding}--></body>"#
        )),
        "{inlined}"
    );
}

#[test_case("#a { color: red; }", "<p id=\"a\">1</p><p id=\"a\">2</p>", r#"<p id="a" style="color: red;">1</p><p id="a" style="color: red;">2</p>"#, ""; "small")]
#[test_case("#a { color: red; }", "<p id=\"a\">1</p><p id=\"a\">2</p>", r#"<p id="a" style="color: red;">1</p><p id="a" style="color: red;">2</p>"#, PADDING; "large")]
#[test_case("p#a { color: red; }", "<p id=\"a\">1</p><p id=\"a\">2</p><span id=\"a\">3</span>", r#"<p id="a" style="color: red;">1</p><p id="a" style="color: red;">2</p><span id="a">3</span>"#, ""; "compound small")]
#[test_case("p#a { color: red; }", "<p id=\"a\">1</p><p id=\"a\">2</p><span id=\"a\">3</span>", r#"<p id="a" style="color: red;">1</p><p id="a" style="color: red;">2</p><span id="a">3</span>"#, PADDING; "compound large")]
#[test_case("#a.b { color: red; }", "<p id=\"a\" class=\"b\">1</p><p id=\"a\" class=\"b\">2</p><p id=\"a\">3</p>", r#"<p class="b" id="a" style="color: red;">1</p><p class="b" id="a" style="color: red;">2</p><p id="a">3</p>"#, ""; "id class small")]
#[test_case("#a.b { color: red; }", "<p id=\"a\" class=\"b\">1</p><p id=\"a\" class=\"b\">2</p><p id=\"a\">3</p>", r#"<p class="b" id="a" style="color: red;">1</p><p class="b" id="a" style="color: red;">2</p><p id="a">3</p>"#, PADDING; "id class large")]
#[test_case("div #a { color: red; }", "<div><p id=\"a\">1</p></div><div><p id=\"a\">2</p></div><p id=\"a\">3</p>", r#"<div><p id="a" style="color: red;">1</p></div><div><p id="a" style="color: red;">2</p></div><p id="a">3</p>"#, ""; "descendant small")]
#[test_case("div #a { color: red; }", "<div><p id=\"a\">1</p></div><div><p id=\"a\">2</p></div><p id=\"a\">3</p>", r#"<div><p id="a" style="color: red;">1</p></div><div><p id="a" style="color: red;">2</p></div><p id="a">3</p>"#, PADDING; "descendant large")]
fn duplicate_ids_are_all_styled(css: &str, body: &str, expected: &str, padding: &str) {
    let html = format!(
        r#"<html><head><style>{css}</style></head><body><!--{padding}-->{body}</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(
        inlined.contains(&format!("<!--{padding}-->{expected}</body>")),
        "{inlined}"
    );
}

#[test_case(
    r#"<body title="a"><body title="b">"#,
    r#"<html><head></head><body title="a"></body></html>"#;
    "attribute"
)]
#[test_case(
    r#"<style>#main { color: red; } #other { color: blue; } .first { margin: 0; } .second { padding: 0; }</style><body id="main" class="first"><body id="other" class="second">"#,
    r#"<html><head></head><body class="first" id="main" style="margin: 0;color: red;"></body></html>"#;
    "class and id"
)]
fn repeated_body_tag_keeps_existing_attributes(html: &str, expected: &str) {
    let inlined = inline(html).unwrap();
    assert_eq!(inlined, expected);
}

#[test]
fn repeated_html_tag_adds_missing_attributes() {
    let inlined = inline(r#"<html lang="en"><html dir="rtl">"#).unwrap();
    assert_eq!(
        inlined,
        r#"<html lang="en" dir="rtl"><head></head><body></body></html>"#
    );
}

const NOT_LIST: &str = ".x:not([type=checkbox], [type=radio])";
const NOT_LIST_BODY: &str = r#"<input class="x" type="radio"><input class="x" type="text">"#;
const NOT_LIST_EXPECTED: &str =
    r#"<input class="x" type="radio"><input class="x" type="text" style="color: red;">"#;
const NOT_CLASSES: &str = ".y:not(.a, .b)";
const NOT_CLASSES_BODY: &str = r#"<p class="y b">B</p><p class="y">Y</p>"#;
const NOT_CLASSES_EXPECTED: &str = r#"<p class="y b">B</p><p class="y" style="color: red;">Y</p>"#;
const ATTRIBUTE_VALUE: &str = r#"[title="a,b"]"#;
const ATTRIBUTE_VALUE_BODY: &str = r#"<p title="a,b">AB</p><p title="a">A</p>"#;
const ATTRIBUTE_VALUE_EXPECTED: &str =
    r#"<p title="a,b" style="color: red;">AB</p><p title="a">A</p>"#;
const STRING_PAREN: &str = r#"[title="("], h3"#;
const STRING_PAREN_BODY: &str = r#"<p title="(">P</p><h3>H</h3>"#;
const STRING_PAREN_EXPECTED: &str =
    r#"<p title="(" style="color: red;">P</p><h3 style="color: red;">H</h3>"#;
const ESCAPED_COMMA: &str = r".a\,b";
const ESCAPED_COMMA_BODY: &str = r#"<p class="a,b">P</p><b>B</b>"#;
const ESCAPED_COMMA_EXPECTED: &str = r#"<p class="a,b" style="color: red;">P</p><b>B</b>"#;
const PLAIN_LIST: &str = "h1, h2";
const PLAIN_LIST_BODY: &str = "<h1>1</h1><h2>2</h2><h3>3</h3>";
const PLAIN_LIST_EXPECTED: &str =
    r#"<h1 style="color: red;">1</h1><h2 style="color: red;">2</h2><h3>3</h3>"#;

#[test_case(NOT_LIST, NOT_LIST_BODY, NOT_LIST_EXPECTED, ""; "not attributes small")]
#[test_case(NOT_LIST, NOT_LIST_BODY, NOT_LIST_EXPECTED, PADDING; "not attributes large")]
#[test_case(NOT_CLASSES, NOT_CLASSES_BODY, NOT_CLASSES_EXPECTED, ""; "not classes small")]
#[test_case(NOT_CLASSES, NOT_CLASSES_BODY, NOT_CLASSES_EXPECTED, PADDING; "not classes large")]
#[test_case(ATTRIBUTE_VALUE, ATTRIBUTE_VALUE_BODY, ATTRIBUTE_VALUE_EXPECTED, ""; "attribute value small")]
#[test_case(ATTRIBUTE_VALUE, ATTRIBUTE_VALUE_BODY, ATTRIBUTE_VALUE_EXPECTED, PADDING; "attribute value large")]
#[test_case(STRING_PAREN, STRING_PAREN_BODY, STRING_PAREN_EXPECTED, ""; "parenthesis in string small")]
#[test_case(STRING_PAREN, STRING_PAREN_BODY, STRING_PAREN_EXPECTED, PADDING; "parenthesis in string large")]
#[test_case(ESCAPED_COMMA, ESCAPED_COMMA_BODY, ESCAPED_COMMA_EXPECTED, ""; "escaped comma small")]
#[test_case(ESCAPED_COMMA, ESCAPED_COMMA_BODY, ESCAPED_COMMA_EXPECTED, PADDING; "escaped comma large")]
#[test_case(PLAIN_LIST, PLAIN_LIST_BODY, PLAIN_LIST_EXPECTED, ""; "plain list small")]
#[test_case(PLAIN_LIST, PLAIN_LIST_BODY, PLAIN_LIST_EXPECTED, PADDING; "plain list large")]
fn selector_list_top_level_commas(selectors: &str, body: &str, expected: &str, padding: &str) {
    let html = format!(
        r#"<html><head><style>{selectors} {{ color: red; }}</style></head><body><!--{padding}-->{body}</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert_eq!(
        inlined,
        format!(r#"<html><head></head><body><!--{padding}-->{expected}</body></html>"#)
    );
}

#[test_case(""; "small")]
#[test_case(PADDING; "large")]
fn remove_inlined_selectors_keeps_unmatched_not_list(padding: &str) {
    let inliner = CssInliner::options().remove_inlined_selectors(true).build();
    let html = format!(
        r#"<html><head><style>h1, .y:not(.a, .b) {{ color: red; }}</style></head><body><!--{padding}--><h1>T</h1><p class="y b">P</p></body></html>"#
    );
    let result = inliner.inline(&html).unwrap();
    assert_eq!(
        result,
        format!(
            r#"<html><head><style>.y:not(.a, .b) {{ color: red; }}</style></head><body><!--{padding}--><h1 style="color: red;">T</h1><p class="y b">P</p></body></html>"#
        )
    );
}

#[test_case("a:hover { color: red; }", "<a href=\"/u\">x</a>", r#"<a href="/u">x</a>"#, ""; "hover small")]
#[test_case("a:hover { color: red; }", "<a href=\"/u\">x</a>", r#"<a href="/u">x</a>"#, PADDING; "hover large")]
#[test_case("p:focus { color: red; }", "<p>x</p>", r#"<p>x</p>"#, ""; "focus small")]
#[test_case("p:focus { color: red; }", "<p>x</p>", r#"<p>x</p>"#, PADDING; "focus large")]
#[test_case(".x:hover .y { color: red; }", "<div class=\"x\"><p class=\"y\">x</p></div>", r#"<div class="x"><p class="y">x</p></div>"#, ""; "hover in ancestor small")]
#[test_case(".x:hover .y { color: red; }", "<div class=\"x\"><p class=\"y\">x</p></div>", r#"<div class="x"><p class="y">x</p></div>"#, PADDING; "hover in ancestor large")]
#[test_case("a:not(:hover) { color: red; }", "<a href=\"/u\">x</a>", r#"<a href="/u" style="color: red;">x</a>"#, ""; "hover in negation small")]
#[test_case("a:not(:hover) { color: red; }", "<a href=\"/u\">x</a>", r#"<a href="/u" style="color: red;">x</a>"#, PADDING; "hover in negation large")]
#[test_case(":not(.x):hover { color: red; }", "<p>x</p>", r#"<p>x</p>"#, ""; "hover after negation small")]
#[test_case(":not(.x):hover { color: red; }", "<p>x</p>", r#"<p>x</p>"#, PADDING; "hover after negation large")]
#[test_case("a:hover, p { color: red; }", "<a href=\"/u\">x</a><p>y</p>", r#"<a href="/u">x</a><p style="color: red;">y</p>"#, ""; "hover in list small")]
#[test_case("a:hover, p { color: red; }", "<a href=\"/u\">x</a><p>y</p>", r#"<a href="/u">x</a><p style="color: red;">y</p>"#, PADDING; "hover in list large")]
#[test_case("input:checked { color: red; }", "<input checked=\"\">", r#"<input checked="">"#, ""; "checked small")]
#[test_case("input:checked { color: red; }", "<input checked=\"\">", r#"<input checked="">"#, PADDING; "checked large")]
#[test_case("a:link { color: red; }", "<a href=\"/u\">x</a>", r#"<a href="/u" style="color: red;">x</a>"#, ""; "link small")]
#[test_case("a:link { color: red; }", "<a href=\"/u\">x</a>", r#"<a href="/u" style="color: red;">x</a>"#, PADDING; "link large")]
fn never_matching_pseudo_classes(css: &str, body: &str, expected: &str, padding: &str) {
    let html = format!(
        r#"<html><head><style>{css}</style></head><body><!--{padding}-->{body}</body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert!(
        inlined.contains(&format!("<!--{padding}-->{expected}</body>")),
        "{inlined}"
    );
}

#[test_case(":root", "", r#"<html class="x" style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "root small")]
#[test_case(":root", PADDING, r#"<html class="x" style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "root large")]
#[test_case("html:root", "", r#"<html class="x" style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "tag root small")]
#[test_case("html:root", PADDING, r#"<html class="x" style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "tag root large")]
#[test_case(":root.x", "", r#"<html class="x" style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "root class small")]
#[test_case(":root.x", PADDING, r#"<html class="x" style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "root class large")]
#[test_case(":root.y", "", r#"<html class="x"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "root missing class small")]
#[test_case(":root.y", PADDING, r#"<html class="x"><head></head><body><!--{padding}--><p>A</p></body></html>"#; "root missing class large")]
#[test_case(":root > body", "", r#"<html class="x"><head></head><body style="color: red;"><!--{padding}--><p>A</p></body></html>"#; "root child small")]
#[test_case(":root > body", PADDING, r#"<html class="x"><head></head><body style="color: red;"><!--{padding}--><p>A</p></body></html>"#; "root child large")]
#[test_case(":root p", "", r#"<html class="x"><head></head><body><!--{padding}--><p style="color: red;">A</p></body></html>"#; "root descendant small")]
#[test_case(":root p", PADDING, r#"<html class="x"><head></head><body><!--{padding}--><p style="color: red;">A</p></body></html>"#; "root descendant large")]
#[test_case(":not(:root)", "", r#"<html class="x"><head style="color: red;"></head><body style="color: red;"><!--{padding}--><p style="color: red;">A</p></body></html>"#; "not root small")]
#[test_case(":not(:root)", PADDING, r#"<html class="x"><head style="color: red;"></head><body style="color: red;"><!--{padding}--><p style="color: red;">A</p></body></html>"#; "not root large")]
fn root_selector(selector: &str, padding: &str, expected: &str) {
    let html = format!(
        r#"<html class="x"><head><style>{selector} {{ color: red; }}</style></head><body><!--{padding}--><p>A</p></body></html>"#
    );
    let inlined = inline(&html).unwrap();
    assert_eq!(inlined, expected.replace("{padding}", padding));
}

#[test_case(""; "small")]
#[test_case(PADDING; "large")]
fn root_selector_fragment(padding: &str) {
    let inlined = css_inline::inline_fragment(
        &format!("<p>A</p><!--{padding}--><div><p>B</p></div>"),
        ":root { color: red; } :root p { margin: 0; }",
    )
    .unwrap();
    assert_eq!(
        inlined,
        format!(
            r#"<p style="color: red;">A</p><!--{padding}--><div style="color: red;"><p style="margin: 0;">B</p></div>"#
        )
    );
}

#[test_case("print", "@media print { p { color: red } }", r#"<p style="color: red;">x</p>"#; "matching type")]
#[test_case("screen", "@media print { p { color: red } }", "<p>x</p>"; "other type")]
#[test_case("print", "@media all { p { color: red } }", r#"<p style="color: red;">x</p>"#; "all")]
#[test_case("print", "@media only print { p { color: red } }", r#"<p style="color: red;">x</p>"#; "only")]
#[test_case("print", "@media not screen { p { color: red } }", r#"<p style="color: red;">x</p>"#; "not other type")]
#[test_case("print", "@media not print { p { color: red } }", "<p>x</p>"; "not matching type")]
#[test_case("print", "@media not all { p { color: red } }", "<p>x</p>"; "not all")]
#[test_case("print", "@media screen, print { p { color: red } }", r#"<p style="color: red;">x</p>"#; "comma list")]
#[test_case("print", "@media (min-width: 1px), print { p { color: red } }", r#"<p style="color: red;">x</p>"#; "comma list with features")]
#[test_case("print", "@media screen, tv { p { color: red } }", "<p>x</p>"; "comma list without match")]
#[test_case("Print", "@MEDIA PRINT { p { color: red } }", r#"<p style="color: red;">x</p>"#; "case insensitive")]
#[test_case("print", "@media/* a */print/* b */{ p { color: red } }", r#"<p style="color: red;">x</p>"#; "comments")]
#[test_case("print", "@media print and (min-width: 1px) { p { color: red } }", "<p>x</p>"; "type with feature")]
#[test_case("print", "@media (min-width: 1px) { p { color: red } }", "<p>x</p>"; "feature only")]
#[test_case("print", "@media not (min-width: 1px) { p { color: red } }", "<p>x</p>"; "negated feature")]
#[test_case("print", "@media { p { color: red } }", "<p>x</p>"; "empty query")]
#[test_case("print", "p { color: blue } @media print { p { color: red } }", r#"<p style="color: red;">x</p>"#; "overrides earlier rule")]
#[test_case("print", "@media print { p { color: red } } p { color: blue }", r#"<p style="color: blue;">x</p>"#; "overridden by later rule")]
#[test_case("print", "@media print { p { color: red } } body p { color: blue }", r#"<p style="color: blue;">x</p>"#; "loses to higher specificity")]
#[test_case("print", "@media print { p { color: red !important } } body p { color: blue }", r#"<p style="color: red !important;">x</p>"#; "important")]
#[test_case("print", "@media print { @media all { p { color: red } } }", r#"<p style="color: red;">x</p>"#; "nested matching")]
#[test_case("print", "@media print { p { color: red } @media screen { p { color: blue } } }", r#"<p style="color: red;">x</p>"#; "nested other type")]
#[test_case("print", "@media screen { @media print { p { color: red } } }", "<p>x</p>"; "inside other type")]
#[test_case("print", "@supports (display: grid) { @media print { p { color: red } } }", "<p>x</p>"; "inside supports")]
#[test_case("print", "@layer a { p { color: blue } } @media print { @layer a { p { color: red } } }", r#"<p style="color: red;">x</p>"#; "layer inside media")]
#[test_case("print", "@layer a, b; @layer b { p { color: blue } } @layer a { @media print { p { color: red } } }", r#"<p style="color: blue;">x</p>"#; "media inside earlier layer")]
#[test_case("print", "@layer a { @media print { p { color: red } } } @layer b { @media screen { p { color: blue } } }", r#"<p style="color: red;">x</p>"#; "media inside layers")]
fn media_type(media_type: &str, style: &str, expected: &str) {
    let inliner = CssInliner::options().media_type(media_type).build();
    assert_eq!(
        inliner.inline(&html!(style, "<p>x</p>")).unwrap(),
        html!(expected)
    );
}

#[test_case(
    "@media print { p { color: red } } @media screen { p { color: blue } }",
    r#"<html><head><style>@media screen { p { color: blue } } </style></head><body><p style="color: red;">x</p></body></html>"#;
    "matching block is not kept"
)]
#[test_case(
    "@media print { p { color: red } @media screen { p { color: blue } } @media (min-width: 1px) { p { margin: 0 } } }",
    r#"<html><head><style>@media screen { p { color: blue } } @media (min-width: 1px) { p { margin: 0 } } </style></head><body><p style="color: red;">x</p></body></html>"#;
    "nested blocks that do not apply are kept"
)]
#[test_case(
    "@layer a { @media print { p { color: red } @media screen { p { color: blue } } } }",
    r#"<html><head><style>@layer a { @media screen { p { color: blue } } } </style></head><body><p style="color: red;">x</p></body></html>"#;
    "nested block stays in its layer"
)]
#[test_case(
    "@supports (display: grid) { @media print { p { color: red } } }",
    r#"<html><head><style>@supports (display: grid) { @media print { p { color: red } } } </style></head><body><p>x</p></body></html>"#;
    "inside supports"
)]
fn media_type_with_keep_at_rules(style: &str, expected: &str) {
    let inliner = CssInliner::options()
        .media_type("print")
        .keep_at_rules(true)
        .build();
    assert_eq!(inliner.inline(&html!(style, "<p>x</p>")).unwrap(), expected);
}

#[test]
fn media_type_with_remove_inlined_selectors() {
    let inliner = CssInliner::options()
        .media_type("print")
        .remove_inlined_selectors(true)
        .build();
    let html = html!(
        "@media print { p { color: red } .unused { color: blue } } @media screen { p { margin: 0 } }",
        "<p>x</p>"
    );
    assert_eq!(
        inliner.inline(&html).unwrap(),
        "<html><head><style>.unused { color: blue; }\n@media screen { p { margin: 0 } }</style></head><body><p style=\"color: red;\">x</p></body></html>"
    );
}

#[test_case(false, "<html><head></head><body><p>x</p></body></html>"; "at-rules dropped")]
#[test_case(
    true,
    "<html><head><style>@media print { p { color: red } } @media all { p { margin: 0 } } </style></head><body><p>x</p></body></html>";
    "at-rules kept"
)]
fn media_type_unset(keep_at_rules: bool, expected: &str) {
    let html = html!(
        "@media print { p { color: red } } @media all { p { margin: 0 } }",
        "<p>x</p>"
    );
    let options = InlineOptions::default().keep_at_rules(keep_at_rules);
    assert_eq!(CssInliner::new(options).inline(&html).unwrap(), expected);
}

#[test]
fn extra_css_reset() {
    let inliner = CssInliner::options()
        .extra_css("p { color: red }")
        .extra_css(None)
        .build();
    assert_eq!(
        inliner.inline("<p>x</p>").unwrap(),
        "<html><head></head><body><p>x</p></body></html>"
    );
}

#[test]
fn media_type_reset() {
    let inliner = CssInliner::options()
        .media_type("print")
        .media_type(None)
        .build();
    let html = html!("@media print { p { color: red } }", "<p>x</p>");
    assert_eq!(
        inliner.inline(&html).unwrap(),
        "<html><head></head><body><p>x</p></body></html>"
    );
}

#[test]
fn media_type_keeps_at_rules_of_ignored_style_tags_and_extra_css() {
    let options = InlineOptions::default()
        .inline_style_tags(false)
        .keep_at_rules(true)
        .media_type("print")
        .extra_css(Some("@media print { p { color: blue } }".into()));
    let html = html!(
        "@media print { p { color: red } } @media screen { p { margin: 0 } }",
        "<p>x</p>"
    );
    assert_eq!(
        CssInliner::new(options).inline(&html).unwrap(),
        "<html><head><style>@media print { p { color: red } } @media screen { p { margin: 0 } } @media print { p { color: blue } } </style></head><body><p>x</p></body></html>"
    );
}

#[test]
fn media_type_in_extra_css_and_fragments() {
    let inliner = CssInliner::options()
        .media_type("print")
        .extra_css(Some("@media print { p { color: red } }".into()))
        .build();
    assert_eq!(
        inliner.inline(&html!("<p>x</p>")).unwrap(),
        html!(r#"<p style="color: red;">x</p>"#)
    );
    assert_eq!(
        inliner
            .inline_fragment("<p>x</p>", "@media print { p { margin: 0 } }")
            .unwrap(),
        r#"<p style="color: red;margin: 0;">x</p>"#
    );
}

#[test_case(r#"<style>"#, true; "no attribute")]
#[test_case(r#"<style media="">"#, true; "empty")]
#[test_case(r#"<style media=" ">"#, true; "blank")]
#[test_case(r#"<style media="all">"#, true; "all")]
#[test_case(r#"<style media="screen">"#, true; "screen")]
#[test_case(r#"<style media="only screen">"#, true; "only screen")]
#[test_case(r#"<style media="not print">"#, true; "not print")]
#[test_case(r#"<style media="print, screen">"#, true; "list with screen")]
#[test_case(r#"<style media="print">"#, false; "print")]
#[test_case(r#"<style media="PRINT">"#, false; "print uppercase")]
#[test_case(r#"<style media="not all">"#, false; "not all")]
#[test_case(r#"<style media="screen and (min-width:480px)">"#, false; "media feature")]
#[test_case(r#"<svg><style media="print">"#, false; "svg print")]
fn style_media_attribute(open_tag: &str, inlined: bool) {
    let close_tag = if open_tag.starts_with("<svg>") {
        "</style></svg>"
    } else {
        "</style>"
    };
    let html = format!(
        "<html><head>{open_tag}p {{ color: red }}{close_tag}</head><body><p>x</p></body></html>"
    );
    let expected = if inlined {
        r#"<p style="color: red;">x</p>"#
    } else {
        "<p>x</p>"
    };
    assert!(inline(&html).unwrap().contains(expected));
}

#[test_case("print", true; "matching type")]
#[test_case("all", true; "all")]
#[test_case("screen", false; "other type")]
#[test_case("print and (min-width: 1px)", false; "type with feature")]
fn style_media_attribute_with_media_type(media: &str, inlined: bool) {
    let inliner = CssInliner::options().media_type("print").build();
    let html = format!(
        r#"<html><head><style media="{media}">p {{ color: red }}</style></head><body><p>x</p></body></html>"#
    );
    let expected = if inlined {
        html!(r#"<p style="color: red;">x</p>"#)
    } else {
        html!("<p>x</p>")
    };
    assert_eq!(inliner.inline(&html).unwrap(), expected);
}

const RESPONSIVE: &str = r#"<html><head><style>p { color: red }</style><style media="screen and (min-width:480px)">p { width: 100% !important }</style></head><body><p>x</p></body></html>"#;

#[test_case(
    InlineOptions::default(),
    r#"<html><head></head><body><p style="color: red;">x</p></body></html>"#;
    "dropped"
)]
#[test_case(
    InlineOptions::default().keep_at_rules(true),
    r#"<html><head><style media="screen and (min-width:480px)">p { width: 100% !important }</style></head><body><p style="color: red;">x</p></body></html>"#;
    "kept with keep_at_rules"
)]
#[test_case(
    InlineOptions::default().keep_style_tags(true),
    r#"<html><head><style>p { color: red }</style><style media="screen and (min-width:480px)">p { width: 100% !important }</style></head><body><p style="color: red;">x</p></body></html>"#;
    "kept with keep_style_tags"
)]
#[test_case(
    InlineOptions::default().remove_inlined_selectors(true),
    r#"<html><head><style media="screen and (min-width:480px)">p { width: 100% !important }</style></head><body><p style="color: red;">x</p></body></html>"#;
    "kept with remove_inlined_selectors"
)]
#[test_case(
    InlineOptions::default().keep_at_rules(true).inline_style_tags(false),
    r#"<html><head><style media="screen and (min-width:480px)">p { width: 100% !important }</style></head><body><p>x</p></body></html>"#;
    "kept with keep_at_rules without inlining style tags"
)]
fn style_media_attribute_not_applying(options: InlineOptions, expected: &str) {
    assert_eq!(
        CssInliner::new(options).inline(RESPONSIVE).unwrap(),
        expected
    );
}

#[test]
fn style_media_attribute_keeps_nested_at_rules_in_place() {
    let inliner = CssInliner::options().keep_at_rules(true).build();
    let html = r#"<html><head><style media="print">@media (min-width: 1px) { p { margin: 0 } } p { color: red }</style></head><body><p>x</p></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style media="print">@media (min-width: 1px) { p { margin: 0 } } p { color: red }</style></head><body><p>x</p></body></html>"#
    );
}

#[test_case(InlineOptions::default(), "<html><head></head><body><h1>x</h1></body></html>"; "dropped")]
#[test_case(
    InlineOptions::default().keep_at_rules(true),
    r#"<html><head><link rel="stylesheet" href="tests/external.css" media="print"></head><body><h1>x</h1></body></html>"#;
    "kept with keep_at_rules"
)]
#[test_case(
    InlineOptions::default().keep_link_tags(true),
    r#"<html><head><link rel="stylesheet" href="tests/external.css" media="print"></head><body><h1>x</h1></body></html>"#;
    "kept with keep_link_tags"
)]
fn link_media_attribute_not_applying(options: InlineOptions, expected: &str) {
    let html = r#"<html><head><link rel="stylesheet" href="tests/external.css" media="print"></head><body><h1>x</h1></body></html>"#;
    assert_eq!(CssInliner::new(options).inline(html).unwrap(), expected);
}

#[test_case("all"; "all")]
#[test_case("screen"; "screen")]
fn link_media_attribute_applying(media: &str) {
    let html = format!(
        r#"<html><head><link rel="stylesheet" href="tests/external.css" media="{media}"></head><body><h1>x</h1></body></html>"#
    );
    assert_file(
        inline(&html),
        r#"<body><h1 style="color: blue;">x</h1></body></html>"#,
    );
}

#[test_case(
    "@media print { .h { color: red } .zzz { color: blue } }",
    "@media print { .h { color: red } }";
    "unused rule"
)]
#[test_case(
    "@media print { h1 { color: red } h2 { color: blue } }",
    "@media print { h1 { color: red } }";
    "unused tag"
)]
#[test_case(
    "@media print { .zzz { color: blue } .h { color: red } }",
    "@media print { .h { color: red } }";
    "unused rule first"
)]
#[test_case(
    "@supports (display: grid) { @media print { .zzz { color: blue } .h { color: red } } }",
    "@supports (display: grid) { @media print { .h { color: red } } }";
    "nested conditional"
)]
#[test_case(
    "@supports (display: grid) { @media print { .zzz { color: blue } } .h { color: red } }",
    "@supports (display: grid) { .h { color: red } }";
    "nested conditional left empty"
)]
#[test_case("@media print { .zzz { color: blue } }", ""; "block left empty")]
#[test_case(
    "@supports (display: grid) { @media print { .zzz { color: blue } } }",
    "";
    "nested blocks left empty"
)]
#[test_case("@media print { }", ""; "empty block")]
#[test_case("@container (min-width: 1px) { .zzz { color: blue } }", ""; "container")]
#[test_case("@-moz-document url-prefix() { .zzz { color: blue } }", ""; "moz document")]
#[test_case("@MEDIA print { .zzz { color: blue } }", ""; "uppercase name")]
#[test_case(
    "@media print { .h:hover { color: red } .h:focus-within { color: red } }",
    "@media print { .h:hover { color: red } .h:focus-within { color: red } }";
    "state pseudo-class"
)]
#[test_case(
    "@media print { .zzz:hover { color: red } .zzz:HOVER:target { color: red } .h:checked { color: red } }",
    "@media print { .h:checked { color: red } }";
    "state pseudo-class on a missing class"
)]
#[test_case(
    "@media print { .h::after { content: 'x' } .h:before { content: 'x' } }",
    "@media print { .h::after { content: 'x' } .h:before { content: 'x' } }";
    "pseudo-element"
)]
#[test_case(
    "@media print { .zzz::after { content: 'x' } .zzz:before { content: 'x' } .h::selection { color: red } }",
    "@media print { .h::selection { color: red } }";
    "pseudo-element on a missing class"
)]
#[test_case(
    "@media print { :hover { color: red } ::selection { color: red } h2 > :hover { color: red } }",
    "@media print { :hover { color: red } ::selection { color: red } h2 > :hover { color: red } }";
    "pseudo without a compound"
)]
#[test_case(
    "@media print { .zzz:not(:hover) { color: red } .zzz:is(.a:focus) { color: red } }",
    "@media print { .zzz:not(:hover) { color: red } .zzz:is(.a:focus) { color: red } }";
    "nested state pseudo-class"
)]
#[test_case(
    "@media print { .h:not(.zzz) { color: red } .h:not(.h) { color: red } .h:first-child { color: red } .h:empty { color: red } a:link { color: red } }",
    "@media print { .h:not(.zzz) { color: red } .h:first-child { color: red } }";
    "static pseudo-class"
)]
#[test_case(
    "@media print { .zzz..x { color: red } .zzz:lang(en) { color: red } { color: red } }",
    "@media print { .zzz..x { color: red } .zzz:lang(en) { color: red } { color: red } }";
    "unparsable selector"
)]
#[test_case(
    r#"@media print { .zzz\:hover:hover { color: red } [title=":hover"].zzz:hover { color: red } .zzz/**/:hover { color: red } & .zzz { color: red } }"#,
    r#"@media print { .zzz\:hover:hover { color: red } [title=":hover"].zzz:hover { color: red } .zzz/**/:hover { color: red } & .zzz { color: red } }"#;
    "undecided selector syntax"
)]
#[test_case(
    "@media print { .zzz, .h , .yyy:hover { color: red } }",
    "@media print { .h { color: red } }";
    "selector list"
)]
#[test_case(
    "@media print { .zzz, .yyy { color: red } }",
    "";
    "selector list without matches"
)]
#[test_case(
    "@media print { .zzz, .h:hover, ..x { color: red } }",
    "@media print { .h:hover, ..x { color: red } }";
    "selector list with undecided selectors"
)]
#[test_case(
    "@media print {\n  /* c */\n  .zzz { color: blue }\n  /* d */\n  .h { color: red }\n}",
    "@media print {\n  /* d */\n  .h { color: red }\n}";
    "comments and whitespace"
)]
#[test_case(
    "@font-face { font-family: X; src: url(x.woff) } @keyframes spin { from { color: red } to { color: blue } } @page { margin: 0 }",
    "@font-face { font-family: X; src: url(x.woff) } @keyframes spin { from { color: red } to { color: blue } } @page { margin: 0 }";
    "other at-rules"
)]
#[test_case(
    "@media print { @font-face { font-family: X } @keyframes spin { from { color: red } to { color: blue } } .zzz { color: blue } }",
    "@media print { @font-face { font-family: X } @keyframes spin { from { color: red } to { color: blue } } }";
    "other at-rules in a conditional"
)]
#[test_case(
    "@media print { @layer a { .zzz { color: blue } } @layer { .zzz { color: blue } } @layer b.c { .h { color: red } .zzz { color: blue } } }",
    "@media print { @layer a; @layer b.c { .h { color: red } } }";
    "layers in a conditional"
)]
#[test_case(
    "@layer a { @media print { .zzz { color: blue } .h { color: red } } }",
    "@layer a { @media print { .h { color: red } } }";
    "conditional in a layer"
)]
#[test_case(
    "@layer a { @media print { .zzz { color: blue } } }",
    "";
    "conditional in a layer left empty"
)]
#[test_case(
    "@layer a, b; @layer a { @media print { .zzz { color: blue } } } @layer b { @media print { .h { color: red } } }",
    "@layer a, b; @layer b { @media print { .h { color: red } } }";
    "layer statement"
)]
#[test_case(
    "@media print { .zzz { color: blue }",
    "@media print { .zzz { color: blue }";
    "unterminated"
)]
#[test_case(
    "@media print { .zzz { color: blue } } /* c */",
    "";
    "trailing comment"
)]
fn remove_unused_at_rules(css: &str, expected: &str) {
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .remove_unused_at_rules(true)
        .build();
    // Small documents have no element indexes
    for padding in ["", PADDING] {
        let html = format!(
            r#"<html><head><style>{css}</style></head><body><!--{padding}--><h1 class="h">t</h1></body></html>"#
        );
        let style = if expected.is_empty() {
            String::new()
        } else {
            format!("<style>{expected} </style>")
        };
        assert_eq!(
            inliner.inline(&html).unwrap(),
            format!(
                r#"<html><head>{style}</head><body><!--{padding}--><h1 class="h">t</h1></body></html>"#
            )
        );
    }
}

#[test]
fn remove_unused_at_rules_is_off_by_default() {
    let html = r#"<html><head><style>@media print { .h { color: red } .zzz { color: blue } }</style></head><body><h1 class="h">t</h1></body></html>"#;
    assert_eq!(
        CssInliner::options()
            .keep_at_rules(true)
            .build()
            .inline(html)
            .unwrap(),
        r#"<html><head><style>@media print { .h { color: red } .zzz { color: blue } } </style></head><body><h1 class="h">t</h1></body></html>"#
    );
}

#[test]
fn remove_unused_at_rules_without_kept_at_rules() {
    let html = r#"<html><head><style>@media print { .h { color: red } .zzz { color: blue } }</style></head><body><h1 class="h">t</h1></body></html>"#;
    assert_eq!(
        CssInliner::options()
            .remove_unused_at_rules(true)
            .build()
            .inline(html)
            .unwrap(),
        r#"<html><head></head><body><h1 class="h">t</h1></body></html>"#
    );
}

#[test_case(
    "@media print { .h { margin: 0 } .zzz { margin: 1px } } .h { color: red } .q { color: blue }",
    false,
    "<style>@media print { .h { margin: 0 } }\n.q { color: blue; }</style>";
    "at-rule and leftover"
)]
#[test_case(
    "@media print { .zzz { margin: 1px } } .h { color: red } .q { color: blue }",
    false,
    "<style>.q { color: blue; }</style>";
    "leftover only"
)]
#[test_case("@media print { .zzz { margin: 1px } } .h { color: red }", false, ""; "nothing left")]
#[test_case(
    "@media print { .zzz { margin: 1px } } .h { color: red }",
    true,
    "<style></style>";
    "nothing left with keep_style_tags"
)]
#[test_case(
    "@layer a { @media print { .zzz { margin: 1px } } .h { color: red } } @layer b { .q { color: blue } }",
    false,
    "<style>@layer b {\n.q { color: blue; }\n}</style>";
    "emptied layer"
)]
fn remove_unused_at_rules_with_remove_inlined_selectors(
    css: &str,
    keep_style_tags: bool,
    expected_head: &str,
) {
    // With and without `keep_at_rules` the `<style>` at-rules stay in their rewritten block
    for keep_at_rules in [false, true] {
        let inliner = CssInliner::options()
            .remove_inlined_selectors(true)
            .remove_unused_at_rules(true)
            .keep_at_rules(keep_at_rules)
            .keep_style_tags(keep_style_tags)
            .build();
        let html = format!(
            r#"<html><head><style>{css}</style></head><body><h1 class="h">t</h1></body></html>"#
        );
        assert_eq!(
            inliner.inline(&html).unwrap(),
            format!(
                r#"<html><head>{expected_head}</head><body><h1 class="h" style="color: red;">t</h1></body></html>"#
            )
        );
    }
}

#[test]
fn remove_unused_at_rules_with_keep_style_tags() {
    // Kept `<style>` tags stay as written; `extra_css` at-rules go to a new one without unused rules
    let inliner = CssInliner::options()
        .keep_at_rules(true)
        .keep_style_tags(true)
        .remove_unused_at_rules(true)
        .extra_css(Some(
            "@media print { .h { margin: 0 } .zzz { margin: 1px } }".into(),
        ))
        .build();
    let html = r#"<html><head><style>@media screen { .zzz { color: red } }</style></head><body><h1 class="h">t</h1></body></html>"#;
    assert_eq!(
        inliner.inline(html).unwrap(),
        r#"<html><head><style>@media print { .h { margin: 0 } } </style><style>@media screen { .zzz { color: red } }</style></head><body><h1 class="h">t</h1></body></html>"#
    );
}

#[test]
fn remove_unused_at_rules_keeps_at_rule_split_across_style_tags() {
    let html = r#"<html><head><style>@media print { .zzz { color: red }</style><style>.yyy { color: red } }</style></head><body><h1 class="h">t</h1></body></html>"#;
    let options = || CssInliner::options().remove_inlined_selectors(true);
    assert_eq!(
        options()
            .remove_unused_at_rules(true)
            .build()
            .inline(html)
            .unwrap(),
        options().build().inline(html).unwrap()
    );
}

#[test_case(
    "<table>A<tr><td>B</td></tr></table>",
    r#"A<table><tbody><tr><td style="color: red;">B</td></tr></tbody></table>"#;
    "text inside table"
)]
#[test_case(
    "X<table>A<tr><td>B</td></tr></table>",
    r#"XA<table><tbody><tr><td style="color: red;">B</td></tr></tbody></table>"#;
    "text inside table after text"
)]
#[test_case(
    "<table><td>B</td><p>C</p></table>",
    r#"<p style="margin: 0;">C</p><table><tbody><tr><td style="color: red;">B</td></tr></tbody></table>"#;
    "element inside table"
)]
#[test_case(
    "<b><p>A</b>B</p>",
    r#"<b style="font-weight: 400;"></b><p style="margin: 0;"><b style="font-weight: 400;">A</b>B</p>"#;
    "misnested formatting element"
)]
#[test_case(
    "<template><p>A</p></template>",
    r#"<template><p style="margin: 0;">A</p></template>"#;
    "template"
)]
fn malformed_html(body: &str, expected: &str) {
    let inlined = inline(&html!(
        "td { color: red; } p { margin: 0; } b { font-weight: 400; }",
        body
    ))
    .expect("Inlining failed");
    assert_eq!(inlined, html!(expected));
}

const NESTING_DEPTH: usize = 2_000;

fn nested(inner: &str) -> String {
    format!(
        "{}{inner}{}",
        "<div>".repeat(NESTING_DEPTH),
        "</div>".repeat(NESTING_DEPTH)
    )
}

#[test_case(CssInliner::options(); "default")]
#[test_case(CssInliner::options().resolve_css_variables(true); "resolve css variables")]
#[test_case(CssInliner::options().keep_style_tags(true).remove_inlined_selectors(true).remove_unused_at_rules(true); "remove inlined selectors")]
fn deeply_nested_elements(options: InlineOptions<'_>) {
    let inlined = options
        .build()
        .inline(&html!(
            "div > div p { color: red } :root { --c: red }",
            nested("<p>x</p>")
        ))
        .expect("Inlining failed");
    assert!(inlined.contains(&nested(r#"<p style="color: red;">x</p>"#)));
}

#[test]
fn deeply_nested_fragment() {
    let inlined = CssInliner::options()
        .build()
        .inline_fragment(&nested("<p>x</p>"), "p { color: red }")
        .expect("Inlining failed");
    assert_eq!(inlined, nested(r#"<p style="color: red;">x</p>"#));
}

#[test]
fn svg_prefixed_attributes() {
    let inlined = CssInliner::default()
        .inline_fragment(
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><use xlink:href="#a" xml:lang="en"></use></svg>"##,
            "use { fill: red; }",
        )
        .expect("Inlining failed");
    assert_eq!(
        inlined,
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><use xlink:href="#a" xml:lang="en" style="fill: red;"></use></svg>"##
    );
}

#[test_case(0; "none")]
#[test_case(1; "fewer than nodes")]
fn preallocate_node_capacity(capacity: usize) {
    let inliner = CssInliner::options()
        .preallocate_node_capacity(capacity)
        .build();
    let html = html!("h1 { color: red; }", "<h1>A</h1><p>B</p>");
    assert_eq!(
        inliner.inline(&html).unwrap(),
        html!(r#"<h1 style="color: red;">A</h1><p>B</p>"#)
    );
}

#[test]
fn unparsable_stylesheet_url_with_base_url() {
    let inliner = CssInliner::options()
        .base_url(Some(Url::parse("https://example.com/").unwrap()))
        .build();
    let html = r#"<html><head><link href="http://[::1/a.css" rel="stylesheet"></head><body></body></html>"#;
    assert!(inliner.inline(html).is_err());
}

#[test_case(
    "td{color:red}",
    r#"<table><tr><td {% if wide %}width="100"{% endif %}>x</td></tr></table>"#,
    r#"<table><tbody><tr><td {% if wide %}width="100"{% endif %} style="color: red;">x</td></tr></tbody></table>"#;
    "jinja condition between attributes"
)]
#[test_case(
    ".x{color:red}",
    r#"<p {% if a %}class="x"{% else %}class="y"{% endif %} id="p">x</p>"#,
    r#"<p {% if a %}class="x"{% else %}class="y"{% endif %} id="p">x</p>"#;
    "attributes inside a condition stay as written"
)]
#[test_case(
    "td{color:red}",
    r#"<table><tr><td width={{ w }}px class={{ cls }} {{ attrs }}>x</td></tr></table>"#,
    r#"<table><tbody><tr><td class={{ cls }} width={{ w }}px {{ attrs }} style="color: red;">x</td></tr></tbody></table>"#;
    "unquoted values and bare attributes"
)]
#[test_case(
    "td{color:red}",
    r#"<table><tr><td <%= wide ? 'width="100"' : '' %>>x</td></tr></table>"#,
    r#"<table><tbody><tr><td <%= wide ? 'width="100"' : '' %> style="color: red;">x</td></tr></tbody></table>"#;
    "erb between attributes"
)]
#[test_case(
    "td{color:red}",
    "<table><?php foreach ($rows as $r): ?><tr><td><?= $r->name ?></td></tr><?php endforeach; ?></table>",
    r#"<table><?php foreach ($rows as $r): ?><tbody><tr><td style="color: red;"><?= $r->name ?></td></tr><?php endforeach; ?></tbody></table>"#;
    "php loop around table rows"
)]
#[test_case(
    "p{color:red}",
    "<?php if ($a > 1): ?><p>x</p><?php endif; ?>",
    r#"<?php if ($a > 1): ?><p style="color: red;">x</p><?php endif; ?>"#;
    "php condition with greater than"
)]
#[test_case(
    "td{color:red}",
    r#"<table><tr><td <?php if ($wide): ?>width="100"<?php endif; ?>>x</td></tr></table>"#,
    r#"<table><tbody><tr><td <?php if ($wide): ?>width="100"<?php endif; ?> style="color: red;">x</td></tr></tbody></table>"#;
    "php between attributes"
)]
#[test_case(
    "td{color:red}",
    "<table><tr><td>{!! $html !!} {{-- {{ note }} --}}</td></tr></table>",
    r#"<table><tbody><tr><td style="color: red;">{!! $html !!} {{-- {{ note }} --}}</td></tr></tbody></table>"#;
    "blade raw output and comments"
)]
#[test_case(
    "td{color:red}",
    "<table><#list rows as r><tr><td>${r.name}</td></tr></#list></table>",
    r#"<table><#list rows as r><tbody><tr><td style="color: red;">${r.name}</td></tr></#list></tbody></table>"#;
    "freemarker list around table rows"
)]
#[test_case(
    "td{color:red}",
    "<table>{% for item in items %}<tr><td>{{ item.name }}</td></tr>{% endfor %}</table>",
    r#"<table>{% for item in items %}<tbody><tr><td style="color: red;">{{ item.name }}</td></tr>{% endfor %}</tbody></table>"#;
    "jinja loop around table rows"
)]
#[test_case(
    "td{color:red}",
    "<table>{{#each rows}}<tr><td>{{this}}</td></tr>{{/each}}</table>",
    r#"<table>{{#each rows}}<tbody><tr><td style="color: red;">{{this}}</td></tr>{{/each}}</tbody></table>"#;
    "handlebars each around table rows"
)]
#[test_case(
    "p{color:red}",
    "<% if a<b %><p>x</p><% end %>",
    r#"<% if a<b %><p style="color: red;">x</p><% end %>"#;
    "erb conditional with less than"
)]
#[test_case(
    "p{color:red}",
    "<%- include('header') -%><p><%= a > b && c %></p>",
    r#"<%- include('header') -%><p style="color: red;"><%= a > b && c %></p>"#;
    "ejs tags with operators"
)]
#[test_case(
    "p{color:red}",
    r#"<p>{{#if (gt a 1)}}{{{ html }}}{{/if}} {{ x|default:"a<b" }}</p>"#,
    r#"<p style="color: red;">{{#if (gt a 1)}}{{{ html }}}{{/if}} {{ x|default:"a<b" }}</p>"#;
    "handlebars if and triple braces"
)]
#[test_case(
    "td{color:red}",
    "<table>{# rows <b> & </b> #}<tr><td>1</td></tr></table>",
    r#"<table>{# rows <b> & </b> #}<tbody><tr><td style="color: red;">1</td></tr></tbody></table>"#;
    "jinja comment"
)]
#[test_case(
    "td{color:red}",
    "<table>{{!-- {{#each}} --}}<tr><td>1</td></tr></table>",
    r#"<table>{{!-- {{#each}} --}}<tbody><tr><td style="color: red;">1</td></tr></tbody></table>"#;
    "handlebars comment containing braces"
)]
#[test_case(
    "td{color:red}",
    "<table>{% if a %}{% if b %}<tr><td>1</td></tr>{% endif %}{% endif %}</table>",
    r#"<table>{% if a %}{% if b %}<tbody><tr><td style="color: red;">1</td></tr>{% endif %}{% endif %}</tbody></table>"#;
    "adjacent blocks"
)]
#[test_case(
    "a{color:red}",
    r#"<a href="{{ url }}?a=1&b=2">x</a><a href="<%= url_for(a: 1) %>">y</a>"#,
    r#"<a href="{{ url }}?a=1&b=2" style="color: red;">x</a><a href="<%= url_for(a: 1) %>" style="color: red;">y</a>"#;
    "attribute values"
)]
#[test_case(
    "p{color:red}",
    "<p>{{ name</p>",
    r#"<p style="color: red;">{{ name</p>"#;
    "unterminated"
)]
#[test_case(
    "p{color:red}",
    "<p>{{ a</p><p>{{ b }}</p>",
    r#"<p style="color: red;">{{ a</p><p style="color: red;">{{ b }}</p>"#;
    "unterminated before a closed block"
)]
#[test_case(
    "td:empty{color:red}",
    "<table><tr><td>{{ x }}</td></tr></table>",
    "<table><tbody><tr><td>{{ x }}</td></tr></tbody></table>";
    "template is not empty content"
)]
#[test_case(
    "p{color:red}",
    "<script>if (a<b) { x = '{{ y }}' }</script><textarea>{{ z }}</textarea><p><!-- {{ c }} -->x</p>",
    r#"<script>if (a<b) { x = '{{ y }}' }</script><textarea>{{ z }}</textarea><p style="color: red;"><!-- {{ c }} -->x</p>"#;
    "raw text and comments"
)]
#[test_case(
    ".name{color:red}",
    r#"<table><tbody><tr><td>Hi {{first_name}}</td></tr>
{{#each items}}
<tr><td class="name"><a href="{{url}}?a=1&b=2">{{this.name}}</a></td></tr>
{{/each}}
</tbody></table>"#,
    r#"<table><tbody><tr><td>Hi {{first_name}}</td></tr>
{{#each items}}
<tr><td class="name" style="color: red;"><a href="{{url}}?a=1&b=2">{{this.name}}</a></td></tr>
{{/each}}
</tbody></table>"#;
    "mjml raw loop"
)]
#[test_case(
    "p{color:red}",
    "<p><!--\u{E000}0-->{{ x }}</p><p \u{E000}0>{{ y }}</p>",
    "<p style=\"color: red;\"><!--\u{E000}0-->{{ x }}</p><p \u{E000}0=\"\" style=\"color: red;\">{{ y }}</p>";
    "content that looks like a placeholder"
)]
#[test_case(
    "p{color:red}",
    r#"<p {{ a }} title="&#xE000;0" class="&#57344;0">x</p><p {{ b }} title="&#xe000&#48;">y</p>"#,
    "<p class=\"\u{E000}0\" {{ a }} title=\"\u{E000}0\" style=\"color: red;\">x</p><p {{ b }} title=\"\u{E000}0\" style=\"color: red;\">y</p>";
    "character references that look like a placeholder"
)]
#[test_case(
    "td{color:red}",
    r#"<table><tr><td {{ name }}="x" {{ a }} = 'y' z>1</td></tr></table>"#,
    r#"<table><tbody><tr><td {{ name }}="x" {{ a }} = 'y' z="" style="color: red;">1</td></tr></tbody></table>"#;
    "template code as an attribute name"
)]
#[test_case(
    "td{color:red}",
    r#"<table><tr><td {{ x }}-suffix="y" data-{{ Key }}="z">1</td></tr></table>"#,
    r#"<table><tbody><tr><td {{ x }}-suffix="y" data-{{ Key }}="z" style="color: red;">1</td></tr></tbody></table>"#;
    "template code inside an attribute name"
)]
#[test_case(
    "p{color:red}",
    r#"<p a="x"{{ y }}>1</p><p {{ a }}="x"{{ b }} c>2</p>"#,
    r#"<p a="x"{{ y }} style="color: red;">1</p><p {{ a }}="x"{{ b }} c="" style="color: red;">2</p>"#;
    "template code next to an attribute"
)]
#[test_case(
    "td{color:red}",
    "<table><tr><td style={{ s }}>1</td><th style={{ s }}>2</th></tr></table>",
    r#"<table><tbody><tr><td style="color: red;{{ s }}">1</td><th style={{ s }}>2</th></tr></tbody></table>"#;
    "template code as the style attribute"
)]
#[test_case(
    "td{color:red}",
    r#"<table><tr><td {{ a }} style="color:blue" {{ b }}>1</td><td {% if a %}style="color:blue"{% endif %}>2</td></tr></table>"#,
    r#"<table><tbody><tr><td {{ a }} style="color:blue" {{ b }}>1</td><td {% if a %}style="color:blue"{% endif %}>2</td></tr></tbody></table>"#;
    "style attribute between template code"
)]
#[test_case(
    "text{color:red}",
    "<svg><use xlink:href={{ icon }}></use><text xml:lang={{ l }}>a</text></svg>",
    r#"<svg><use xlink:href={{ icon }}></use><text xml:lang={{ l }} style="color: red;">a</text></svg>"#;
    "template code as a namespaced attribute value"
)]
#[test_case(
    "li{color:red}",
    r#"<ul><li{% if first %} class="first"{% endif %}>a</li></ul>"#,
    r#"<ul><li {% if first %} class="first"{% endif %} style="color: red;">a</li></ul>"#;
    "template code after the tag name"
)]
#[test_case(
    "a{color:red}",
    r#"<a href="{% url "home" %}">x</a><a title='{{ t|default:'a' }}' class="{{ "c" }}">y</a>"#,
    r#"<a href="{% url "home" %}" style="color: red;">x</a><a class="{{ "c" }}" title='{{ t|default:'a' }}' style="color: red;">y</a>"#;
    "quotes inside template code in a quoted value"
)]
#[test_case(
    "td{color:red}",
    "<!--><table>{% for r in rows %}<tr><td>a</td></tr>{% endfor %}</table><!--->x-->",
    r#"<!----><table>{% for r in rows %}<tbody><tr><td style="color: red;">a</td></tr>{% endfor %}</tbody></table><!---->x--&gt;"#;
    "abruptly closed comments"
)]
#[test_case(
    "td{color:red}",
    "<svg><style/><script/></svg><table>{% for r in rows %}<tr><td>a</td></tr>{% endfor %}</table>",
    r#"<svg><script></script></svg><table>{% for r in rows %}<tbody><tr><td style="color: red;">a</td></tr>{% endfor %}</tbody></table>"#;
    "self-closed raw text elements in svg"
)]
#[test_case(
    "p{margin:0}",
    r#"<p style="{{ s|default("x") }}">a</p><p style='{{ s|default('x') }}'>b</p>"#,
    r#"<p style="margin: 0;{{ s|default("x") }}">a</p><p style='margin: 0;{{ s|default('x') }}'>b</p>"#;
    "quoted style attribute with quotes inside template code"
)]
#[test_case(
    "a{color:red}",
    r#"<a href='{% url "home" %}'>x</a><a href="<?= $a && $b ?>">y</a><a title="{{ a }}&amp;{{ b }}" class="{{ c }} x">z</a>"#,
    r#"<a href='{% url "home" %}' style="color: red;">x</a><a href="<?= $a && $b ?>" style="color: red;">y</a><a class="{{ c }} x" title="{{ a }}&amp;{{ b }}" style="color: red;">z</a>"#;
    "quoted values with template code the serializer would escape"
)]
#[test_case(
    "td{color:red}",
    "<![CDATA[x> <table>{% for r in rows %}<tr><td>a</td></tr>{% endfor %}</table>",
    r#"<!--[CDATA[x--> <table>{% for r in rows %}<tbody><tr><td style="color: red;">a</td></tr>{% endfor %}</tbody></table>"#;
    "cdata outside foreign content"
)]
#[test_case(
    "td{color:red}",
    "<!-- a --!> <table>{% for r in rows %}<tr><td>a</td></tr>{% endfor %}</table>",
    r#"<!-- a --> <table>{% for r in rows %}<tbody><tr><td style="color: red;">a</td></tr>{% endfor %}</tbody></table>"#;
    "comment closed with an exclamation mark"
)]
#[test_case(
    "p{color:red}",
    "<svg><foreignObject><textarea>{{ a }}</textarea></foreignObject></svg><math><mi><textarea>{{ b }}</textarea></mi></math><svg><p>x</p><title>{{ c<d }}</title>",
    r#"<svg><foreignObject><textarea>{{ a }}</textarea></foreignObject></svg><math><mi><textarea>{{ b }}</textarea></mi></math><svg></svg><p style="color: red;">x</p><title>{{ c<d }}</title>"#;
    "html inside foreign content"
)]
#[test_case(
    "p{color:red}",
    r#"<p style="{{ s }}">a</p><p style="{% if a %}color:blue{% endif %}">b</p><p style='font-family: "A"; {{ a & b }}'>c</p>"#,
    r#"<p style="color: red;{{ s }}">a</p><p style="color: red;{% if a %}color:blue{% endif %}">b</p><p style='color: red;font-family: "A"; {{ a & b }}'>c</p>"#;
    "quoted style attribute with template code"
)]
#[test_case(
    "p{color:red}",
    r#"<div><svg><path d="M0"/></div><script>var t = "<a {{ x }} b={{ y }}>";</script><svg></p><xmp><p {{ a }}></xmp>"#,
    r#"<div><svg><path d="M0"></path></svg></div><script>var t = "<a {{ x }} b={{ y }}>";</script><svg></svg><p style="color: red;"></p><xmp><p {{ a }}></xmp>"#;
    "elements closed where the scanner does not expect"
)]
#[test_case(
    "b{color:red}",
    r#"<svg><title><b class="{{ a & b }}">x</b></title></svg><svg><mi><iframe>{{ a < b }}</iframe></mi></svg>"#,
    r#"<svg><title><b class="{{ a & b }}" style="color: red;">x</b></title></svg><svg><mi><iframe>{{ a < b }}</iframe></mi></svg>"#;
    "integration points of svg and mathml"
)]
#[test_case(
    "b{color:red}",
    "<svg><foreignObject><![CDATA[ a > <b {{ b }}> ]]></foreignObject></svg>",
    "<svg><foreignObject> a &gt; &lt;b {{ b }}&gt; </foreignObject></svg>";
    "cdata inside an integration point"
)]
#[test_case(
    "p{color:red}",
    "<p>x</p><textarea>{{ a < b }}",
    r#"<p style="color: red;">x</p><textarea>{{ a < b }}&lt;/body&gt;&lt;/html&gt;</textarea>"#;
    "unclosed textarea"
)]
#[test_case(
    "p{color:red}",
    r#"<div><svg></span><textarea><b {% if a %}class="x"{% endif %}>t</b></textarea></svg></div><svg></span><script>{% if a < b %}x{% endif %}</script></svg>"#,
    r#"<div><svg><textarea></textarea></svg><b {% if a %}class="x"{% endif %}>t</b></div><svg><script>{% if a < b %}x{% endif %}</script></svg>"#;
    "stray end tags inside svg"
)]
#[test_case(
    "p{margin:0}",
    "<svg><style>{# c #}p{color:red}</style></svg><p>x</p>",
    r#"<svg></svg><p style="margin: 0;color: red;">x</p>"#;
    "svg style starting with template code"
)]
#[test_case(
    "p{color:red}",
    "<math><svg><desc><script><?php if ($a < 1) { ?>x<?php } ?></script></desc></svg></math>",
    "<math><svg><desc><script><?php if ($a < 1) { ?>x<?php } ?></script></desc></svg></math>";
    "svg inside math"
)]
#[test_case(
    "p{color:red}",
    "<svg><text><![CDATA[{{ a < b }}]]></text></svg><p data-b=\"{{ a\r\nb }}\">x</p>",
    "<svg><text>{{ a < b }}</text></svg><p data-b=\"{{ a\r\nb }}\" style=\"color: red;\">x</p>";
    "cdata and line breaks in template code"
)]
fn template_code(style: &str, body: &str, expected: &str) {
    let html = html!(style, body);
    assert_eq!(templates().build().inline(&html).unwrap(), html!(expected));
}

fn templates() -> InlineOptions<'static> {
    CssInliner::options().template_syntax([
        TemplateSyntax::Handlebars,
        TemplateSyntax::Jinja,
        TemplateSyntax::Erb,
        TemplateSyntax::Php,
        TemplateSyntax::Blade,
        TemplateSyntax::Freemarker,
    ])
}

#[test_case(
    "<html><head><title>{{ subject }} & {{ a<b && c }}</title><style>p{color:{{ brand }}}</style></head><body><p>x</p><textarea>{% if a < b %}{{ a }}1{% endif %}</textarea></body></html>",
    r#"<html><head><title>{{ subject }} &amp; {{ a<b && c }}</title></head><body><p style="color: {{ brand }};">x</p><textarea>{% if a < b %}{{ a }}1{% endif %}</textarea></body></html>"#;
    "title and style"
)]
#[test_case(
    "<html><head></head><body><p>x</p></body>{{ a }}y{{ b }}<p>z</p>{% if a %}<p>w</p>{% endif %}</html>",
    r#"<html><head></head><body><p>x</p>{{ a }}y{{ b }}<p>z</p>{% if a %}<p>w</p>{% endif %}</body></html>"#;
    "after the body"
)]
#[test_case(
    "{{ greeting }} world<p>x</p>",
    "<html><head></head><body>{{ greeting }} world<p>x</p></body></html>";
    "text next to template code before the body"
)]
#[test_case(
    "<table>a {{ x }} b<tr><td>y</td></tr></table>",
    "<html><head></head><body>a  b<table>{{ x }}<tbody><tr><td>y</td></tr></tbody></table></body></html>";
    "text next to template code inside a table"
)]
#[test_case(
    "<table>{% for r in rows %}<tr><td>{{ r }}</td></tr>{% else %}No rows{% endfor %}</table>",
    "<html><head></head><body>No rows<table>{% for r in rows %}<tbody><tr><td>{{ r }}</td></tr>{% else %}{% endfor %}</tbody></table></body></html>";
    "loop with an else branch inside a table"
)]
#[test_case(
    "{{ x }} < b<p>y</p>",
    "<html><head></head><body>{{ x }} &lt; b<p>y</p></body></html>";
    "less-than sign next to template code before the body"
)]
#[test_case(
    "<head></head>{% if x %}<script src=\"t.js\"></script>{% endif %}<p>y</p>",
    "<html><head></head><body>{% if x %}<script src=\"t.js\"></script>{% endif %}<p>y</p></body></html>";
    "head element after the head"
)]
#[test_case(
    "<html><head></head>{% block body %}<body><p>y</p></body>{% endblock %}</html>",
    "<html><head></head>{% block body %}<body><p>y</p>{% endblock %}</body></html>";
    "template code between the head and the body"
)]
#[test_case(
    "<head></head>{{ y }}</head><meta><p>z</p>",
    "<html><head></head><body>{{ y }}<meta><p>z</p></body></html>";
    "head end tag after the head"
)]
#[test_case(
    "<head></head><template>{{ x }}<meta></template>{{ y }}<meta><p>z</p>",
    "<html><head><template>{{ x }}<meta></template></head><body>{{ y }}<meta><p>z</p></body></html>";
    "template after the head"
)]
#[test_case(
    "<table><tr><td></thead><table></table></td>{% for x in y %}</body><tr><td>a</td></tr>{% endfor %}</table>",
    "<html><head></head><body><table><tbody><tr><td><table></table></td>{% for x in y %}</tr><tr><td>a</td></tr>{% endfor %}</tbody></table></body></html>";
    "section end tag inside a cell"
)]
#[test_case(
    "<head></head>{{ a }}<template>{{ b }}</template>",
    "<html><head></head><body>{{ a }}<template>{{ b }}</template></body></html>";
    "template after the head and template code"
)]
#[test_case(
    "<table><caption>c<col><table></table></body>{{ a }}<p>x</p>{{ b }}",
    "<html><head></head><body><table><caption>c</caption><colgroup><col></colgroup></table><table></table>{{ a }}<p>x</p>{{ b }}</body></html>";
    "column inside a caption"
)]
#[test_case(
    "<table><svg></table></body>{{ a }}<p>x</p>{{ b }}",
    "<html><head></head><body><svg></svg><table></table>{{ a }}<p>x</p>{{ b }}</body></html>";
    "table end tag inside svg"
)]
#[test_case(
    "<table><template><caption></template><table></table></body>{{ a }}<p>x</p>",
    "<html><head></head><body><table><template><caption></caption></template></table><table></table>{{ a }}<p>x</p></body></html>";
    "caption inside a template inside a table"
)]
#[test_case(
    "<head><template></head>{{ a }}</template><meta></head>{{ b }}<link rel=x>",
    "<html><head><template>{{ a }}</template><meta></head><body>{{ b }}<link rel=\"x\"></body></html>";
    "head end tag inside a template"
)]
#[test_case(
    "<html><head></head><template>{{ a }}</template><meta name=x>{% if b %}<meta name=y>{% endif %}<body>c</body></html>",
    "<html><head><template>{{ a }}</template><meta name=\"x\"></head><body>{% if b %}<meta name=\"y\">{% endif %}c</body></html>";
    "head elements after a template after the head"
)]
#[test_case(
    "<body><template><thead></body>{{ a }}<p>x</p>{{ b }}",
    "<html><head></head><body><template><thead>{{ a }}{{ b }}</thead><p>x</p></template></body></html>";
    "body end tag inside a template"
)]
#[test_case(
    "<head></head>{% if a %}</template><meta name=m>{% endif %}",
    "<html><head></head><body>{% if a %}<meta name=\"m\">{% endif %}</body></html>";
    "template end tag without a template after the head"
)]
#[test_case(
    "<html><body><p>x</p><svg><template/></svg></body>{% if a %} more{% endif %}",
    "<html><head></head><body><p>x</p><svg><template></template></svg>{% if a %} more{% endif %}</body></html>";
    "template inside svg"
)]
#[test_case(
    "<body></body><template><thead>{{ a }}<p>x</p>{{ b }}",
    "<html><head></head><body><template><thead>{{ a }}{{ b }}</thead><p>x</p></template></body></html>";
    "template after the body"
)]
#[test_case(
    "<html><head></head><template><p>x</p></template>{{ a }}<meta name=m>",
    "<html><head><template><p>x</p></template></head><body>{{ a }}<meta name=\"m\"></body></html>";
    "body elements inside a template after the head"
)]
#[test_case(
    "<table><tr><td>x</tr><table></table></body>{{ a }} t",
    "<html><head></head><body><table><tbody><tr><td>x</td></tr></tbody></table><table></table>{{ a }} t</body></html>";
    "table start tag after a closed row"
)]
#[test_case(
    "<template>{{ a }} x</template>{{ b }} y",
    "<html><head><template>{{ a }} x</template></head><body>{{ b }} y</body></html>";
    "text inside a template before the body"
)]
#[test_case(
    "<table><table></table></body>{{ x }}</html>world",
    "<html><head></head><body><table></table><table></table>{{ x }}world</body></html>";
    "table start tag inside a table"
)]
#[test_case(
    "<table>{% for r in rows %} {% if r %}<tr><td>{{ r }} kg</td></tr>{% endif %} {% endfor %}</table>",
    "<html><head></head><body><table>{% for r in rows %} {% if r %}<tbody><tr><td>{{ r }} kg</td></tr>{% endif %} {% endfor %}</tbody></table></body></html>";
    "template code next to template code inside a table"
)]
#[test_case(
    "<html><body><p>x</p></body></html>y {{ a }}",
    "<html><head></head><body><p>x</p>y {{ a }}</body></html>";
    "text before template code at the end"
)]
#[test_case(
    "<html><body><p>x</p></body></html>{{ a }}\n{{ b }}",
    "<html><head></head><body><p>x</p></body></html>{{ a }}\n{{ b }}";
    "whitespace between template code at the end"
)]
#[test_case(
    "<html><body><table>{% for r in rows %}<tr><td>a</td></tr></body></html>{% endfor %}</table>",
    "<html><head></head><body><table>{% for r in rows %}<tbody><tr><td>a</td></tr>{% endfor %}</tbody></table></body></html>";
    "end of the body inside a table"
)]
#[test_case(
    "<html><head>{% block head %}<style>p{color:red}</style>{% endblock %}</head><body><p>x</p></body></html>",
    r#"<html><head>{% block head %}{% endblock %}</head><body><p style="color: red;">x</p></body></html>"#;
    "block in head"
)]
#[test_case(
    "{% extends 'base.html' %}<html><head></head><body><p>x</p></body></html>{% block footer %}",
    "{% extends 'base.html' %}<html><head></head><body><p>x</p></body></html>{% block footer %}";
    "outside html"
)]
#[test_case(
    "<html><body><p>x</p><title>{{ a }}",
    "<html><head></head><body><p>x</p><title>{{ a }}</title></body></html>";
    "unclosed title at the end"
)]
#[test_case(
    "<html><body><table><caption>c</caption>{% for x in xs %}<tr><td>1</td></tr>{% endfor %}<tfoot><tr><td>{{ a }}</td></tr></tfoot></table></body></html>",
    "<html><head></head><body><table><caption>c</caption>{% for x in xs %}<tbody><tr><td>1</td></tr>{% endfor %}</tbody><tfoot><tr><td>{{ a }}</td></tr></tfoot></table></body></html>";
    "table caption and footer"
)]
#[test_case(
    "<html><body><table><template><template><tr><td>{{ a }}</td></tr></template></template></table></body></html>",
    "<html><head></head><body><table><template><template><tr><td>{{ a }}</td></tr></template></template></table></body></html>";
    "nested templates in a table"
)]
#[test_case(
    "{{ a }} {{ b }}x<p>y</p>",
    "<html><head></head><body>{{ a }} {{ b }}x<p>y</p></body></html>";
    "template code before text"
)]
#[test_case(
    "{{ a }} {{ b }}",
    "{{ a }} {{ b }}<html><head></head><body></body></html>";
    "only template code"
)]
#[test_case(
    "{{ a }} {{ b }} <p>x</p>",
    "{{ a }} {{ b }}<html><head></head><body><p>x</p></body></html>";
    "template code before an element"
)]
#[test_case(
    "<html><head></head>{{ a }}<meta {{ b }}><body><p>x</p></body></html>",
    "<html><head></head><body>{{ a }}<meta {{ b }}><p>x</p></body></html>";
    "head element with template code after the head"
)]
#[test_case(
    "<html><body><p>{% a</p><p>{% b</p><p>{{ c }}</p></body></html>",
    "<html><head></head><body><p>{% a</p><p>{% b</p><p>{{ c }}</p></body></html>";
    "unclosed template code"
)]
#[test_case(
    "<html><body><!-- a -- b --><p>{{ x }}</p></body></html>",
    "<html><head></head><body><!-- a -- b --><p>{{ x }}</p></body></html>";
    "comment with dashes"
)]
#[test_case(
    r#"<?xml version="1.0"?><html><body><p>{{ x }}</p></body></html>"#,
    r#"<!--?xml version="1.0"?--><html><head></head><body><p>{{ x }}</p></body></html>"#;
    "processing instruction"
)]
#[test_case(
    "<html><body><p>a</>{{ x }}</ p>b</p><p>{{ y }}</",
    "<html><head></head><body><p>a{{ x }}<!-- p-->b</p><p>{{ y }}&lt;/</p></body></html>";
    "malformed end tags"
)]
#[test_case(
    "<html><body><plaintext>{{ x }}",
    "<html><head></head><body><plaintext>{{ x }}</plaintext></body></html>";
    "plaintext"
)]
#[test_case(
    r#"<html><body><p a="{{ x }}"b="y">z</p><p a=>{{ x }}</p a="{{ y }}"><p title="{ a $b">z</p></body></html>"#,
    r#"<html><head></head><body><p a="{{ x }}" b="y">z</p><p a="">{{ x }}</p><p title="{ a $b">z</p></body></html>"#;
    "unusual attributes"
)]
#[test_case(
    r#"<html><body><svg xmlns:xlink="http://www.w3.org/1999/xlink" xmlns="http://www.w3.org/2000/svg"><a xlink:href="{{ u }}" xml:lang="en">t</a></svg></body></html>"#,
    r#"<html><head></head><body><svg xmlns:xlink="http://www.w3.org/1999/xlink" xmlns="http://www.w3.org/2000/svg"><a xlink:href="{{ u }}" xml:lang="en">t</a></svg></body></html>"#;
    "namespaced attributes"
)]
#[test_case(
    "<html><body><svg><foreignObject><p><![CDATA[a {{ x }} b]]></p><p><![CDATA[><a title={{ x }} {{ y }}>t</a>]]></p></foreignObject></svg></body></html>",
    r#"<html><head></head><body><svg><foreignObject><p><!--[CDATA[a {{ x }} b]]--></p><p><!--[CDATA[--><a title="{{ x }}" {{ y }}="">t</a>]]&gt;</p></foreignObject></svg></body></html>"#;
    "cdata inside foreignobject"
)]
#[test_case(
    "<html><body><svg><style><!--c-->{{ x }}</style></svg></body></html>",
    "<html><head></head><body><svg></svg></body></html>";
    "svg style starting with a comment"
)]
#[test_case(
    "<html><body><svg><style>{{ x }}<!--c--></style></svg></body></html>",
    "<html><head></head><body><svg></svg></body></html>";
    "svg style with template code and a comment"
)]
fn template_code_document(html: &str, expected: &str) {
    assert_eq!(templates().build().inline(html).unwrap(), expected);
}

#[test]
fn template_code_fragment() {
    let inlined = templates()
        .build()
        .inline_fragment(
            "<table>{% for x in xs %}<tr><td>{{ x }}</td></tr>{% endfor %}</table>",
            "td{color:red}",
        )
        .unwrap();
    assert_eq!(
        inlined,
        r#"<table>{% for x in xs %}<tbody><tr><td style="color: red;">{{ x }}</td></tr>{% endfor %}</tbody></table>"#
    );
}

#[test_case(
    false,
    r#"<table><tr><td {% if wide %}width="100"{% endif %}>1</td><td>2</td></tr></table>"#,
    r#"<table><tbody><tr><td {% if wide %}width="100"{% endif %} style="width: 50px;">1</td><td width="50" style="width: 50px;">2</td></tr></tbody></table>"#;
    "width between template code"
)]
#[test_case(
    false,
    r#"<table><tr><td style="height:20px" {% if tall %}height="9"{% endif %}>1</td></tr></table>"#,
    r#"<table><tbody><tr><td width="50" style="width: 50px;height: 20px" {% if tall %}height="9"{% endif %}>1</td></tr></tbody></table>"#;
    "height between template code"
)]
#[test_case(
    false,
    r#"<table><tr><td style="width:{{ w }}px">1</td><td style="width:100px;{{ s }}">2</td></tr></table>"#,
    r#"<table><tbody><tr><td style="width: 50px;width:{{ w }}px">1</td><td width="100" style="width: 50px;width:100px;{{ s }}">2</td></tr></tbody></table>"#;
    "width in a style attribute with template code"
)]
#[test_case(
    true,
    "<table><tr><td style={{ s }}>1</td></tr></table>",
    r#"<table><tbody><tr><td width="50" style="width:50px;{{ s }}">1</td></tr></tbody></table>"#;
    "minified style with template code"
)]
fn template_code_dimension_attributes(minify_css: bool, body: &str, expected: &str) {
    let html = html!("td{width:50px}", body);
    let inlined = templates()
        .css_to_attributes(true)
        .minify_css(minify_css)
        .build()
        .inline(&html)
        .unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test_case(
    r##"<table><tr><td {% if dark %}bgcolor="#000000"{% endif %}>1</td></tr></table>"##,
    r##"<table><tbody><tr><td align="center" valign="top" {% if dark %}bgcolor="#000000"{% endif %} style="background-color: #ffffff;vertical-align: top;text-align: center;">1</td></tr></tbody></table>"##;
    "background color between template code"
)]
#[test_case(
    r#"<table><tr><td {% if left %}align="left"{% endif %}>1</td></tr></table>"#,
    r##"<table><tbody><tr><td bgcolor="#ffffff" valign="top" {% if left %}align="left"{% endif %} style="background-color: #ffffff;vertical-align: top;text-align: center;">1</td></tr></tbody></table>"##;
    "alignment between template code"
)]
fn template_code_converted_attributes(body: &str, expected: &str) {
    let html = html!(
        "td{background-color:#ffffff;vertical-align:top;text-align:center}",
        body
    );
    let inlined = templates()
        .css_to_attributes(true)
        .build()
        .inline(&html)
        .unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test]
fn template_code_with_every_private_use_character() {
    let text: String = ('\u{E000}'..='\u{F8FF}').collect();
    let html = html!("p{color:red}", &format!("<p>{text}{{{{ x }}}}</p>"));
    assert_eq!(
        templates().build().inline(&html).unwrap(),
        CssInliner::options().build().inline(&html).unwrap()
    );
}

#[test_case(
    "<div class=a style={{ s }}>A</div>",
    ".a { background: url(a.png) }",
    r#"<div class="a" style="background: url(https://example.com/mail/a.png);{{ s }}">A</div>"#;
    "unquoted"
)]
#[test_case(
    "<div class=a style='{{ s }}'>A</div>",
    ".a { font-family: 'A'; background: url(a.png) }",
    "<div class=\"a\" style='font-family: &#39;A&#39;;background: url(https://example.com/mail/a.png);{{ s }}'>A</div>";
    "single quoted"
)]
#[test_case(
    r#"<div class=a style="{{ s }}">A</div>"#,
    ".a {}",
    r#"<div class="a" style="{{ s }}">A</div>"#;
    "no inlined declarations"
)]
fn template_code_style_with_rewritten_urls(fragment: &str, css: &str, expected: &str) {
    let inlined = templates()
        .rewrite_urls_against(Url::parse("https://example.com/mail/").expect("Invalid URL"))
        .build()
        .inline_fragment(fragment, css)
        .unwrap();
    assert_eq!(inlined, expected);
}

#[test]
fn template_code_urls_with_rewritten_urls() {
    let inlined = templates()
        .rewrite_urls_against(Url::parse("https://example.com/mail/").expect("Invalid URL"))
        .build()
        .inline_fragment(
            r#"<a href="x/<?= $a ?>">A</a><a href="/u?id={!! $id !!}">B</a><img srcset="img/<?= $a ?>.png 1x"><svg><image xlink:href="img/<?= $a ?>.png"></image></svg><a href="a.png">C</a>"#,
            "",
        )
        .unwrap();
    assert_eq!(
        inlined,
        r#"<a href="x/<?= $a ?>">A</a><a href="/u?id={!! $id !!}">B</a><img srcset="img/<?= $a ?>.png 1x"><svg><image xlink:href="img/<?= $a ?>.png"></image></svg><a href="https://example.com/mail/a.png">C</a>"#
    );
}

#[test_case(
    true,
    r#"<svg><style>.a{color:red} {{ x }} .b{color:blue}</style></svg><p class="a">x</p>"#,
    r#"<svg><style>.a{color:red} {{ x }} .b{color:blue}</style></svg><p class="a" style="color: red;">x</p>"#;
    "svg style with template code"
)]
#[test_case(
    true,
    "<svg><style>circle{fill:red}<!-- c -->rect{fill:blue}</style><circle/></svg>",
    r#"<svg><style><!-- c -->rect{fill:blue}</style><circle style="fill: red;"></circle></svg>"#;
    "svg style with a comment"
)]
#[test_case(
    false,
    "<svg width=24/><style>{% if a < b %}x{% endif %}</style></svg>",
    r#"<svg width="24/"><style>{% if a < b %}x{% endif %}</style></svg>"#;
    "unquoted value ending with a slash"
)]
fn template_code_kept_style_tags(remove_inlined_selectors: bool, body: &str, expected: &str) {
    let inlined = templates()
        .keep_style_tags(true)
        .remove_inlined_selectors(remove_inlined_selectors)
        .build()
        .inline(&html!(body))
        .unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test_case(KeepUninlinedCss::All, "<style>{{ css }}</style>", "<p>x</p>"; "template code only")]
#[test_case(KeepUninlinedCss::All, "<style>a:hover{color:blue}{{ css }}</style>", "<p>x</p>"; "template code after a kept rule")]
#[test_case(KeepUninlinedCss::AtRules, "<style>@media print{p{color:red}}{{ css }}</style>", "<p>x</p>"; "template code after a kept at-rule")]
#[test_case(KeepUninlinedCss::UsedAtRules, "<style>{% if dark %}p{color:red}{% endif %}</style>", r#"<p style="color: red;">x</p>"#; "template code around inlined rules")]
#[test_case(KeepUninlinedCss::Used, "<style><% if dark %>p{color:red}<% end %></style>", "<p>x</p>"; "template code in a selector")]
#[test_case(KeepUninlinedCss::AtRules, "<svg><style>.a{color:red}{{ x }}</style></svg>", "<p>x</p>"; "svg style")]
fn keep_uninlined_css_keeps_style_tags_with_template_code_as_written(
    kept: KeepUninlinedCss,
    style: &str,
    body: &str,
) {
    let inlined = templates()
        .keep_uninlined_css(kept)
        .build()
        .inline(&format!(
            "<html><head></head><body>{style}<p>x</p></body></html>"
        ))
        .unwrap();
    assert_eq!(
        inlined,
        format!("<html><head></head><body>{style}{body}</body></html>")
    );
}

#[test_case(templates(), KeepUninlinedCss::All, "p{color:{{ brand }}}", r#"<p style="color: {{ brand }};">x</p>"#; "template code in an inlined value")]
#[test_case(CssInliner::options(), KeepUninlinedCss::All, "{{ css }}", "<p>x</p>"; "without template syntax")]
#[test_case(templates(), KeepUninlinedCss::None, "{{ css }}", "<p>x</p>"; "none")]
#[test_case(CssInliner::options().template_syntax([TemplateSyntax::custom("{", "}")]), KeepUninlinedCss::All, "p{color:red}", r#"<p style="color: red;">x</p>"#; "delimiters around declarations")]
fn keep_uninlined_css_removes_style_tags_with_template_code_inlined_or_unlisted(
    options: InlineOptions<'static>,
    kept: KeepUninlinedCss,
    css: &str,
    body: &str,
) {
    let inlined = options
        .keep_uninlined_css(kept)
        .build()
        .inline(&format!(
            "<html><head><style>{css}</style></head><body><p>x</p></body></html>"
        ))
        .unwrap();
    assert_eq!(
        inlined,
        format!("<html><head></head><body>{body}</body></html>")
    );
}

#[test_case(
    KeepUninlinedCss::All,
    "circle{fill:red}<!-- c -->rect{fill:blue}",
    r#"<style><!-- c -->rect{fill:blue}</style><circle style="fill: red;"></circle>"#;
    "rule after the comment"
)]
#[test_case(
    KeepUninlinedCss::AtRules,
    "circle{fill:red}<!-- c -->@media print{rect{fill:blue}}",
    r#"<style><!-- c -->@media print{rect{fill:blue}}</style><circle style="fill: red;"></circle>"#;
    "at-rule after the comment"
)]
#[test_case(
    KeepUninlinedCss::All,
    "circle:hover{fill:red}<!-- c -->rect{fill:blue}",
    "<style>circle:hover { fill: red; }<!-- c -->rect{fill:blue}</style><circle></circle>";
    "kept rule before the comment"
)]
#[test_case(
    KeepUninlinedCss::AtRules,
    "<!-- c -->@media print{rect{fill:blue}}",
    "<style><!-- c -->@media print{rect{fill:blue}}</style><circle></circle>";
    "comment first"
)]
#[test_case(
    KeepUninlinedCss::All,
    "circle{fill:red}<!-- c --> ",
    r#"<circle style="fill: red;"></circle>"#;
    "nothing after the comment"
)]
#[test_case(KeepUninlinedCss::All, "<!-- c -->", "<circle></circle>"; "comment only")]
fn keep_uninlined_css_keeps_svg_style_content_after_a_comment(
    kept: KeepUninlinedCss,
    css: &str,
    expected: &str,
) {
    let inlined = CssInliner::options()
        .keep_uninlined_css(kept)
        .build()
        .inline_fragment(&format!("<svg><style>{css}</style><circle/></svg>"), "")
        .unwrap();
    assert_eq!(inlined, format!("<svg>{expected}</svg>"));
}

#[test]
fn template_code_is_parsed_as_html_by_default() {
    let html = html!(
        "td{color:red}",
        "<table>{% for x in xs %}<tr><td>{{ x }}</td></tr>{% endfor %}</table>"
    );
    assert_eq!(
        inline(&html).unwrap(),
        html!(
            r#"{% for x in xs %}{% endfor %}<table><tbody><tr><td style="color: red;">{{ x }}</td></tr></tbody></table>"#
        )
    );
}

#[test_case(
    vec![TemplateSyntax::custom("{", "}")],
    "<table>{foreach $rows as $r}<tr><td>{$r.name}</td></tr>{/foreach}</table>",
    r#"<table>{foreach $rows as $r}<tbody><tr><td style="color: red;">{$r.name}</td></tr>{/foreach}</tbody></table>"#;
    "smarty"
)]
#[test_case(
    vec![TemplateSyntax::custom("", "}")],
    "<table>{foreach}<tr><td>1</td></tr></table>",
    r#"{foreach}<table><tbody><tr><td style="color: red;">1</td></tr></tbody></table>"#;
    "empty delimiter matches nothing"
)]
#[test_case(
    vec![TemplateSyntax::Erb],
    "<table><% rows.each do |r| %><tr><td><%= r.name %></td></tr><% end %></table>",
    r#"<table><% rows.each do |r| %><tbody><tr><td style="color: red;"><%= r.name %></td></tr><% end %></tbody></table>"#;
    "erb"
)]
#[test_case(
    vec![TemplateSyntax::Jinja, TemplateSyntax::Freemarker, TemplateSyntax::custom("[[", "]]")],
    "<table>[[ each ]]<tr><td>{{ a }} ${b}</td></tr>[[ end ]]</table>",
    r#"<table>[[ each ]]<tbody><tr><td style="color: red;">{{ a }} ${b}</td></tr>[[ end ]]</tbody></table>"#;
    "several syntaxes"
)]
fn listed_template_syntax(syntax: Vec<TemplateSyntax>, body: &str, expected: &str) {
    let inlined = CssInliner::options()
        .template_syntax(syntax)
        .build()
        .inline(&html!("td{color:red}", body))
        .unwrap();
    assert_eq!(inlined, html!(expected));
}

#[test]
fn only_listed_template_syntax_is_kept() {
    let inlined = CssInliner::options()
        .template_syntax([TemplateSyntax::Jinja])
        .build()
        .inline(&html!(
            "p{color:red}",
            "<p>{% if a %}<% if a<b %>{% endif %}</p>"
        ))
        .unwrap();
    assert_eq!(
        inlined,
        html!(r#"<p style="color: red;">{% if a %}&lt;% if a<b %="">{% endif %}</b></p>"#)
    );
}

#[test_case("handlebars", Ok(TemplateSyntax::Handlebars))]
#[test_case("jinja", Ok(TemplateSyntax::Jinja))]
#[test_case("erb", Ok(TemplateSyntax::Erb))]
#[test_case("php", Ok(TemplateSyntax::Php))]
#[test_case("blade", Ok(TemplateSyntax::Blade))]
#[test_case("freemarker", Ok(TemplateSyntax::Freemarker))]
#[test_case("django", Err("unknown template syntax `django`, expected one of: handlebars, jinja, erb, php, blade, freemarker".to_string()))]
fn template_syntax_from_name(name: &str, expected: Result<TemplateSyntax, String>) {
    assert_eq!(
        name.parse::<TemplateSyntax>()
            .map_err(|error| error.to_string()),
        expected
    );
}

const STYLE_DOCUMENT: &str = r#"<html><head><style>h1 { color: blue; } h1:hover { color: red; } @media (max-width: 600px) { h1 { color: green; } }</style></head><body><h1>a</h1></body></html>"#;
const MARKED_STYLES_DOCUMENT: &str = r#"<html><head><style data-css-inline="keep">h1 { color: blue; }</style><style data-css-inline="ignore">h1 { color: red; }</style><style>h1:hover { color: green; }</style></head><body><h1>a</h1></body></html>"#;
const MEDIA_ATTRIBUTE_DOCUMENT: &str = r#"<html><head><style media="print">h1 { color: red; }</style><style>h1 { margin: 0; }</style></head><body><h1>a</h1></body></html>"#;
const OTHER_MEDIA_LINK_DOCUMENT: &str = r#"<html><head><link rel="stylesheet" media="print" href="print.css"><style>h1 { margin: 0; }</style></head><body><h1>a</h1></body></html>"#;
const LINK_DOCUMENT: &str = r#"<html><head><link rel="stylesheet" href="linked.css"><style>h1 { margin: 0; } h1:hover { color: red; }</style></head><body><h1>a</h1></body></html>"#;

struct LinkedStylesheet;

impl StylesheetResolver for LinkedStylesheet {
    fn retrieve(&self, _: &str) -> css_inline::Result<String> {
        Ok(
            "h1 { color: blue; } h1:hover { color: green; } @media print { h1 { color: black; } }"
                .to_string(),
        )
    }
}

fn with_linked_stylesheet(options: InlineOptions<'_>) -> InlineOptions<'_> {
    options
        .resolver(Arc::new(LinkedStylesheet))
        .extra_css("p:hover { color: gray; } @media print { p { color: black; } }")
}

#[allow(deprecated)]
fn style_tags_with_deprecated_options(handling: TagHandling) -> InlineOptions<'static> {
    let options = CssInliner::options();
    match handling {
        TagHandling::Keep => options.inline_style_tags(false).keep_style_tags(true),
        TagHandling::Remove => options.inline_style_tags(false),
        TagHandling::Inline => options,
        _ => unreachable!(),
    }
}

#[allow(deprecated)]
fn link_tags_with_deprecated_options(handling: TagHandling) -> InlineOptions<'static> {
    let options = CssInliner::options();
    match handling {
        TagHandling::Keep => options.load_remote_stylesheets(false).keep_link_tags(true),
        TagHandling::Remove => options.load_remote_stylesheets(false),
        TagHandling::Inline => options,
        _ => unreachable!(),
    }
}

#[test_matrix(
    [TagHandling::Keep, TagHandling::Remove, TagHandling::Inline],
    [STYLE_DOCUMENT, MARKED_STYLES_DOCUMENT, MEDIA_ATTRIBUTE_DOCUMENT, LINK_DOCUMENT]
)]
fn style_tags_match_deprecated_options(handling: TagHandling, html: &str) {
    let expected = with_linked_stylesheet(style_tags_with_deprecated_options(handling))
        .build()
        .inline(html)
        .unwrap();
    let inlined = with_linked_stylesheet(CssInliner::options().style_tags(handling))
        .build()
        .inline(html)
        .unwrap();
    assert_eq!(inlined, expected);
}

#[test_matrix(
    [TagHandling::Keep, TagHandling::Remove, TagHandling::Inline],
    [STYLE_DOCUMENT, MEDIA_ATTRIBUTE_DOCUMENT, LINK_DOCUMENT, OTHER_MEDIA_LINK_DOCUMENT]
)]
fn link_tags_match_deprecated_options(handling: TagHandling, html: &str) {
    let expected = with_linked_stylesheet(link_tags_with_deprecated_options(handling))
        .build()
        .inline(html)
        .unwrap();
    let inlined = with_linked_stylesheet(CssInliner::options().link_tags(handling))
        .build()
        .inline(html)
        .unwrap();
    assert_eq!(inlined, expected);
}

const RESOLUTION_DOCUMENT: &str = r#"<html><head><link rel="stylesheet" href="linked.css"><style>h1 { margin: 0; } h1:hover { color: red; } .banner { margin: 0; } @media (max-width: 600px) { h1 { font-size: 10px; } .banner { display: none; } }</style></head><body><h1>a</h1><p>b</p></body></html>"#;
const UNRESOLVED_LINK_TAGS: &str = "`keep_link_tags=true` without `load_remote_stylesheets=false` needs `link_tags`: \"inline\" loads the stylesheet and removes the `<link>`, \"keep\" keeps the `<link>` without loading it";

fn inline_resolution_document(options: InlineOptions<'_>) -> Result<String, String> {
    options
        .resolver(Arc::new(LinkedStylesheet))
        .extra_css("p { padding: 0; } p:hover { color: gray; } .promo { margin: 0; } @media (max-width: 600px) { p { font-size: 10px; } .sidebar { display: none; } } @font-face { font-family: X; }")
        .build()
        .inline(RESOLUTION_DOCUMENT)
        .map_err(|error| error.to_string())
}

#[test_case(CssInliner::options().inline_style_tags(true).style_tags(TagHandling::Keep), Err("`inline_style_tags=true` conflicts with `style_tags=\"keep\"`; remove `inline_style_tags`"); "inline_style_tags true with style_tags keep")]
#[test_case(CssInliner::options().inline_style_tags(true).style_tags(TagHandling::Remove), Err("`inline_style_tags=true` conflicts with `style_tags=\"remove\"`; remove `inline_style_tags`"); "inline_style_tags true with style_tags remove")]
#[test_case(CssInliner::options().inline_style_tags(true).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "inline_style_tags true with style_tags inline")]
#[test_case(CssInliner::options().inline_style_tags(false).style_tags(TagHandling::Keep), Ok((TagHandling::Keep, TagHandling::Inline, KeepUninlinedCss::None)); "inline_style_tags false with style_tags keep")]
#[test_case(CssInliner::options().inline_style_tags(false).style_tags(TagHandling::Remove), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::None)); "inline_style_tags false with style_tags remove")]
#[test_case(CssInliner::options().inline_style_tags(false).style_tags(TagHandling::Inline), Err("`inline_style_tags=false` conflicts with `style_tags=\"inline\"`; remove `inline_style_tags`"); "inline_style_tags false with style_tags inline")]
#[test_case(CssInliner::options().keep_style_tags(true).style_tags(TagHandling::Keep), Ok((TagHandling::Keep, TagHandling::Inline, KeepUninlinedCss::All)); "keep_style_tags true with style_tags keep")]
#[test_case(CssInliner::options().keep_style_tags(true).style_tags(TagHandling::Remove), Err("`keep_style_tags=true` conflicts with `style_tags=\"remove\"`; remove `keep_style_tags`"); "keep_style_tags true with style_tags remove")]
#[test_case(CssInliner::options().keep_style_tags(true).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "keep_style_tags true with style_tags inline")]
#[test_case(CssInliner::options().keep_style_tags(true).keep_uninlined_css(KeepUninlinedCss::None), Err("`keep_style_tags=true` conflicts with `keep_uninlined_css=\"none\"`; remove `keep_style_tags`"); "keep_style_tags true with keep_uninlined_css none")]
#[test_case(CssInliner::options().keep_style_tags(true).keep_uninlined_css(KeepUninlinedCss::AtRules), Err("`keep_style_tags=true` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `keep_style_tags`"); "keep_style_tags true with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().keep_style_tags(true).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Err("`keep_style_tags=true` conflicts with `keep_uninlined_css=\"used_at_rules\"`; remove `keep_style_tags`"); "keep_style_tags true with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().keep_style_tags(true).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "keep_style_tags true with keep_uninlined_css all")]
#[test_case(CssInliner::options().keep_style_tags(true).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "keep_style_tags true with keep_uninlined_css used")]
#[test_case(CssInliner::options().keep_style_tags(false).style_tags(TagHandling::Keep), Err("`keep_style_tags=false` conflicts with `style_tags=\"keep\"`; remove `keep_style_tags`"); "keep_style_tags false with style_tags keep")]
#[test_case(CssInliner::options().keep_style_tags(false).style_tags(TagHandling::Remove), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::None)); "keep_style_tags false with style_tags remove")]
#[test_case(CssInliner::options().keep_style_tags(false).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "keep_style_tags false with style_tags inline")]
#[test_case(CssInliner::options().keep_style_tags(false).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "keep_style_tags false with keep_uninlined_css none")]
#[test_case(CssInliner::options().keep_style_tags(false).keep_uninlined_css(KeepUninlinedCss::AtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::AtRules)); "keep_style_tags false with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().keep_style_tags(false).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::UsedAtRules)); "keep_style_tags false with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().keep_style_tags(false).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "keep_style_tags false with keep_uninlined_css all")]
#[test_case(CssInliner::options().keep_style_tags(false).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "keep_style_tags false with keep_uninlined_css used")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).style_tags(TagHandling::Keep), Err("`remove_inlined_selectors=true` conflicts with `style_tags=\"keep\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors true with style_tags keep")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).style_tags(TagHandling::Remove), Err("`remove_inlined_selectors=true` conflicts with `style_tags=\"remove\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors true with style_tags remove")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "remove_inlined_selectors true with style_tags inline")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).keep_uninlined_css(KeepUninlinedCss::None), Err("`remove_inlined_selectors=true` conflicts with `keep_uninlined_css=\"none\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors true with keep_uninlined_css none")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).keep_uninlined_css(KeepUninlinedCss::AtRules), Err("`remove_inlined_selectors=true` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors true with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Err("`remove_inlined_selectors=true` conflicts with `keep_uninlined_css=\"used_at_rules\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors true with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "remove_inlined_selectors true with keep_uninlined_css all")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "remove_inlined_selectors true with keep_uninlined_css used")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).style_tags(TagHandling::Keep), Ok((TagHandling::Keep, TagHandling::Inline, KeepUninlinedCss::None)); "remove_inlined_selectors false with style_tags keep")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).style_tags(TagHandling::Remove), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::None)); "remove_inlined_selectors false with style_tags remove")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "remove_inlined_selectors false with style_tags inline")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "remove_inlined_selectors false with keep_uninlined_css none")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::AtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::AtRules)); "remove_inlined_selectors false with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::UsedAtRules)); "remove_inlined_selectors false with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::All), Err("`remove_inlined_selectors=false` conflicts with `keep_uninlined_css=\"all\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors false with keep_uninlined_css all")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::Used), Err("`remove_inlined_selectors=false` conflicts with `keep_uninlined_css=\"used\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors false with keep_uninlined_css used")]
#[test_case(CssInliner::options().keep_at_rules(true).keep_uninlined_css(KeepUninlinedCss::None), Err("`keep_at_rules=true` conflicts with `keep_uninlined_css=\"none\"`; remove `keep_at_rules`"); "keep_at_rules true with keep_uninlined_css none")]
#[test_case(CssInliner::options().keep_at_rules(true).keep_uninlined_css(KeepUninlinedCss::AtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::AtRules)); "keep_at_rules true with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().keep_at_rules(true).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::UsedAtRules)); "keep_at_rules true with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().keep_at_rules(true).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "keep_at_rules true with keep_uninlined_css all")]
#[test_case(CssInliner::options().keep_at_rules(true).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "keep_at_rules true with keep_uninlined_css used")]
#[test_case(CssInliner::options().keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "keep_at_rules false with keep_uninlined_css none")]
#[test_case(CssInliner::options().keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::AtRules), Err("`keep_at_rules=false` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `keep_at_rules`"); "keep_at_rules false with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Err("`keep_at_rules=false` conflicts with `keep_uninlined_css=\"used_at_rules\"`; remove `keep_at_rules`"); "keep_at_rules false with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::All), Err("`keep_at_rules=false` conflicts with `keep_uninlined_css=\"all\"`; remove `keep_at_rules`"); "keep_at_rules false with keep_uninlined_css all")]
#[test_case(CssInliner::options().keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::Used), Err("`keep_at_rules=false` conflicts with `keep_uninlined_css=\"used\"`; remove `keep_at_rules`"); "keep_at_rules false with keep_uninlined_css used")]
#[test_case(CssInliner::options().load_remote_stylesheets(true).link_tags(TagHandling::Keep), Err("`load_remote_stylesheets=true` conflicts with `link_tags=\"keep\"`; remove `load_remote_stylesheets`"); "load_remote_stylesheets true with link_tags keep")]
#[test_case(CssInliner::options().load_remote_stylesheets(true).link_tags(TagHandling::Remove), Err("`load_remote_stylesheets=true` conflicts with `link_tags=\"remove\"`; remove `load_remote_stylesheets`"); "load_remote_stylesheets true with link_tags remove")]
#[test_case(CssInliner::options().load_remote_stylesheets(true).link_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "load_remote_stylesheets true with link_tags inline")]
#[test_case(CssInliner::options().load_remote_stylesheets(false).link_tags(TagHandling::Keep), Ok((TagHandling::Inline, TagHandling::Keep, KeepUninlinedCss::None)); "load_remote_stylesheets false with link_tags keep")]
#[test_case(CssInliner::options().load_remote_stylesheets(false).link_tags(TagHandling::Remove), Ok((TagHandling::Inline, TagHandling::Remove, KeepUninlinedCss::None)); "load_remote_stylesheets false with link_tags remove")]
#[test_case(CssInliner::options().load_remote_stylesheets(false).link_tags(TagHandling::Inline), Err("`load_remote_stylesheets=false` conflicts with `link_tags=\"inline\"`; remove `load_remote_stylesheets`"); "load_remote_stylesheets false with link_tags inline")]
#[test_case(CssInliner::options().keep_link_tags(true).link_tags(TagHandling::Keep), Ok((TagHandling::Inline, TagHandling::Keep, KeepUninlinedCss::None)); "keep_link_tags true with link_tags keep")]
#[test_case(CssInliner::options().keep_link_tags(true).link_tags(TagHandling::Remove), Err("`keep_link_tags=true` conflicts with `link_tags=\"remove\"`; remove `keep_link_tags`"); "keep_link_tags true with link_tags remove")]
#[test_case(CssInliner::options().keep_link_tags(true).link_tags(TagHandling::Inline), Err("`keep_link_tags=true` conflicts with `link_tags=\"inline\"`; remove `keep_link_tags`"); "keep_link_tags true with link_tags inline")]
#[test_case(CssInliner::options().keep_link_tags(false).link_tags(TagHandling::Keep), Err("`keep_link_tags=false` conflicts with `link_tags=\"keep\"`; remove `keep_link_tags`"); "keep_link_tags false with link_tags keep")]
#[test_case(CssInliner::options().keep_link_tags(false).link_tags(TagHandling::Remove), Ok((TagHandling::Inline, TagHandling::Remove, KeepUninlinedCss::None)); "keep_link_tags false with link_tags remove")]
#[test_case(CssInliner::options().keep_link_tags(false).link_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "keep_link_tags false with link_tags inline")]
#[test_case(CssInliner::options().remove_unused_at_rules(true).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "remove_unused_at_rules true with keep_uninlined_css none")]
#[test_case(CssInliner::options().remove_unused_at_rules(true).keep_uninlined_css(KeepUninlinedCss::AtRules), Err("`remove_unused_at_rules=true` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `remove_unused_at_rules`"); "remove_unused_at_rules true with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().remove_unused_at_rules(true).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::UsedAtRules)); "remove_unused_at_rules true with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().remove_unused_at_rules(true).keep_uninlined_css(KeepUninlinedCss::All), Err("`remove_unused_at_rules=true` conflicts with `keep_uninlined_css=\"all\"`; remove `remove_unused_at_rules`"); "remove_unused_at_rules true with keep_uninlined_css all")]
#[test_case(CssInliner::options().remove_unused_at_rules(true).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "remove_unused_at_rules true with keep_uninlined_css used")]
#[test_case(CssInliner::options().remove_unused_at_rules(false).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "remove_unused_at_rules false with keep_uninlined_css none")]
#[test_case(CssInliner::options().remove_unused_at_rules(false).keep_uninlined_css(KeepUninlinedCss::AtRules), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::AtRules)); "remove_unused_at_rules false with keep_uninlined_css at_rules")]
#[test_case(CssInliner::options().remove_unused_at_rules(false).keep_uninlined_css(KeepUninlinedCss::UsedAtRules), Err("`remove_unused_at_rules=false` conflicts with `keep_uninlined_css=\"used_at_rules\"`; remove `remove_unused_at_rules`"); "remove_unused_at_rules false with keep_uninlined_css used_at_rules")]
#[test_case(CssInliner::options().remove_unused_at_rules(false).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "remove_unused_at_rules false with keep_uninlined_css all")]
#[test_case(CssInliner::options().remove_unused_at_rules(false).keep_uninlined_css(KeepUninlinedCss::Used), Err("`remove_unused_at_rules=false` conflicts with `keep_uninlined_css=\"used\"`; remove `remove_unused_at_rules`"); "remove_unused_at_rules false with keep_uninlined_css used")]
#[test_case(CssInliner::options().inline_style_tags(false).remove_inlined_selectors(true).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::None)); "remove_inlined_selectors without inlining style tags has no constraint")]
#[test_case(CssInliner::options().keep_style_tags(true).remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "remove_inlined_selectors false allows all with keep_style_tags")]
#[test_case(CssInliner::options().keep_style_tags(true).remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "remove_inlined_selectors false allows used with keep_style_tags")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_style_tags(true).remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::Used), Err("`remove_inlined_selectors=false` conflicts with `keep_uninlined_css=\"used\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors false rejects used with keep_style_tags without inlining")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::Used), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "keep_at_rules false allows used with remove_inlined_selectors")]
#[test_case(CssInliner::options().keep_style_tags(true).keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::All), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::All)); "keep_at_rules false allows all with keep_style_tags")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_style_tags(true).keep_at_rules(false).keep_uninlined_css(KeepUninlinedCss::All), Err("`keep_at_rules=false` conflicts with `keep_uninlined_css=\"all\"`; remove `keep_at_rules`"); "keep_at_rules false rejects all with keep_style_tags without inlining")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_style_tags(true).keep_uninlined_css(KeepUninlinedCss::AtRules), Ok((TagHandling::Keep, TagHandling::Inline, KeepUninlinedCss::AtRules)); "keep_style_tags without inlining allows at_rules")]
#[test_case(CssInliner::options().keep_style_tags(true).style_tags(TagHandling::Keep), Ok((TagHandling::Keep, TagHandling::Inline, KeepUninlinedCss::All)); "keep_style_tags with style_tags keep resolves all")]
#[test_case(CssInliner::options().keep_style_tags(true).style_tags(TagHandling::Keep).keep_uninlined_css(KeepUninlinedCss::AtRules), Err("`keep_style_tags=true` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `keep_style_tags`"); "keep_style_tags with style_tags keep rejects at_rules")]
#[test_case(CssInliner::options().keep_link_tags(true).keep_uninlined_css(KeepUninlinedCss::None), Err(UNRESOLVED_LINK_TAGS); "keep_link_tags alone needs link_tags")]
#[test_case(CssInliner::options().load_remote_stylesheets(true).keep_link_tags(true).keep_uninlined_css(KeepUninlinedCss::None), Err(UNRESOLVED_LINK_TAGS); "keep_link_tags with loading needs link_tags")]
#[test_case(CssInliner::options().load_remote_stylesheets(false).keep_link_tags(true).keep_uninlined_css(KeepUninlinedCss::None), Ok((TagHandling::Inline, TagHandling::Keep, KeepUninlinedCss::None)); "keep_link_tags without loading resolves keep")]
#[test_case(CssInliner::options().load_remote_stylesheets(true).keep_link_tags(true).link_tags(TagHandling::Inline), Err("`keep_link_tags=true` conflicts with `link_tags=\"inline\"`; remove `keep_link_tags`"); "keep_link_tags with loading rejects link_tags inline")]
#[test_case(CssInliner::options().load_remote_stylesheets(true).keep_link_tags(true).link_tags(TagHandling::Keep), Err("`load_remote_stylesheets=true` conflicts with `link_tags=\"keep\"`; remove `load_remote_stylesheets`"); "keep_link_tags with loading rejects link_tags keep")]
#[test_case(CssInliner::options().load_remote_stylesheets(false).keep_link_tags(false).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Remove, KeepUninlinedCss::None)); "no loading resolves remove")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_style_tags(false).link_tags(TagHandling::Inline), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::None)); "no style inlining resolves remove")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_style_tags(true).link_tags(TagHandling::Inline), Ok((TagHandling::Keep, TagHandling::Inline, KeepUninlinedCss::None)); "no style inlining with keep_style_tags resolves keep")]
#[test_case(CssInliner::options().keep_at_rules(true).remove_unused_at_rules(true).style_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::UsedAtRules)); "keep_at_rules with remove_unused_at_rules resolves used_at_rules")]
#[test_case(CssInliner::options().keep_at_rules(true).link_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::AtRules)); "keep_at_rules resolves at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(true).remove_unused_at_rules(true).link_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "remove_inlined_selectors with remove_unused_at_rules resolves used")]
#[test_case(CssInliner::options().keep_style_tags(true).remove_unused_at_rules(true).link_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::Used)); "keep_style_tags with remove_unused_at_rules resolves used")]
#[test_case(CssInliner::options().remove_unused_at_rules(true).link_tags(TagHandling::Inline), Ok((TagHandling::Inline, TagHandling::Inline, KeepUninlinedCss::None)); "remove_unused_at_rules alone resolves none")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_at_rules(true).link_tags(TagHandling::Inline), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::AtRules)); "keep_at_rules without inlining resolves at_rules")]
#[test_case(CssInliner::options().inline_style_tags(false).remove_inlined_selectors(true).keep_at_rules(true).link_tags(TagHandling::Inline), Ok((TagHandling::Remove, TagHandling::Inline, KeepUninlinedCss::AtRules)); "remove_inlined_selectors without inlining resolves at_rules with keep_at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(false).keep_uninlined_css(KeepUninlinedCss::Used), Err("`remove_inlined_selectors=false` conflicts with `keep_uninlined_css=\"used\"`; remove `remove_inlined_selectors`"); "remove_inlined_selectors false rejects used")]
#[allow(deprecated)]
fn deprecated_options_resolve_with_new_options(
    options: InlineOptions<'_>,
    expected: Result<(TagHandling, TagHandling, KeepUninlinedCss), &str>,
) {
    let expected = match expected {
        Ok((style_tags, link_tags, kept)) => Ok(inline_resolution_document(
            CssInliner::options()
                .style_tags(style_tags)
                .link_tags(link_tags)
                .keep_uninlined_css(kept),
        )
        .unwrap()),
        Err(message) => Err(message.to_string()),
    };
    assert_eq!(inline_resolution_document(options), expected);
}

#[test_case("keep", Ok(TagHandling::Keep))]
#[test_case("remove", Ok(TagHandling::Remove))]
#[test_case("inline", Ok(TagHandling::Inline))]
#[test_case("inline_keep", Err("unknown tag handling `inline_keep`, expected one of: keep, remove, inline".to_string()))]
fn tag_handling_from_name(name: &str, expected: Result<TagHandling, String>) {
    let parsed = name.parse::<TagHandling>();
    if let Ok(handling) = &parsed {
        assert_eq!(handling.to_string(), name);
    }
    assert_eq!(parsed.map_err(|error| error.to_string()), expected);
}

const LEFTOVER_CSS: &str = "h1 { color: blue; } a:hover { color: red; } .unused { margin: 0; } @media (max-width: 600px) { h1 { font-size: 10px; } }";
const LEFTOVER_BODY: &str = r#"<h1>a</h1><a href="x">b</a>"#;
const LEFTOVER_INLINED_BODY: &str = r#"<h1 style="color: blue;">a</h1><a href="x">b</a>"#;

fn with_keep_uninlined_css(leftover: KeepUninlinedCss, head: &str, body: &str) -> String {
    CssInliner::options()
        .keep_uninlined_css(leftover)
        .build()
        .inline(&format!(
            "<html><head>{head}</head><body>{body}</body></html>"
        ))
        .unwrap()
}

#[test_case(KeepUninlinedCss::None, ""; "none")]
#[test_case(KeepUninlinedCss::AtRules, r#"<style id="main">@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"#; "at rules")]
#[test_case(KeepUninlinedCss::UsedAtRules, r#"<style id="main">@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"#; "used at rules")]
#[test_case(KeepUninlinedCss::Used, "<style id=\"main\">a:hover { color: red; }\n@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"; "used")]
#[test_case(KeepUninlinedCss::All, "<style id=\"main\">a:hover { color: red; }\n.unused { margin: 0; }\n@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"; "all")]
fn keep_uninlined_css_stays_in_its_style_tag(leftover: KeepUninlinedCss, head: &str) {
    assert_eq!(
        with_keep_uninlined_css(
            leftover,
            &format!(r#"<style id="main">{LEFTOVER_CSS}</style>"#),
            LEFTOVER_BODY
        ),
        format!("<html><head>{head}</head><body>{LEFTOVER_INLINED_BODY}</body></html>")
    );
}

#[test]
fn keep_uninlined_css_removes_style_tags_with_nothing_left() {
    assert_eq!(
        with_keep_uninlined_css(
            KeepUninlinedCss::AtRules,
            "<style>h1 { color: blue; } a:hover { color: red; }</style><style>@media print { h1 { color: red; } }</style>",
            LEFTOVER_BODY
        ),
        format!("<html><head><style>@media print {{ h1 {{ color: red; }} }}</style></head><body>{LEFTOVER_INLINED_BODY}</body></html>")
    );
}

#[test]
fn keep_uninlined_css_stays_in_body() {
    assert_eq!(
        with_keep_uninlined_css(
            KeepUninlinedCss::AtRules,
            "",
            &format!("<style>{LEFTOVER_CSS}</style>{LEFTOVER_BODY}")
        ),
        format!("<html><head></head><body><style>@media (max-width: 600px) {{ h1 {{ font-size: 10px; }} }}</style>{LEFTOVER_INLINED_BODY}</body></html>")
    );
}

#[test_case(KeepUninlinedCss::None)]
#[test_case(KeepUninlinedCss::AtRules)]
#[test_case(KeepUninlinedCss::All)]
fn keep_uninlined_css_keeps_style_tags_marked_keep(leftover: KeepUninlinedCss) {
    let head = format!(r#"<style data-css-inline="keep">{LEFTOVER_CSS}</style>"#);
    assert_eq!(
        with_keep_uninlined_css(
            leftover,
            &format!(
                r#"{head}<style data-css-inline="ignore">h1 {{ color: red; }} @media print {{ h1 {{ color: red; }} }}</style>"#
            ),
            LEFTOVER_BODY
        ),
        format!("<html><head>{head}</head><body>{LEFTOVER_INLINED_BODY}</body></html>")
    );
}

#[test_case(KeepUninlinedCss::None, ""; "none")]
#[test_case(KeepUninlinedCss::AtRules, r#"<style media="print">h1 { color: red; }</style>"#; "at rules")]
#[test_case(KeepUninlinedCss::All, r#"<style media="print">h1 { color: red; }</style>"#; "all")]
fn keep_uninlined_css_with_style_tags_for_other_media(leftover: KeepUninlinedCss, head: &str) {
    assert_eq!(
        with_keep_uninlined_css(
            leftover,
            r#"<style media="print">h1 { color: red; }</style><style>h1 { color: blue; }</style>"#,
            "<h1>a</h1>"
        ),
        format!(r#"<html><head>{head}</head><body><h1 style="color: blue;">a</h1></body></html>"#)
    );
}

#[test_case(TagHandling::Keep, "<h1>a</h1>"; "keep")]
fn keep_uninlined_css_does_not_change_style_tags_kept_as_written(
    handling: TagHandling,
    body: &str,
) {
    let head = format!("<style>{LEFTOVER_CSS}</style>");
    let inlined = CssInliner::options()
        .style_tags(handling)
        .keep_uninlined_css(KeepUninlinedCss::AtRules)
        .build()
        .inline(&format!(
            "<html><head>{head}</head><body><h1>a</h1></body></html>"
        ))
        .unwrap();
    assert_eq!(
        inlined,
        format!("<html><head>{head}</head><body>{body}</body></html>")
    );
}

#[test_case("@charset \"utf-8\"; @media print { h1 { color: red; } }", Some("@media print { h1 { color: red; } }"); "leading charset")]
#[test_case("h1 { color: blue; } @charset \"utf-8\"; @media print { h1 { color: red; } }", Some("@media print { h1 { color: red; } }"); "charset after a rule")]
#[test_case("@media (max-width: 600px) {}", None; "empty conditional rule")]
#[test_case("@media (max-width: 600px) { /* a */ @supports (display: grid) { } }", None; "nested empty conditional rules")]
#[test_case("@media (max-width: 600px) { h1 { color: blue; } } @supports (display: grid) {}", Some("@media (max-width: 600px) { h1 { color: blue; } }"); "empty conditional rule after a kept one")]
#[test_case("@media (max-width: 600px) { h1 { color: red; } @media print {} }", Some("@media (max-width: 600px) { h1 { color: red; } @media print {} }"); "empty block inside a kept rule")]
#[test_case("@media print { @font-face {} }", Some("@media print { @font-face {} }"); "other at-rule inside a conditional rule")]
#[test_case("@media print { @layer a {} }", Some("@media print { @layer a {} }"); "layer inside a conditional rule")]
#[test_case("@font-face {}", Some("@font-face {}"); "empty non-conditional rule")]
#[test_case("@import url(\"a.css\"); h1 { color: blue; } @font-face { font-family: x; }", Some("@import url(\"a.css\");\n@font-face { font-family: x; }"); "one rule per line")]
#[test_case("@media print { h1 { color: red; } } /* a */ @media screen { h1 { color: red; } } /* b */", Some("@media print { h1 { color: red; } }\n@media screen { h1 { color: red; } }"); "comments between rules")]
#[test_case("@media print { /* a */ h1 { color: red; } }", Some("@media print { /* a */ h1 { color: red; } }"); "comment inside a rule")]
#[test_case("@media print { h1 { color: red; } } @import \"a.css\"", Some("@media print { h1 { color: red; } }\n@import \"a.css\""); "rule cut off by the end of the stylesheet")]
#[test_case("@media print;", Some("@media print;"); "conditional rule without a block")]
fn keep_uninlined_css_at_rules_text(css: &str, kept: Option<&str>) {
    let head = kept.map_or(String::new(), |kept| format!("<style>{kept}</style>"));
    let inlined = with_keep_uninlined_css(
        KeepUninlinedCss::AtRules,
        &format!("<style>{css}</style>"),
        "<p>a</p>",
    );
    assert_eq!(
        inlined.split("<body>").next().unwrap(),
        format!("<html><head>{head}</head>")
    );
}

#[test_case("@media print { .unused { color: red; } } @font-face { font-family: x; }", "<style>@font-face { font-family: x; }</style>"; "rule left empty")]
#[test_case("@media print { .unused { color: red; } }", ""; "only rule left empty")]
fn keep_uninlined_css_with_pruned_at_rules(css: &str, head: &str) {
    let inlined = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::UsedAtRules)
        .build()
        .inline(&format!(
            "<html><head><style>{css}</style></head><body><p>a</p></body></html>"
        ))
        .unwrap();
    assert_eq!(
        inlined.split("<body>").next().unwrap(),
        format!("<html><head>{head}</head>")
    );
}

#[test_case(KeepUninlinedCss::All, "/* a */ h1:hover { color: red; } /* b */ .unused { margin: 0; } /* c */", "h1:hover { color: red; }\n.unused { margin: 0; }"; "comments between plain rules")]
#[test_case(KeepUninlinedCss::All, "h1, .unused, p:focus { color: red; }", ".unused, p:focus { color: red; }"; "selector list")]
#[test_case(KeepUninlinedCss::Used, "h1, .unused, p:focus { color: red; }", "p:focus { color: red; }"; "selector list without unused selectors")]
#[test_case(KeepUninlinedCss::All, ".unused { *zoom: 1; } .empty {}", ""; "rules without declarations")]
#[test_case(KeepUninlinedCss::All, "h1:hover { color: red", "h1:hover { color: red; }"; "block cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { content: 'a\nb'; background: url(a.png) }", "h1:hover { content: 'a\nb'; background: url(a.png) }"; "string after an invalid string")]
#[test_case(KeepUninlinedCss::All, "h1:hover { content: 'abc", "h1:hover { content: 'abc"; "string cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { content: 'abc\n; color: red }", "h1:hover { content: 'abc\n; color: red; }"; "string ended by a newline")]
#[test_case(KeepUninlinedCss::All, "h1:hover { content: 'abc\n}", "h1:hover { content: 'abc\n; }"; "string ended by a newline at the end of the block")]
#[test_case(KeepUninlinedCss::All, "h1:hover { content: 'abc\\", "h1:hover { content: 'abc\\"; "escape cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { background: url(a.png", "h1:hover { background: url(a.png"; "url cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { background: url(a\"b.png", "h1:hover { background: url(a\"b.png"; "invalid url cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { width: calc(1px + 2px", "h1:hover { width: calc(1px + 2px"; "function cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { grid-area: [a", "h1:hover { grid-area: [a"; "brackets cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::All, "h1:hover { color: red /* a", "h1:hover { color: red /* a"; "comment cut off by the end of the stylesheet")]
#[test_case(KeepUninlinedCss::Used, "h1, p:focus { content: 'abc", "p:focus { content: 'abc"; "string cut off in a selector list")]
#[test_case(KeepUninlinedCss::All, "@layer x { h1:hover { content: 'abc", "@layer x {\nh1:hover { content: 'abc"; "string cut off in a layer")]
#[test_case(KeepUninlinedCss::All, "@layer x { h1:hover { color: red", "@layer x {\nh1:hover { color: red; }\n}"; "block cut off in a layer")]
fn keep_uninlined_css_rules_text(leftover: KeepUninlinedCss, css: &str, kept: &str) {
    let head = if kept.is_empty() {
        String::new()
    } else {
        format!("<style>{kept}</style>")
    };
    let inlined = with_keep_uninlined_css(
        leftover,
        &format!("<style>{css}</style>"),
        "<h1>a</h1><p>b</p>",
    );
    assert_eq!(
        inlined.split("<body>").next().unwrap(),
        format!("<html><head>{head}</head>")
    );
}

#[test_case("p:focus", true; "state")]
#[test_case("p::before", true; "pseudo-element")]
#[test_case("::selection", true; "pseudo-element alone")]
#[test_case("div:hover", false; "state on an absent element")]
#[test_case(".a > :hover", true; "state alone after a combinator")]
#[test_case(".a:not(:hover)", true; "state inside a functional pseudo-class")]
#[test_case(r".sm\:x", true; "escaped colon")]
#[test_case(r#"a[href^="mailto:"]"#, true; "colon in a string")]
#[test_case("p:lang(en)", true; "functional pseudo-class the engine cannot parse")]
#[test_case(".1col", true; "selector the engine cannot parse")]
#[test_case("svg|a", true; "namespace")]
#[test_case(".a &", true; "nesting selector")]
#[test_case(".unused", false; "unmatched")]
#[test_case("div", false; "absent element")]
#[test_case("p:first-child", false; "static pseudo-class")]
#[test_case("p:not(.a)", false; "functional pseudo-class")]
#[test_case("div:first-child", false; "static pseudo-class on an absent element")]
fn keep_uninlined_css_used_selectors(selector: &str, kept: bool) {
    let rule = format!("{selector} {{ color: red; }}");
    let inlined = with_keep_uninlined_css(
        KeepUninlinedCss::Used,
        &format!("<style>{rule}</style>"),
        "<p>a</p>",
    );
    let head = if kept {
        format!("<style>{rule}</style>")
    } else {
        String::new()
    };
    assert_eq!(
        inlined.split("<body>").next().unwrap(),
        format!("<html><head>{head}</head>")
    );
}

#[test]
fn keep_uninlined_css_in_fragment() {
    let inlined = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::AtRules)
        .build()
        .inline_fragment(&format!("<style>{LEFTOVER_CSS}</style>{LEFTOVER_BODY}"), "")
        .unwrap();
    assert_eq!(
        inlined,
        format!("<style>@media (max-width: 600px) {{ h1 {{ font-size: 10px; }} }}</style>{LEFTOVER_INLINED_BODY}")
    );
}

#[test_case("none", Ok(KeepUninlinedCss::None))]
#[test_case("at_rules", Ok(KeepUninlinedCss::AtRules))]
#[test_case("used_at_rules", Ok(KeepUninlinedCss::UsedAtRules))]
#[test_case("all", Ok(KeepUninlinedCss::All))]
#[test_case("used", Ok(KeepUninlinedCss::Used))]
#[test_case("at-rules", Err("unknown keep_uninlined_css value `at-rules`, expected one of: none, at_rules, used_at_rules, all, used".to_string()))]
fn keep_uninlined_css_from_name(name: &str, expected: Result<KeepUninlinedCss, String>) {
    let parsed = name.parse::<KeepUninlinedCss>();
    if let Ok(kept) = &parsed {
        assert_eq!(kept.to_string(), name);
    }
    assert_eq!(parsed.map_err(|error| error.to_string()), expected);
}

#[test_case(KeepUninlinedCss::Used)]
#[test_case(KeepUninlinedCss::All)]
fn keep_uninlined_css_drops_rules_matching_ignored_elements(leftover: KeepUninlinedCss) {
    assert_eq!(
        with_keep_uninlined_css(
            leftover,
            "<style>h1 { color: red; }</style>",
            r#"<h1 data-css-inline="ignore">a</h1>"#
        ),
        r#"<html><head></head><body><h1 data-css-inline="ignore">a</h1></body></html>"#
    );
}

struct Stylesheets(Vec<(&'static str, &'static str)>);

impl StylesheetResolver for Stylesheets {
    fn retrieve(&self, location: &str) -> css_inline::Result<String> {
        Ok(self
            .0
            .iter()
            .find(|(href, _)| *href == location)
            .map_or("", |(_, css)| css)
            .to_string())
    }
}

fn with_leftover_stylesheets(
    leftover: KeepUninlinedCss,
    links: &[(&'static str, &'static str)],
    extra_css: &str,
    body: &str,
) -> String {
    let head: String = links
        .iter()
        .map(|(href, _)| format!(r#"<link rel="stylesheet" href="{href}">"#))
        .collect();
    CssInliner::options()
        .keep_uninlined_css(leftover)
        .resolver(Arc::new(Stylesheets(links.to_vec())))
        .extra_css(extra_css.to_string())
        .build()
        .inline(&format!(
            "<html><head><style>@media print {{ p {{ color: red; }} }}</style>{head}</head><body>{body}</body></html>"
        ))
        .unwrap()
}

#[test_case(KeepUninlinedCss::None, ""; "none")]
#[test_case(KeepUninlinedCss::AtRules, "<style>@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"; "at rules")]
#[test_case(KeepUninlinedCss::UsedAtRules, "<style>@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"; "used at rules")]
#[test_case(KeepUninlinedCss::Used, "<style>a:hover { color: red; }\n@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"; "used")]
#[test_case(KeepUninlinedCss::All, "<style>a:hover { color: red; }\n.unused { margin: 0; }\n@media (max-width: 600px) { h1 { font-size: 10px; } }</style>"; "all")]
fn keep_uninlined_css_of_links_and_extra_css_goes_to_the_end_of_head(
    leftover: KeepUninlinedCss,
    block: &str,
) {
    // The document has no `<p>`.
    let style = match leftover {
        KeepUninlinedCss::AtRules | KeepUninlinedCss::All => {
            "<style>@media print { p { color: red; } }</style>"
        }
        _ => "",
    };
    let expected =
        format!("<html><head>{style}{block}</head><body>{LEFTOVER_INLINED_BODY}</body></html>");
    assert_eq!(
        with_leftover_stylesheets(leftover, &[("a.css", LEFTOVER_CSS)], "", LEFTOVER_BODY),
        expected
    );
    assert_eq!(
        with_leftover_stylesheets(leftover, &[], LEFTOVER_CSS, LEFTOVER_BODY),
        expected
    );
}

#[test]
fn keep_uninlined_css_of_links_and_extra_css_in_application_order() {
    assert_eq!(
        with_leftover_stylesheets(
            KeepUninlinedCss::AtRules,
            &[
                ("b.css", "@font-face { font-family: b; }"),
                ("a.css", "@font-face { font-family: a; }"),
                ("b.css", "@font-face { font-family: b; }"),
            ],
            "@font-face { font-family: c; }",
            "<p>a</p>"
        ),
        "<html><head><style>@media print { p { color: red; } }</style><style>@font-face { font-family: a; }\n@font-face { font-family: b; }\n@font-face { font-family: c; }</style></head><body><p>a</p></body></html>"
    );
}

#[test_case(
    "@font-face { font-family: a; } @import url(\"x.css\");",
    "@import url(\"y.css\"); @media print { p { color: blue; } }",
    "@import url(\"x.css\");\n@import url(\"y.css\");\n@font-face { font-family: a; }\n@media print { p { color: blue; } }";
    "import after other rules"
)]
#[test_case(
    "@font-face { font-family: a; }",
    "@layer x; @import url(\"x.css\"); @layer y; @layer x { @font-face { font-family: x; } } @layer y { @font-face { font-family: y; } }",
    "@layer x;\n@import url(\"x.css\");\n@font-face { font-family: a; }\n@layer y;\n@layer x {\n@font-face { font-family: x; }\n}\n@layer y {\n@font-face { font-family: y; }\n}";
    "layer statements before and after an import"
)]
#[test_case(
    "@font-face { font-family: a; }",
    "@layer x { p { color: blue; } } @import url(\"x.css\"); @layer x { @font-face { font-family: x; } }",
    "@layer x;\n@import url(\"x.css\");\n@font-face { font-family: a; }\n@layer x {\n@font-face { font-family: x; }\n}";
    "emptied layer block before an import"
)]
#[test_case(
    "@font-face { font-family: a; }",
    "@layer x { @font-face { font-family: x; } } @import url(\"x.css\");",
    "@import url(\"x.css\");\n@font-face { font-family: a; }\n@layer x {\n@font-face { font-family: x; }\n}";
    "layer block before an import"
)]
fn keep_uninlined_css_imports_go_first(link: &'static str, extra_css: &str, block: &str) {
    let inlined = with_leftover_stylesheets(
        KeepUninlinedCss::AtRules,
        &[("a.css", link)],
        extra_css,
        "<p>a</p>",
    );
    assert_eq!(
        inlined.split("<body>").next().unwrap(),
        format!("<html><head><style>@media print {{ p {{ color: red; }} }}</style><style>{block}</style></head>")
    );
}

#[test_case("@charset \"utf-8\"; @font-face { font-family: a; }", Some("@font-face { font-family: a; }"); "charset")]
#[test_case("@media (max-width: 600px) { /* a */ @supports (display: grid) { } }", None; "nested empty conditional rules")]
#[test_case("@media print { p { color: blue; } } /* a */ @font-face { font-family: a; } /* b */", Some("@media print { p { color: blue; } }\n@font-face { font-family: a; }"); "comments between rules")]
#[test_case("h1 { color: blue; } a:hover { color: red; }", None; "only plain rules")]
fn keep_uninlined_css_extra_css_text(css: &str, kept: Option<&str>) {
    let block = kept.map_or(String::new(), |kept| format!("<style>{kept}</style>"));
    let inlined = with_leftover_stylesheets(KeepUninlinedCss::AtRules, &[], css, "<p>a</p>");
    assert_eq!(
        inlined.split("<body>").next().unwrap(),
        format!("<html><head><style>@media print {{ p {{ color: red; }} }}</style>{block}</head>")
    );
}

#[test]
fn keep_uninlined_css_of_links_rewrites_urls() {
    let inlined = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::AtRules)
        .resolver(Arc::new(Stylesheets(vec![(
            "a.css",
            "@import url(\"x.css\"); @font-face { src: url(\"f.woff\"); }",
        )])))
        .rewrite_urls_against(Url::parse("https://example.com/css/").unwrap())
        .build()
        .inline(r#"<html><head><link rel="stylesheet" href="a.css"></head><body></body></html>"#)
        .unwrap();
    assert_eq!(
        inlined,
        "<html><head><style>@import url(\"https://example.com/css/x.css\");\n@font-face { src: url(\"https://example.com/css/f.woff\"); }</style></head><body></body></html>"
    );
}

#[test_case(KeepUninlinedCss::None, ""; "none")]
#[test_case(KeepUninlinedCss::AtRules, r#"<link rel="stylesheet" media="print" href="print.css">"#; "at rules")]
fn keep_uninlined_css_with_link_tags_for_other_media(leftover: KeepUninlinedCss, head: &str) {
    assert_eq!(
        with_keep_uninlined_css(
            leftover,
            r#"<link rel="stylesheet" media="print" href="print.css">"#,
            "<h1>a</h1>"
        ),
        format!("<html><head>{head}</head><body><h1>a</h1></body></html>")
    );
}

#[test]
fn keep_uninlined_css_does_not_change_link_tags_kept_as_written() {
    let inlined = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::All)
        .link_tags(TagHandling::Keep)
        .resolver(Arc::new(Stylesheets(vec![("a.css", LEFTOVER_CSS)])))
        .build()
        .inline(&format!(
            r#"<html><head><link rel="stylesheet" href="a.css"></head><body>{LEFTOVER_BODY}</body></html>"#
        ))
        .unwrap();
    assert_eq!(
        inlined,
        format!(
            r#"<html><head><link rel="stylesheet" href="a.css"></head><body>{LEFTOVER_BODY}</body></html>"#
        )
    );
}

#[test_case(KeepUninlinedCss::AtRules)]
#[test_case(KeepUninlinedCss::All)]
fn keep_uninlined_css_in_fragment_drops_links_extra_css_and_css_argument(
    leftover: KeepUninlinedCss,
) {
    let inlined = CssInliner::options()
        .keep_uninlined_css(leftover)
        .keep_at_rules(true)
        .resolver(Arc::new(Stylesheets(vec![(
            "a.css",
            "a:hover { color: red; } @media print { a { color: red; } }",
        )])))
        .extra_css("p:hover { color: red; } @media print { p { color: red; } }")
        .build()
        .inline_fragment(
            r#"<link rel="stylesheet" href="a.css"><style>@media print { h1 { color: red; } }</style><h1>a</h1>"#,
            "h1 { color: blue; } h1:hover { color: red; } @font-face { font-family: a; }",
        )
        .unwrap();
    assert_eq!(
        inlined,
        r#"<style>@media print { h1 { color: red; } }</style><h1 style="color: blue;">a</h1>"#
    );
}

#[test_case(KeepUninlinedCss::None, ""; "none")]
#[test_case(KeepUninlinedCss::AtRules, "@media (max-width: 600px) { h1 { font-size: 10px; } .sidebar { display: none; } }\n@font-face { font-family: X; src: url(x.woff); }"; "at rules")]
#[test_case(KeepUninlinedCss::UsedAtRules, "@media (max-width: 600px) { h1 { font-size: 10px; } }\n@font-face { font-family: X; src: url(x.woff); }"; "used at rules")]
#[test_case(KeepUninlinedCss::All, "a:hover { color: red; }\n.promo { margin: 0; }\n@media (max-width: 600px) { h1 { font-size: 10px; } .sidebar { display: none; } }\n@font-face { font-family: X; src: url(x.woff); }"; "all")]
#[test_case(KeepUninlinedCss::Used, "a:hover { color: red; }\n@media (max-width: 600px) { h1 { font-size: 10px; } }\n@font-face { font-family: X; src: url(x.woff); }"; "used")]
fn keep_uninlined_css_values(kept: KeepUninlinedCss, css: &str) {
    let inlined = with_keep_uninlined_css(
        kept,
        "<style>h1 { color: blue; } a:hover { color: red; } .promo { margin: 0; } @media (max-width: 600px) { h1 { font-size: 10px; } .sidebar { display: none; } } @font-face { font-family: X; src: url(x.woff); }</style>",
        LEFTOVER_BODY,
    );
    let head = if css.is_empty() {
        String::new()
    } else {
        format!("<style>{css}</style>")
    };
    assert_eq!(
        inlined,
        format!("<html><head>{head}</head><body>{LEFTOVER_INLINED_BODY}</body></html>")
    );
}

const UNUSED_BODY: &str = r#"<h1>a</h1><a href="x">b</a><span data-css-inline="ignore">c</span>"#;

fn kept_in_head(kept: KeepUninlinedCss, css: &str) -> String {
    with_keep_uninlined_css(kept, &format!("<style>{css}</style>"), UNUSED_BODY)
        .split("<body>")
        .next()
        .unwrap()
        .to_string()
}

fn head_with_style(css: &str) -> String {
    if css.is_empty() {
        "<html><head></head>".to_string()
    } else {
        format!("<html><head><style>{css}</style></head>")
    }
}

#[test_case(".unused { margin: 0; } div:hover { color: red; } a:hover { color: red; }", "a:hover { color: red; }"; "rules that match no element")]
#[test_case("h1:hover, .unused, p:focus, a:focus { color: red; }", "h1:hover, a:focus { color: red; }"; "selector list")]
#[test_case(r".sm\:x { color: red; } .a:not(:hover) { color: red; } .1col { color: red; } ::selection { color: red; }", ".sm\\:x { color: red; }\n.a:not(:hover) { color: red; }\n.1col { color: red; }\n::selection { color: red; }"; "undecidable selectors")]
#[test_case("span:hover { color: red; }", "span:hover { color: red; }"; "ignored element")]
fn keep_uninlined_css_used_rules(css: &str, kept: &str) {
    assert_eq!(
        kept_in_head(KeepUninlinedCss::Used, css),
        head_with_style(kept)
    );
}

#[test_matrix(
    [KeepUninlinedCss::UsedAtRules, KeepUninlinedCss::Used],
    [
        ("@media (max-width: 600px) { .unused { margin: 0; } h1 { font-size: 10px; } }", "@media (max-width: 600px) { h1 { font-size: 10px; } }"),
        ("@media print { .unused, h1:hover, p { color: red; } }", "@media print { h1:hover { color: red; } }"),
        ("@media print { h1 { color: red; } /* a */ .unused { margin: 0; } }", "@media print { h1 { color: red; } }"),
        ("@media print { .unused { margin: 0; } } @supports (display: grid) { @media print { .unused { margin: 0; } } }", ""),
        ("@media (max-width: 600px) { h1 { color: red; } @media print {} }", "@media (max-width: 600px) { h1 { color: red; } }"),
        ("@media print { span { color: red; } }", "@media print { span { color: red; } }"),
        (r"@media print { .sm\:x { color: red; } .a:not(:hover) { color: red; } }", r"@media print { .sm\:x { color: red; } .a:not(:hover) { color: red; } }"),
        ("@media print { @font-face {} } @font-face {}", "@media print { @font-face {} }\n@font-face {}"),
        ("@media print { @layer a { .unused { margin: 0; } } }", "@media print { @layer a; }"),
        ("@media print { @layer { .unused { margin: 0; } } }", ""),
    ]
)]
fn keep_uninlined_css_used_at_rules(kept: KeepUninlinedCss, case: (&str, &str)) {
    let (css, expected) = case;
    assert_eq!(kept_in_head(kept, css), head_with_style(expected));
}

#[test]
fn keep_uninlined_css_used_at_rules_drops_plain_rules() {
    assert_eq!(
        kept_in_head(
            KeepUninlinedCss::UsedAtRules,
            "a:hover { color: red; } .unused { margin: 0; } @media print { .unused { margin: 0; } a { color: red; } }"
        ),
        head_with_style("@media print { a { color: red; } }")
    );
}

#[test]
fn keep_uninlined_css_with_remove_unused_at_rules() {
    let inlined = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::Used)
        .remove_unused_at_rules(true)
        .build()
        .inline(
            "<html><head><style>.unused { margin: 0; } @media print { h1 { color: red; } .unused { margin: 0; } }</style></head><body><h1>a</h1></body></html>",
        )
        .unwrap();
    assert_eq!(
        inlined,
        "<html><head><style>@media print { h1 { color: red; } }</style></head><body><h1>a</h1></body></html>"
    );
}

#[test_matrix(
    [KeepUninlinedCss::UsedAtRules, KeepUninlinedCss::Used],
    [(TagHandling::Keep, "<h1>a</h1>")]
)]
fn keep_uninlined_css_used_does_not_change_style_tags_kept_as_written(
    kept: KeepUninlinedCss,
    case: (TagHandling, &str),
) {
    let (handling, body) = case;
    let head = "<style>.unused { margin: 0; } @media print { .unused { margin: 0; } }</style><style>h1 { color: blue; }</style>";
    let inlined = CssInliner::options()
        .style_tags(handling)
        .keep_uninlined_css(kept)
        .build()
        .inline(&format!(
            "<html><head>{head}</head><body><h1>a</h1></body></html>"
        ))
        .unwrap();
    assert_eq!(
        inlined,
        format!("<html><head>{head}</head><body>{body}</body></html>")
    );
}

#[test_case(KeepUninlinedCss::UsedAtRules)]
#[test_case(KeepUninlinedCss::Used)]
fn keep_uninlined_css_used_does_not_change_style_tags_marked_keep_or_for_other_media(
    kept: KeepUninlinedCss,
) {
    let head = r#"<style data-css-inline="keep">h1 { color: blue; } .unused { margin: 0; } @media print { .unused { margin: 0; } }</style><style media="print">.unused { margin: 0; } @media print { .unused { margin: 0; } }</style>"#;
    assert_eq!(
        with_keep_uninlined_css(kept, head, "<h1>a</h1>"),
        format!(r#"<html><head>{head}</head><body><h1 style="color: blue;">a</h1></body></html>"#)
    );
}

#[test_case(KeepUninlinedCss::UsedAtRules)]
#[test_case(KeepUninlinedCss::Used)]
fn keep_uninlined_css_used_does_not_change_link_tags_kept_as_written(kept: KeepUninlinedCss) {
    let inlined = CssInliner::options()
        .keep_uninlined_css(kept)
        .link_tags(TagHandling::Keep)
        .resolver(Arc::new(Stylesheets(vec![(
            "a.css",
            "h1 { color: blue; } .unused { margin: 0; } @media print { .unused { margin: 0; } }",
        )])))
        .build()
        .inline(r#"<html><head><link rel="stylesheet" href="a.css"></head><body><h1>a</h1></body></html>"#)
        .unwrap();
    assert_eq!(
        inlined,
        r#"<html><head><link rel="stylesheet" href="a.css"></head><body><h1>a</h1></body></html>"#
    );
}

#[test_case(KeepUninlinedCss::UsedAtRules, "@media (max-width: 600px) { h1 { font-size: 10px; } }"; "used at rules")]
#[test_case(KeepUninlinedCss::Used, "a:hover { color: red; }\n@media (max-width: 600px) { h1 { font-size: 10px; } }"; "used")]
fn keep_uninlined_css_used_of_links_and_extra_css(kept: KeepUninlinedCss, block: &str) {
    let css = "a:hover { color: red; } .unused { margin: 0; } @media print { .unused { margin: 0; } } @media (max-width: 600px) { .unused, h1 { font-size: 10px; } }";
    let inlined = CssInliner::options()
        .keep_uninlined_css(kept)
        .resolver(Arc::new(Stylesheets(vec![("a.css", css)])))
        .extra_css(css)
        .build()
        .inline(&format!(
            r#"<html><head><link rel="stylesheet" href="a.css"></head><body>{LEFTOVER_BODY}</body></html>"#
        ))
        .unwrap();
    assert_eq!(
        inlined,
        format!(
            "<html><head><style>{block}\n{block}</style></head><body>{LEFTOVER_BODY}</body></html>"
        )
    );
}

#[test_case(KeepUninlinedCss::UsedAtRules, "@media print { h1 { color: red; } }"; "used at rules")]
#[test_case(KeepUninlinedCss::Used, "h1:hover { color: red; }\n@media print { h1 { color: red; } }"; "used")]
fn keep_uninlined_css_used_in_fragment(kept: KeepUninlinedCss, css: &str) {
    let inlined = CssInliner::options()
        .keep_uninlined_css(kept)
        .build()
        .inline_fragment(
            "<style>h1:hover { color: red; } .unused { margin: 0; } @media print { h1 { color: red; } .unused { margin: 0; } }</style><h1>a</h1>",
            "",
        )
        .unwrap();
    assert_eq!(inlined, format!("<style>{css}</style><h1>a</h1>"));
}

#[test_case(CssInliner::options(), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::None, false; "defaults")]
#[test_case(CssInliner::options().inline_style_tags(false), TagHandling::Remove, Some(TagHandling::Inline), KeepUninlinedCss::None, false; "inline_style_tags false")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_style_tags(true), TagHandling::Keep, Some(TagHandling::Inline), KeepUninlinedCss::None, false; "style tags kept without inlining")]
#[test_case(CssInliner::options().keep_style_tags(true), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::All, false; "keep_style_tags")]
#[test_case(CssInliner::options().keep_style_tags(true).remove_unused_at_rules(true), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::Used, false; "keep_style_tags with remove_unused_at_rules")]
#[test_case(CssInliner::options().remove_inlined_selectors(true), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::All, false; "remove_inlined_selectors")]
#[test_case(CssInliner::options().keep_at_rules(true), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::AtRules, false; "keep_at_rules")]
#[test_case(CssInliner::options().keep_at_rules(true).remove_unused_at_rules(true), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::UsedAtRules, false; "keep_at_rules with remove_unused_at_rules")]
#[test_case(CssInliner::options().remove_unused_at_rules(true), TagHandling::Inline, Some(TagHandling::Inline), KeepUninlinedCss::None, false; "remove_unused_at_rules alone")]
#[test_case(CssInliner::options().inline_style_tags(false).keep_at_rules(true), TagHandling::Remove, Some(TagHandling::Inline), KeepUninlinedCss::AtRules, true; "at-rules kept without inlining")]
#[test_case(CssInliner::options().load_remote_stylesheets(false), TagHandling::Inline, Some(TagHandling::Remove), KeepUninlinedCss::None, false; "load_remote_stylesheets false")]
#[test_case(CssInliner::options().load_remote_stylesheets(false).keep_link_tags(true), TagHandling::Inline, Some(TagHandling::Keep), KeepUninlinedCss::None, false; "link tags kept without loading")]
#[test_case(CssInliner::options().keep_link_tags(true), TagHandling::Inline, None, KeepUninlinedCss::None, false; "keep_link_tags with loading")]
#[test_case(CssInliner::options().keep_link_tags(true).link_tags(TagHandling::Keep), TagHandling::Inline, Some(TagHandling::Keep), KeepUninlinedCss::None, false; "new options stay")]
fn replacement_of_deprecated_options(
    options: InlineOptions<'_>,
    style_tags: TagHandling,
    link_tags: Option<TagHandling>,
    keep_uninlined_css: KeepUninlinedCss,
    style_at_rules_without_inlining: bool,
) {
    let replacement = options.replacement();
    assert_eq!(replacement.style_tags, style_tags);
    assert_eq!(replacement.link_tags, link_tags);
    assert_eq!(replacement.keep_uninlined_css, keep_uninlined_css);
    assert_eq!(
        replacement.style_at_rules_without_inlining,
        style_at_rules_without_inlining
    );
}

struct PlainStylesheet;

impl StylesheetResolver for PlainStylesheet {
    fn retrieve(&self, _: &str) -> css_inline::Result<String> {
        Ok("h1 { color: blue; }".to_string())
    }
}

const MEDIA_STYLE: &str =
    "<style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style>";
const PRINT_STYLE: &str = r#"<style media="print">h1 { color: blue; }</style>"#;
const PRINT_LINK: &str = r#"<link rel="stylesheet" media="print" href="print.css">"#;
const LINK: &str = r#"<link rel="stylesheet" href="linked.css">"#;

fn default_changes(options: InlineOptions<'_>, head: &str) -> (bool, bool) {
    let inliner = options.resolver(Arc::new(PlainStylesheet)).build();
    inliner
        .inline(&format!(
            "<html><head>{head}</head><body><h1>a</h1></body></html>"
        ))
        .unwrap();
    let changes = inliner.default_changes();
    (
        changes.keep_uninlined_css == Some(KeepUninlinedCss::None),
        changes.link_tags == Some(TagHandling::Inline),
    )
}

#[test_case(CssInliner::options(), MEDIA_STYLE, (true, false); "style tag with media rule on defaults")]
#[test_case(CssInliner::options(), PRINT_STYLE, (true, false); "style tag for print on defaults")]
#[test_case(CssInliner::options(), PRINT_LINK, (true, true); "link tag for print on defaults")]
#[test_case(CssInliner::options(), LINK, (false, true); "loaded link tag")]
#[test_case(CssInliner::options(), r#"<link rel="stylesheet" href="">"#, (false, true); "link tag without href")]
#[test_case(CssInliner::options(), r#"<link rel="stylesheet" href="linked.css" data-css-inline="ignore">"#, (false, true); "ignored link tag")]
#[test_case(CssInliner::options().extra_css("@font-face { font-family: X; }"), "", (true, false); "extra css with font face")]
#[test_case(CssInliner::options().remove_inlined_selectors(true), PRINT_LINK, (false, true); "remove_inlined_selectors with link tag for print")]
#[test_case(CssInliner::options().style_tags(TagHandling::Inline), MEDIA_STYLE, (true, false); "style_tags without keep_uninlined_css")]
#[test_case(CssInliner::options().keep_uninlined_css(KeepUninlinedCss::None), PRINT_LINK, (false, true); "keep_uninlined_css set")]
#[test_case(CssInliner::options().link_tags(TagHandling::Inline), PRINT_LINK, (true, false); "link_tags set")]
#[test_case(CssInliner::options(), "<style>@media (max-width: 480px) {}</style>", (false, false); "empty media rule")]
#[test_case(CssInliner::options(), "<style>h1 { color: blue; } @charset \"utf-8\";</style>", (false, false); "charset after a rule")]
#[test_case(CssInliner::options(), "<style>@layer base { h1 { color: blue; } }</style>", (false, false); "layer with plain rules")]
#[test_case(CssInliner::options(), "<style>@layer base { @media (max-width: 600px) { h1 { color: red; } } }</style>", (true, false); "media rule in a layer")]
#[test_case(CssInliner::options().media_type("print"), "<style>@media print { h1 { color: red; } }</style>", (false, false); "media rule for the media type")]
#[test_case(CssInliner::options().keep_at_rules(true), MEDIA_STYLE, (false, false); "keep_at_rules true")]
#[test_case(CssInliner::options().keep_at_rules(false), MEDIA_STYLE, (false, false); "keep_at_rules false")]
#[test_case(CssInliner::options().remove_inlined_selectors(true), MEDIA_STYLE, (false, false); "remove_inlined_selectors with media rule")]
#[test_case(CssInliner::options().keep_style_tags(true), MEDIA_STYLE, (false, false); "keep_style_tags with media rule")]
#[test_case(CssInliner::options().inline_style_tags(false), PRINT_STYLE, (false, false); "style tag for print without inlining")]
#[test_case(CssInliner::options().inline_style_tags(false), MEDIA_STYLE, (false, false); "media rule without inlining")]
#[test_case(CssInliner::options().load_remote_stylesheets(false), PRINT_LINK, (false, false); "link tag for print without loading")]
#[test_case(CssInliner::options().keep_style_tags(true), PRINT_STYLE, (false, false); "keep_style_tags with style tag for print")]
#[test_case(CssInliner::options().keep_link_tags(true), PRINT_LINK, (false, false); "keep_link_tags with link tag for print")]
#[test_case(CssInliner::options().keep_at_rules(true), PRINT_LINK, (false, false); "keep_at_rules with link tag for print")]
#[test_case(CssInliner::options(), r#"<style data-css-inline="keep">@media (max-width: 600px) { h1 { color: red; } }</style>"#, (false, false); "style tag marked keep")]
#[test_case(CssInliner::options(), r#"<style media="print" data-css-inline="keep">h1 { color: blue; }</style>"#, (false, false); "style tag for print marked keep")]
#[test_case(CssInliner::options(), r#"<style media="print" data-css-inline="ignore">h1 { color: blue; }</style>"#, (false, false); "ignored style tag for print")]
fn default_changes_of_one_call(options: InlineOptions<'_>, head: &str, expected: (bool, bool)) {
    assert_eq!(default_changes(options, head), expected);
}

#[test_case(MEDIA_STYLE, "", true; "style tag with media rule")]
#[test_case("", "@media (max-width: 600px) { h1 { color: red; } }", false; "media rule in the css argument")]
fn default_changes_of_fragment(fragment: &str, css: &str, expected: bool) {
    let inliner = CssInliner::options()
        .extra_css("@font-face { font-family: X; }")
        .build();
    inliner
        .inline_fragment(&format!("{fragment}<h1>a</h1>"), css)
        .unwrap();
    assert_eq!(
        inliner.default_changes().keep_uninlined_css == Some(KeepUninlinedCss::None),
        expected
    );
}

#[test]
fn default_changes_stay_after_later_calls() {
    let inliner = CssInliner::options().build();
    inliner.inline(&html!(MEDIA_STYLE, "")).unwrap();
    inliner.inline("<h1>a</h1>").unwrap();
    assert_eq!(
        inliner.default_changes().keep_uninlined_css,
        Some(KeepUninlinedCss::None)
    );
}

#[test]
fn default_changes_of_failed_call() {
    let inliner = CssInliner::options().build();
    assert!(inliner
        .inline(r#"<html><head><link rel="stylesheet" href="missing.css"></head></html>"#)
        .is_err());
    assert_eq!(inliner.default_changes(), Default::default());
}
