#[macro_export]
macro_rules! html {
    ($style: expr, $body: expr) => {
        format!(
            r#"<html><head><style>{}</style></head><body>{}</body></html>"#,
            $style, $body
        )
    };
    ($body: expr) => {
        format!(r#"<html><head></head><body>{}</body></html>"#, $body)
    };
}

#[macro_export]
macro_rules! assert_inlined {
    (style = $style: expr, body = $body: expr, expected = $expected: expr) => {{
        let html = html!($style, $body);
        let inlined = css_inline::CssInliner::options()
            .keep_uninlined_css(css_inline::KeepUninlinedCss::None)
            .build()
            .inline(&html)
            .unwrap();
        assert_eq!(inlined, html!($expected))
    }};
}
