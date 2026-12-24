#[macro_use]
mod utils;

use css_inline::{CssInliner, KeepUninlinedCss, TemplateSyntax};
use test_case::test_case;

// Most of the following tests are ported to Rust from https://github.com/rennat/pynliner
#[test]
fn identical_element() {
    assert_inlined!(
        style = r#"
        .text-right {
            text-align: right;
        }
        .box {
            border: 1px solid #000;
        }
        "#,
        body = r#"<div class="box"><p>Hello World</p><p class="text-right">Hello World on right</p><p class="text-right">Hello World on right</p></div>"#,
        expected = r#"<div class="box" style="border: 1px solid #000;"><p>Hello World</p><p class="text-right" style="text-align: right;">Hello World on right</p><p class="text-right" style="text-align: right;">Hello World on right</p></div>"#
    )
}

#[test]
fn is_or_prefixed_by() {
    assert_inlined!(
        style = r#"[data-type|="thing"] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    );
    assert_inlined!(
        style = r#"[data-type|="thing"] {color: red;}"#,
        body = r#"<span data-type="thing-1">1</span>"#,
        expected = r#"<span data-type="thing-1" style="color: red;">1</span>"#
    )
}

#[test]
fn contains() {
    assert_inlined!(
        style = r#"[data-type*="i"] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    )
}

#[test]
fn has_class_unicode() {
    assert_inlined!(
        style = r#".тест {color: red}"#,
        body = r#"<span class="тест">1</span>"#,
        expected = r#"<span class="тест" style="color: red;">1</span>"#
    )
}

#[test]
fn has_class_short() {
    assert_inlined!(
        style = r#".t {color: red}"#,
        body = r#"<span class="test">1</span>"#,
        expected = r#"<span class="test">1</span>"#
    )
}

#[test]
fn has_class_multiple() {
    assert_inlined!(
        style = r#".t {color: red}"#,
        body = r#"<span class="t e s t">1</span>"#,
        expected = r#"<span class="t e s t" style="color: red;">1</span>"#
    )
}

#[test]
fn ends_with() {
    assert_inlined!(
        style = r#"[data-type$="ng"] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    )
}
#[test]
fn starts_with() {
    assert_inlined!(
        style = r#"[data-type^="th"] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    )
}
#[test]
fn one_of() {
    assert_inlined!(
        style = r#"[data-type~="thing1"] {color: red;}"#,
        body = r#"<span data-type="thing1 thing2">1</span>"#,
        expected = r#"<span data-type="thing1 thing2" style="color: red;">1</span>"#
    );
    assert_inlined!(
        style = r#"[data-type~="thing2"] {color: red;}"#,
        body = r#"<span data-type="thing1 thing2">1</span>"#,
        expected = r#"<span data-type="thing1 thing2" style="color: red;">1</span>"#
    )
}
#[test]
fn equals() {
    assert_inlined!(
        style = r#"[data-type="thing"] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    );
    assert_inlined!(
        style = r#"[data-type = "thing"] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    )
}
#[test]
fn exists() {
    assert_inlined!(
        style = r#"[data-type] {color: red;}"#,
        body = r#"<span data-type="thing">1</span>"#,
        expected = r#"<span data-type="thing" style="color: red;">1</span>"#
    )
}
#[test]
fn specificity() {
    assert_inlined!(
        style = r#"div,a,b,c,d,e,f,g,h,i,j { color: red; } .foo { color: blue; }"#,
        body = r#"<div class="foo"></div>"#,
        expected = r#"<div class="foo" style="color: blue;"></div>"#
    )
}

#[test]
fn first_child_descendant_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 :first-child { color: red; }"#,
        body = r#"<h1><div><span>Hello World!</span></div><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><div style="color: red;"><span style="color: red;">Hello World!</span></div><p>foo</p><div class="barclass"><span style="color: red;">baz</span>bar</div></h1>"#
    )
}
#[test]
fn last_child_descendant_selector() {
    assert_inlined!(
        style = r#"h1 :last-child { color: red; }"#,
        body = r#"<h1><div><span>Hello World!</span></div></h1>"#,
        expected = r#"<h1><div style="color: red;"><span style="color: red;">Hello World!</span></div></h1>"#
    )
}
#[test]
fn first_child_descendant_selector() {
    assert_inlined!(
        style = r#"h1 :first-child { color: red; }"#,
        body = r#"<h1><div><span>Hello World!</span></div></h1>"#,
        expected = r#"<h1><div style="color: red;"><span style="color: red;">Hello World!</span></div></h1>"#
    )
}
#[test]
fn child_with_first_child_and_unmatched_class_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > .hello:first-child { color: green; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn child_with_first_child_and_class_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > .hello:first-child { color: green; }"#,
        body = r#"<h1><span class="hello">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span class="hello" style="color: green;">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn nested_child_with_first_child_override_selector_complex_dom() {
    assert_inlined!(
        style = r#"div > div > * { color: green; } div > div > :first-child { color: red; }"#,
        body = r#"<div><div><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></div></div>"#,
        expected = r#"<div><div><span style="color: red;">Hello World!</span><p style="color: green;">foo</p><div class="barclass" style="color: green;"><span style="color: red;">baz</span>bar</div></div></div>"#
    )
}
#[test]
fn child_with_first_and_last_child_override_selector() {
    assert_inlined!(
        style = r#"p > * { color: green; } p > :first-child:last-child { color: red; }"#,
        body = r#"<p><span>Hello World!</span></p>"#,
        expected = r#"<p><span style="color: red;">Hello World!</span></p>"#
    )
}
#[test]
fn id_el_child_with_first_child_override_selector_complex_dom() {
    assert_inlined!(
        style = r#"#abc > * { color: green; } #abc > :first-child { color: red; }"#,
        body = r#"<div id="abc"><span class="cde">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></div>"#,
        expected = r#"<div id="abc"><span class="cde" style="color: red;">Hello World!</span><p style="color: green;">foo</p><div class="barclass" style="color: green;"><span>baz</span>bar</div></div>"#
    )
}
#[test]
fn child_with_first_child_override_selector_complex_dom() {
    assert_inlined!(
        style = r#"div > * { color: green; } div > :first-child { color: red; }"#,
        body = r#"<div><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></div>"#,
        expected = r#"<div><span style="color: red;">Hello World!</span><p style="color: green;">foo</p><div class="barclass" style="color: green;"><span style="color: red;">baz</span>bar</div></div>"#
    )
}
#[test]
fn child_follow_by_last_child_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > :last-child { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass" style="color: red;"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn parent_pseudo_selector() {
    assert_inlined!(
        style = r#"span:last-child span { color: red; }"#,
        body = r#"<h1><span><span>Hello World!</span></span></h1>"#,
        expected = r#"<h1><span><span style="color: red;">Hello World!</span></span></h1>"#
    );
    assert_inlined!(
        style = r#"span:last-child > span { color: red; }"#,
        body = r#"<h1><span><span>Hello World!</span></span></h1>"#,
        expected = r#"<h1><span><span style="color: red;">Hello World!</span></span></h1>"#
    );
    assert_inlined!(
        style = r#"span:last-child > span { color: red; }"#,
        body = r#"<h1><span><span>Hello World!</span></span><span>nope</span></h1>"#,
        expected = r#"<h1><span><span>Hello World!</span></span><span>nope</span></h1>"#
    )
}
#[test]
fn multiple_pseudo_selectors() {
    assert_inlined!(
        style = r#"span:first-child:last-child { color: red; }"#,
        body = r#"<h1><span>Hello World!</span></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span></h1>"#
    );
    assert_inlined!(
        style = r#"span:first-child:last-child { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><span>again!</span></h1>"#,
        expected = r#"<h1><span>Hello World!</span><span>again!</span></h1>"#
    )
}
#[test]
fn last_child_selector() {
    assert_inlined!(
        style = r#"h1 > :last-child { color: red; }"#,
        body = r#"<h1><span>Hello World!</span></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span></h1>"#
    )
}
#[test]
fn child_follow_by_first_child_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > :first-child { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn child_follow_by_first_child_selector_with_comments() {
    assert_inlined!(
        style = r#"h1 > :first-child { color: red; }"#,
        body = r#"<h1> <!-- enough said --><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1> <!-- enough said --><span style="color: red;">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn child_follow_by_first_child_selector_with_white_spaces() {
    assert_inlined!(
        style = r#"h1 > :first-child { color: red; }"#,
        body = r#"<h1> <span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1> <span style="color: red;">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}

#[test]
fn child_follow_by_adjacent_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > span + p { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span>Hello World!</span><p style="color: red;">foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}

#[test]
fn unknown_pseudo_selector() {
    assert_inlined!(
        style = r#"h1 > span:css4-selector { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn adjacent_selector() {
    assert_inlined!(
        style = r#"h1 + h2 { color: red; }"#,
        body = r#"<h1>Hello World!</h1><h2>How are you?</h2>"#,
        expected = r#"<h1>Hello World!</h1><h2 style="color: red;">How are you?</h2>"#
    )
}
#[test]
fn child_all_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > * { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span><p style="color: red;">foo</p><div class="barclass" style="color: red;"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn child_selector_complex_dom() {
    assert_inlined!(
        style = r#"h1 > span { color: red; }"#,
        body = r#"<h1><span>Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span><p>foo</p><div class="barclass"><span>baz</span>bar</div></h1>"#
    )
}
#[test]
fn nested_child_selector() {
    assert_inlined!(
        style = r#"div > h1 > span { color: red; }""#,
        body = r#"<div><h1><span>Hello World!</span></h1></div>"#,
        expected = r#"<div><h1><span style="color: red;">Hello World!</span></h1></div>"#
    )
}
#[test]
fn child_selector() {
    assert_inlined!(
        style = r#"h1 > span { color: red; }"#,
        body = r#"<h1><span>Hello World!</span></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span></h1>"#
    )
}
#[test]
fn descendant_selector() {
    assert_inlined!(
        style = r#"h1 span { color: red; }"#,
        body = r#"<h1><span>Hello World!</span></h1>"#,
        expected = r#"<h1><span style="color: red;">Hello World!</span></h1>"#
    )
}
#[test]
fn combination_selector() {
    assert_inlined!(
        style = r#"h1#a.b { color: red; }"#,
        body = r#"<h1 id="a" class="b">Hello World!</h1>"#,
        expected = r#"<h1 class="b" id="a" style="color: red;">Hello World!</h1>"#
    )
}
#[test]
fn conflicting_multiple_class_selector() {
    assert_inlined!(
        style = r#"h1.a.b { color: red; }"#,
        body = r#"<h1 class="a b">Hello World!</h1><h1 class="a">I should not be changed</h1>"#,
        expected = r#"<h1 class="a b" style="color: red;">Hello World!</h1><h1 class="a">I should not be changed</h1>"#
    )
}
#[test]
fn multiple_class_selector() {
    assert_inlined!(
        style = r#"h1.a.b { color: red; }"#,
        body = r#"<h1 class="a b">Hello World!</h1>"#,
        expected = r#"<h1 class="a b" style="color: red;">Hello World!</h1>"#
    )
}
#[test]
fn missing_link_descendant_selector() {
    assert_inlined!(
        style = r#"#a b i { color: red }"#,
        body = r#"<div id="a"><i>x</i></div>"#,
        expected = r#"<div id="a"><i>x</i></div>"#
    )
}

#[test]
fn comma_specificity() {
    assert_inlined!(
        style = r#"i, i { color: red; } i { color: blue; }"#,
        body = r#"<i>howdy</i>"#,
        expected = r#"<i style="color: blue;">howdy</i>"#
    )
}

#[test]
fn overwrite_comma() {
    assert_inlined!(
        style = r#"h1,h2,h3 {color: #000;}"#,
        body = r#"<h1 style="color: #fff">Foo</h1><h3 style="color: #fff">Foo</h3>"#,
        expected = r#"<h1 style="color: #fff">Foo</h1><h3 style="color: #fff">Foo</h3>"#
    )
}

/// Checks a small document and one large enough to use the document indexes.
macro_rules! assert_inlined_any_size {
    (style = $style: expr, body = $body: expr, expected = $expected: expr) => {{
        assert_inlined!(style = $style, body = $body, expected = $expected);
        let padding = format!("<!--{}-->", "x".repeat(1024));
        assert_inlined!(
            style = $style,
            body = format!("{}{}", $body, padding),
            expected = format!("{}{}", $expected, padding)
        );
    }};
}

#[test_case(r".a\ b", "a b", r#"<p class="a b">1</p>"#; "escaped space")]
#[test_case(r".a\20 b", "a b", r#"<p class="a b">1</p>"#; "escaped space code point")]
#[test_case(r".a\9 b", "a\tb", "<p class=\"a\tb\">1</p>"; "escaped tab")]
#[test_case(".a", "a b", r#"<p class="a b" style="color: red;">1</p>"#; "one of several classes")]
#[test_case(".ab", "ab", r#"<p class="ab" style="color: red;">1</p>"#; "single class")]
fn has_class_whitespace(selector: &str, class: &str, expected: &str) {
    assert_inlined_any_size!(
        style = format!("{selector} {{ color: red; }}"),
        body = format!(r#"<p class="{class}">1</p>"#),
        expected = expected
    )
}

#[test]
fn has_descendant() {
    assert_inlined_any_size!(
        style = ".card:has(img) { color: red; }",
        body = r#"<div class="card"><p><img src="a.png"></p></div><div class="card"><p>No image</p></div>"#,
        expected = r#"<div class="card" style="color: red;"><p><img src="a.png"></p></div><div class="card"><p>No image</p></div>"#
    )
}

#[test]
fn has_child() {
    assert_inlined_any_size!(
        style = "div:has(> p) { color: red; }",
        body = r#"<div id="a"><p>Child</p></div><div id="b"><span><p>Grandchild</p></span></div>"#,
        expected = r#"<div id="a" style="color: red;"><p>Child</p></div><div id="b"><span><p>Grandchild</p></span></div>"#
    )
}

#[test]
fn has_next_sibling() {
    assert_inlined_any_size!(
        style = "h1:has(+ p) { color: red; }",
        body = r#"<h1>A</h1><p>Text</p><h1>B</h1><div>Text</div>"#,
        expected = r#"<h1 style="color: red;">A</h1><p>Text</p><h1>B</h1><div>Text</div>"#
    )
}

#[test]
fn has_nested_tables() {
    // HTML parsing inserts `tbody` between `table` and `tr`
    assert_inlined_any_size!(
        style = "td:has(> table > tbody > tr > td p:first-child) { color: red; }",
        body = r#"<table><tr><td id="a"><table><tr><td><p>First</p></td></tr></table></td></tr></table><table><tr><td id="b"><table><tr><td><span>x</span><p>Not first</p></td></tr></table></td></tr></table>"#,
        expected = r#"<table><tbody><tr><td id="a" style="color: red;"><table><tbody><tr><td><p>First</p></td></tr></tbody></table></td></tr></tbody></table><table><tbody><tr><td id="b"><table><tbody><tr><td><span>x</span><p>Not first</p></td></tr></tbody></table></td></tr></tbody></table>"#
    )
}

#[test]
fn has_missing_class() {
    assert_inlined_any_size!(
        style = ".card:has(.missing) { color: red; } .card:not(:has(.missing)) { margin: 0; }",
        body = r#"<div class="card">Text</div>"#,
        expected = r#"<div class="card" style="margin: 0;">Text</div>"#
    )
}

#[test]
fn has_specificity() {
    assert_inlined_any_size!(
        style = "td:has(img) { color: red; } td { color: blue; }",
        body = r#"<table><tr><td><img src="a.png"></td><td>Text</td></tr></table>"#,
        expected = r#"<table><tbody><tr><td style="color: red;"><img src="a.png"></td><td style="color: blue;">Text</td></tr></tbody></table>"#
    )
}

#[test]
fn is_selector_list() {
    assert_inlined_any_size!(
        style = ":is(h1, .title) { color: red; } p:is(.a, .b) span { margin: 0; }",
        body = r#"<h1>A</h1><p class="title">B</p><p class="b"><span>C</span></p><p><span>D</span></p>"#,
        expected = r#"<h1 style="color: red;">A</h1><p class="title" style="color: red;">B</p><p class="b"><span style="margin: 0;">C</span></p><p><span>D</span></p>"#
    )
}

#[test]
fn is_specificity() {
    // `:is()` takes the specificity of its most specific argument
    assert_inlined_any_size!(
        style = ":is(.a, h1) { color: red; } h1 { color: blue; }",
        body = r#"<h1>A</h1>"#,
        expected = r#"<h1 style="color: red;">A</h1>"#
    )
}

#[test]
fn where_zero_specificity() {
    assert_inlined_any_size!(
        style = "h1 { color: blue; } :where(.a, h1) { color: red; margin: 0; }",
        body = r#"<h1 class="a">A</h1>"#,
        expected = r#"<h1 class="a" style="margin: 0;color: blue;">A</h1>"#
    )
}

#[test]
fn nth_child_of_selector() {
    assert_inlined_any_size!(
        style = "li:nth-child(2 of .x) { color: red; }",
        body = r#"<ul><li class="x">A</li><li>B</li><li class="x">C</li></ul>"#,
        expected =
            r#"<ul><li class="x">A</li><li>B</li><li class="x" style="color: red;">C</li></ul>"#
    )
}

#[test]
fn nth_child_of_selector_in_several_rules() {
    assert_inlined_any_size!(
        style = ":is(button, div):nth-last-child(odd of button) { a: 1; } :is(button, div):nth-last-child(odd of :first-of-type) { b: 2; }",
        body = "<button>x</button><div>x</div>",
        expected = r#"<button style="a: 1;">x</button><div style="b: 2;">x</div>"#
    )
}

#[test]
fn has_in_several_rules() {
    let html = r#"<!DOCTYPE html><html><head><style>:has(div){a:1} :has(> div){b:2}</style></head><body><div>x</div></body></html>"#;
    let inlined = css_inline::inline(html).unwrap();
    assert_eq!(
        inlined,
        r#"<!DOCTYPE html><html style="a: 1;"><head></head><body style="a: 1;b: 2;"><div>x</div></body></html>"#
    )
}

#[test]
fn has_nested_is_ignored() {
    // `:has()` inside `:has()` is invalid CSS, so only that rule is skipped
    assert_inlined_any_size!(
        style = "div:has(p:has(span)) { color: red; } div { margin: 0; }",
        body = r#"<div><p><span>Text</span></p></div>"#,
        expected = r#"<div style="margin: 0;"><p><span>Text</span></p></div>"#
    )
}

#[test]
fn has_with_text_nodes() {
    // Whitespace, text, and comments before the first child element
    assert_inlined_any_size!(
        style = "table:has(td) { color: red; } div:has(> p) { margin: 0; }",
        body = "<table>\n  <tr>\n    <td>Cell</td>\n  </tr>\n</table>\n<div>\n  Text <!-- note -->\n  <p>Child</p>\n</div>",
        expected = "<table style=\"color: red;\">\n  <tbody><tr>\n    <td>Cell</td>\n  </tr>\n</tbody></table>\n<div style=\"margin: 0;\">\n  Text <!-- note -->\n  <p>Child</p>\n</div>"
    )
}

#[test_case(
    "p:first-of-type { color: red; }",
    r#"<div><span>A</span><p>B</p><p>C</p></div>"#,
    r#"<div><span>A</span><p style="color: red;">B</p><p>C</p></div>"#;
    "first of type"
)]
#[test_case(
    "p:nth-last-of-type(2) { color: red; }",
    r#"<div><p>A</p><p>B</p><span>C</span><p>D</p></div>"#,
    r#"<div><p>A</p><p style="color: red;">B</p><span>C</span><p>D</p></div>"#;
    "nth last of type"
)]
#[test_case(
    "div:empty { color: red; }",
    r#"<div></div><div><!-- note --></div><div><span></span></div><div>Text</div>"#,
    r#"<div style="color: red;"></div><div style="color: red;"><!-- note --></div><div><span></span></div><div>Text</div>"#;
    "empty"
)]
#[test_case(
    "div:empty { color: red; }",
    r#"<div></div><div>Longer than a few characters</div>"#,
    r#"<div style="color: red;"></div><div>Longer than a few characters</div>"#;
    "empty with longer text"
)]
#[test_case(
    r#"[*|lang="en"] { color: red; }"#,
    r#"<p lang="en">A</p><p lang="de">B</p><p>C</p>"#,
    r#"<p lang="en" style="color: red;">A</p><p lang="de">B</p><p>C</p>"#;
    "attribute in any namespace"
)]
#[test_case(
    "*|p { color: red; } |span { color: blue; }",
    "<p>A</p><span>B</span>",
    r#"<p style="color: red;">A</p><span>B</span>"#;
    "element namespace"
)]
#[test_case(
    r#"[class=""] { color: red; } .a { margin: 0; }"#,
    r#"<p class="">A</p><p class=" ">B</p><p class="a">C</p>"#,
    r#"<p class="" style="color: red;">A</p><p class=" ">B</p><p class="a" style="margin: 0;">C</p>"#;
    "empty class attribute"
)]
fn structural_and_namespace_selectors(style: &str, body: &str, expected: &str) {
    assert_inlined!(style = style, body = body, expected = expected);
}

#[test]
fn escaped_type_selector() {
    assert_inlined_any_size!(
        style = r"h\31 { color: red; }",
        body = "<h1>A</h1><h2>B</h2>",
        expected = r#"<h1 style="color: red;">A</h1><h2>B</h2>"#
    )
}

#[test_case("<!DOCTYPE html>", 0; "doctype small")]
#[test_case("<!DOCTYPE html>", 1024; "doctype large")]
#[test_case("<!-- before -->", 0; "comment small")]
#[test_case("<!-- before -->", 1024; "comment large")]
fn root_among_other_document_children(before: &str, padding: usize) {
    let padding = "x".repeat(padding);
    let html = format!(
        "{before}<html><head><style>:root {{ color: red; }}</style></head><body><!--{padding}--><p>A</p></body></html><!-- after -->"
    );
    assert_eq!(
        css_inline::inline(&html).unwrap(),
        format!(
            r#"{before}<html style="color: red;"><head></head><body><!--{padding}--><p>A</p></body></html><!-- after -->"#
        )
    );
}

#[test]
fn svg_style_split_by_template_code() {
    let inlined = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::None)
        .template_syntax([TemplateSyntax::Jinja])
        .build()
        .inline(&html!(
            r#"<svg><style>.a { color: red; } {{ css }} .b { color: blue; }</style></svg><p class="a">A</p><p class="b">B</p>"#
        ))
        .unwrap();
    assert_eq!(
        inlined,
        html!(
            r#"<svg></svg><p class="a" style="color: red;">A</p><p class="b" style="color: blue;">B</p>"#
        )
    );
}
