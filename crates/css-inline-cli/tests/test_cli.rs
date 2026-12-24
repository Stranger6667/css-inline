use assert_cmd::{cargo::cargo_bin_cmd, Command};

fn css_inline() -> Command {
    cargo_bin_cmd!("css-inline")
}

pub mod tests {
    use super::css_inline;
    use std::fs;
    use test_case::test_case;

    /// `ErrorKind::NotFound` rendered the way the current platform words it.
    fn not_found_message() -> String {
        std::io::Error::from_raw_os_error(2).to_string()
    }

    #[test]
    fn success() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--output-filename-prefix=inlined.success.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.success.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \
        \n    \
        \n    \
        \n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\" style=\"color: #ffffff;\">Test</a>\n\
        <h1 style=\"text-decoration: none;color: blue;\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    fn keep_uninlined_css_all() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--keep-uninlined-css=all")
            .arg("--output-filename-prefix=inlined.keep-uninlined-css-all.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content =
            fs::read_to_string("tests/inlined.keep-uninlined-css-all.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \n    \n    \n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\" style=\"color: #ffffff;\">Test</a>\n\
        <h1 style=\"text-decoration: none;color: blue;\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    fn keep_uninlined_css_at_rules() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--keep-uninlined-css=at_rules")
            .arg("--output-filename-prefix=inlined.keep-uninlined-css-at-rules.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content =
            fs::read_to_string("tests/inlined.keep-uninlined-css-at-rules.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \n    \n    \n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\" style=\"color: #ffffff;\">Test</a>\n\
        <h1 style=\"text-decoration: none;color: blue;\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    fn minify_css() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--minify-css")
            .arg("--output-filename-prefix=inlined.minify-css.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.minify-css.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \n    \n    \n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\" style=\"color:#ffffff\">Test</a>\n\
        <h1 style=\"text-decoration:none;color:blue\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    fn resolve_css_variables() {
        css_inline()
            .arg("--resolve-css-variables")
            .write_stdin(r#"<html><head><style>:root{--c:red} p{color:var(--c)}</style></head><body><p style="--m: 1px; margin: var(--m)">x</p></body></html>"#)
            .assert()
            .success()
            .stdout("<html><head></head><body><p style=\"color: red;margin: 1px\">x</p></body></html>");
    }

    #[test]
    fn resolve_css_variables_in_file() {
        css_inline()
            .arg("tests/variables.html")
            .arg("--resolve-css-variables")
            .arg("--output-filename-prefix=inlined.resolve-css-variables.")
            .assert()
            .success()
            .stdout("tests/variables.html: SUCCESS\n");
        let content =
            fs::read_to_string("tests/inlined.resolve-css-variables.variables.html").unwrap();
        assert_eq!(
            content,
            "<html><head></head><body><p style=\"color: #00c;padding: 4px calc(4px * 2);margin: 0\">x</p><p style=\"color: #c00;padding: 4px calc(4px * 2);\">y</p>\n</body></html>"
        );
    }

    #[test]
    fn css_to_attributes_dimensions() {
        css_inline()
            .arg("--css-to-attributes")
            .write_stdin(r#"<html><head><style>img { width: 100px; height: 50px; }</style></head><body><img src="a.png"></body></html>"#)
            .assert()
            .success()
            .stdout(r#"<html><head></head><body><img width="100" height="50" src="a.png" style="width: 100px;height: 50px;"></body></html>"#);
    }

    #[test]
    fn css_to_attributes() {
        css_inline()
            .arg("--css-to-attributes")
            .write_stdin(r##"<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head><body><table><tr><td>a</td></tr></table></body></html>"##)
            .assert()
            .success()
            .stdout(r##"<html><head></head><body><table align="center" style="margin: 0 auto;"><tbody><tr><td bgcolor="#ff0000" style="background-color: #ff0000;">a</td></tr></tbody></table></body></html>"##);
    }

    #[test]
    fn default_output_filename_prefix() {
        css_inline()
            .arg("tests/variables.html")
            .assert()
            .success()
            .stdout("tests/variables.html: SUCCESS\n");
        assert!(fs::metadata("tests/inlined.variables.html").is_ok());
    }

    #[test]
    fn style_tags_remove() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--style-tags=remove")
            .arg("--output-filename-prefix=inlined.style-tags-remove.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.style-tags-remove.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \n    \n    \n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\">Test</a>\n\
        <h1 style=\"color: blue;\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    fn link_tags_remove() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=remove")
            .arg("--output-filename-prefix=inlined.link-tags-remove.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.link-tags-remove.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \n    \n    \n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\" style=\"color: #ffffff;\">Test</a>\n\
        <h1 style=\"text-decoration: none;\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    fn link_tags_inline() {
        css_inline()
            .arg("--link-tags=inline")
            .arg("--base-url=file://tests/")
            .write_stdin(r#"<html><head><link href="external.css" rel="stylesheet"></head><body><h1>Hello world!</h1></body></html>"#)
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: blue;\">Hello world!</h1></body></html>");
    }

    #[test]
    fn base_url_overrides_file_directory() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--base-url=file://src/")
            .arg("--output-filename-prefix=inlined.base-url-override.")
            .assert()
            .failure()
            .stderr("Filename: tests/example.html\nStatus: ERROR\nDetails: Missing stylesheet file: src/external.css\n");
    }

    #[test]
    fn cache_valid() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=inline")
            .arg("--output-filename-prefix=inlined.cache-valid.")
            .arg("--cache-size=6")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
    }

    #[test]
    fn cache_invalid() {
        css_inline()
            .arg("tests/example.html")
            .arg("--output-filename-prefix=inlined.cache-valid.")
            .arg("--cache-size=0")
            .assert()
            .failure()
            .stderr("ERROR: Cache size must be an integer greater than zero\n");
    }

    #[test]
    fn wrong_base_url() {
        css_inline()
            .arg("--base-url=https://:::::")
            .write_stdin(r#"<html><head><link href="external.css" rel="stylesheet"></head><body><h1>Hello world!</h1></body></html>"#)
            .assert()
            .failure()
            .stderr("Status: ERROR\nDetails: empty host\n");
    }

    #[test]
    fn extra_css_file() {
        css_inline()
            .arg("tests/example.html")
            .arg("--extra-css-file=tests/extra.css")
            .arg("--output-filename-prefix=inlined.extra-css.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");

        let content = fs::read_to_string("tests/inlined.extra-css.example.html").unwrap();
        assert!(
            content.contains(r#"style="color: #ffffff;background: red;""#),
            "inlined output did not include extra-css rules:\n{content}"
        );
    }

    #[test]
    fn extra_css_files_with_byte_order_mark() {
        css_inline()
            .arg("--extra-css=h1 { margin: 0; }")
            .arg("--extra-css-file=tests/byte-order-mark.css")
            .write_stdin("<html><head></head><body><h1>A</h1></body></html>")
            .assert()
            .success()
            .stdout(r#"<html><head></head><body><h1 style="margin: 0;color: green;">A</h1></body></html>"#);
    }

    #[test]
    fn empty_extra_css_file() {
        css_inline()
            .arg("--extra-css-file=tests/empty.css")
            .write_stdin("<html><head><style>h1 { color: red; }</style></head><body><h1>A</h1></body></html>")
            .assert()
            .success()
            .stdout(r#"<html><head></head><body><h1 style="color: red;">A</h1></body></html>"#);
    }

    #[test]
    fn extra_css_file_not_found() {
        css_inline()
            .arg("tests/example.html")
            .arg("--extra-css-file=tests/nonexistent.css")
            .assert()
            .failure()
            .stderr(format!(
                "Status: ERROR\n\
                 Details: Failed to read CSS file 'tests/nonexistent.css': {}\n",
                not_found_message()
            ));
    }

    #[test]
    fn multiple_files_with_one_missing() {
        let _ = fs::remove_file("tests/inlined.multiple.example.html");
        css_inline()
            .arg("tests/example.html")
            .arg("tests/missing.html")
            .arg("--output-filename-prefix=inlined.multiple.")
            .assert()
            .code(1)
            .stdout("tests/example.html: SUCCESS\n")
            .stderr(format!(
                "Filename: tests/missing.html\nStatus: ERROR\nDetails: {}\n",
                not_found_message()
            ));
        assert!(fs::metadata("tests/inlined.multiple.example.html").is_ok());
    }

    #[test]
    fn extra_css() {
        css_inline()
            .arg("tests/example.html")
            .arg("--extra-css=.test-class { background: green; }")
            .arg("--output-filename-prefix=inlined.extra-css-cli.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");

        let content = fs::read_to_string("tests/inlined.extra-css-cli.example.html").unwrap();
        assert!(
            content.contains(r#"style="color: #ffffff;background: green;""#),
            "expected inline background from --extra-css but got:\n{content}",
        );
    }

    #[test]
    fn media_type() {
        css_inline()
            .arg("--media-type")
            .arg("print")
            .arg("--keep-uninlined-css=none")
            .write_stdin("<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>x</h1></body></html>")
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: red;\">x</h1></body></html>");
    }

    #[test]
    fn not_found() {
        css_inline()
            .arg("unknown.html")
            .assert()
            .failure()
            .stderr(format!(
                "Filename: unknown.html\nStatus: ERROR\nDetails: {}\n",
                not_found_message()
            ));
    }

    #[test]
    fn missing_stylesheet() {
        css_inline()
            .arg("--link-tags=inline")
            .arg("--base-url=file://tests/")
            .write_stdin(r#"<html><head><link href="missing.css" rel="stylesheet"></head><body></body></html>"#)
            .assert()
            .failure()
            .stderr("Status: ERROR\nDetails: Missing stylesheet file: tests/missing.css\n");
    }

    #[test]
    fn missing_stylesheet_in_file() {
        let _ = fs::remove_file("tests/inlined.missing-stylesheet.html");
        css_inline()
            .arg("--link-tags=inline")
            .arg("--base-url=file://tests/")
            .arg("tests/missing-stylesheet.html")
            .assert()
            .failure()
            .stderr(
                "Filename: tests/missing-stylesheet.html\nStatus: ERROR\nDetails: Missing stylesheet file: tests/missing.css\n",
            );
        assert!(fs::metadata("tests/inlined.missing-stylesheet.html").is_err());
    }

    #[test]
    fn stdin() {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 {background-color: blue;}</style></head><body><h1>Hello world!</h1></body></html>"#)
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"background-color: blue;\">Hello world!</h1></body></html>");
    }

    #[test]
    fn stdin_keeps_trailing_whitespace() {
        css_inline()
            .write_stdin("<html><body><textarea>x\n\n")
            .assert()
            .success()
            .stdout("<html><head></head><body><textarea>x\n\n</textarea></body></html>");
    }

    #[test_case("--help", "css-inline inlines CSS into HTML")]
    #[test_case("-h", "css-inline inlines CSS into HTML")]
    #[test_case("--version", "css-inline")]
    #[test_case("-v", "css-inline")]
    #[test_case("-V", "css-inline")]
    fn args(arg: &str, expected: &str) {
        let stdout = css_inline().arg(arg).assert().success().to_string();
        assert!(stdout.contains(expected), "{}", stdout);
    }

    #[test]
    fn flag_requires_value_but_none_provided() {
        css_inline()
            .arg("--base-url")
            .assert()
            .failure()
            .stderr("Error parsing arguments: missing argument for option '--base-url'\n");
    }

    #[test]
    fn invalid_multi_character_short_flag() {
        css_inline()
            .arg("-abc")
            .assert()
            .failure()
            .stderr("Error parsing arguments: invalid option '-a'\n");
    }

    #[test]
    fn end_of_options_marker() {
        css_inline()
            .arg("--output-filename-prefix=inlined.end-of-options.")
            .arg("--")
            .arg("tests/example.html")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
    }

    #[test]
    fn flag_after_end_of_options_marker_is_path() {
        css_inline()
            .arg("--")
            .arg("--keep-style-tags")
            .assert()
            .failure()
            .stderr(format!(
                "Filename: --keep-style-tags\nStatus: ERROR\nDetails: {}\n",
                not_found_message()
            ));
    }

    #[test_case(&["--unknown-flag"]; "unknown long")]
    #[test_case(&["-b"]; "unknown short")]
    #[test_case(&["--base-url"]; "missing value")]
    #[test_case(&["--minify-css=true"]; "unexpected value")]
    #[test_case(&["--keep-classes=invalid"]; "invalid value")]
    fn usage_error_exit_code(args: &[&str]) {
        css_inline().args(args).assert().code(2);
    }

    #[test]
    fn link_tags_keep_in_file() {
        css_inline()
            .arg("tests/example.html")
            .arg("--link-tags=keep")
            .arg("--output-filename-prefix=inlined.link-tags-keep.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
    }

    #[test]
    fn keep_all_uninlined_css_in_place() {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>"#)
            .arg("--keep-uninlined-css=all")
            .assert()
            .success()
            .stdout("<html><head><style>h2 { color: red; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>");
    }

    #[test_case("keep", r#"<html><head><style>h1 { color: blue; } h1:hover { color: red; }</style></head><body><h1>T</h1></body></html>"#; "keep")]
    #[test_case("remove", "<html><head></head><body><h1>T</h1></body></html>"; "remove")]
    #[test_case("inline", r#"<html><head></head><body><h1 style="color: blue;">T</h1></body></html>"#; "inline")]
    fn style_tags(value: &str, expected: &str) {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 { color: blue; } h1:hover { color: red; }</style></head><body><h1>T</h1></body></html>"#)
            .arg(format!("--style-tags={value}"))
            .assert()
            .success()
            .stdout(expected.to_string());
    }

    #[test_case("keep", r#"<html><head><link rel="stylesheet" href="missing.css"></head><body><h1>T</h1></body></html>"#; "keep")]
    #[test_case("remove", "<html><head></head><body><h1>T</h1></body></html>"; "remove")]
    fn link_tags(value: &str, expected: &str) {
        css_inline()
            .write_stdin(r#"<html><head><link rel="stylesheet" href="missing.css"></head><body><h1>T</h1></body></html>"#)
            .arg(format!("--link-tags={value}"))
            .assert()
            .success()
            .stdout(expected.to_string());
    }

    #[test]
    fn defaults() {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style><link rel="stylesheet" href="missing.css"></head><body><h1>T</h1></body></html>"#)
            .assert()
            .success()
            .stdout(r#"<html><head><style>@media (max-width: 600px) { h1 { color: red; } }</style><link rel="stylesheet" href="missing.css"></head><body><h1 style="color: blue;">T</h1></body></html>"#);
    }

    #[test]
    fn defaults_in_file() {
        let _ = fs::remove_file("tests/inlined.defaults.missing-stylesheet.html");
        css_inline()
            .arg("tests/missing-stylesheet.html")
            .arg("--output-filename-prefix=inlined.defaults.")
            .assert()
            .success()
            .stdout("tests/missing-stylesheet.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.defaults.missing-stylesheet.html").unwrap();
        assert!(content.contains(r#"<link href="missing.css" rel="stylesheet">"#));
    }

    #[test_case("--base-url=file://tests/", "base_url", None)]
    #[test_case("--base-url=file://tests/", "base_url", Some("keep"))]
    #[test_case("--base-url=file://tests/", "base_url", Some("remove"))]
    #[test_case("--cache-size=1", "cache", None)]
    #[test_case("--cache-size=1", "cache", Some("keep"))]
    #[test_case("--cache-size=1", "cache", Some("remove"))]
    fn unused_loading_option(flag: &str, option: &str, link_tags: Option<&str>) {
        let mut command = css_inline();
        command.arg(flag);
        if let Some(link_tags) = link_tags {
            command.arg(format!("--link-tags={link_tags}"));
        }
        command
            .write_stdin(r#"<html><head><link href="external.css" rel="stylesheet"></head><body></body></html>"#)
            .assert()
            .code(1)
            .stderr(format!("Status: ERROR\nDetails: `{option}` is used only with `link_tags=\"inline\"`: set `link_tags=\"inline\"` or remove it\n"));
    }

    #[test]
    fn unused_loading_options_in_file() {
        css_inline()
            .arg("tests/example.html")
            .arg("--base-url=file://tests/")
            .arg("--cache-size=1")
            .arg("--output-filename-prefix=inlined.unused-loading-options.")
            .assert()
            .code(1)
            .stderr("Filename: tests/example.html\nStatus: ERROR\nDetails: `base_url` and `cache` are used only with `link_tags=\"inline\"`: set `link_tags=\"inline\"` or remove them\n");
    }

    #[test_case("style-tags")]
    #[test_case("link-tags")]
    fn unknown_tag_handling(flag: &str) {
        css_inline()
            .arg(format!("--{flag}=drop"))
            .assert()
            .code(2)
            .stderr(format!("Failed to parse value 'drop' for flag '{flag}': unknown tag handling `drop`, expected one of: keep, remove, inline\n"));
    }

    #[test_case("none", r#"<html><head></head><body><h1 style="color: blue;">T</h1></body></html>"#; "none")]
    #[test_case("at_rules", r#"<html><head><style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style></head><body><h1 style="color: blue;">T</h1></body></html>"#; "at_rules")]
    #[test_case("used", r#"<html><head><style>h1:hover { color: red; }
@media (max-width: 600px) { h1 { color: red; } }</style></head><body><h1 style="color: blue;">T</h1></body></html>"#; "used")]
    fn keep_uninlined_css(value: &str, expected: &str) {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 { color: blue; } h1:hover { color: red; } .unused { color: red; } @media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style></head><body><h1>T</h1></body></html>"#)
            .arg(format!("--keep-uninlined-css={value}"))
            .assert()
            .success()
            .stdout(expected.to_string());
    }

    #[test]
    fn unknown_keep_uninlined_css() {
        css_inline()
            .arg("--keep-uninlined-css=some")
            .assert()
            .code(2)
            .stderr("Failed to parse value 'some' for flag 'keep-uninlined-css': unknown keep_uninlined_css value `some`, expected one of: none, at_rules, used_at_rules, all, used\n");
    }

    #[test]
    fn keep_classes() {
        css_inline()
            .write_stdin(r#"<html><head><style>.a { color: blue; }</style></head><body><h1 class="a">Test</h1></body></html>"#)
            .arg("--keep-classes=false")
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>");
    }

    #[test]
    fn keep_ids() {
        css_inline()
            .write_stdin(r#"<html><head><style>#a { color: blue; }</style></head><body><h1 id="a">Test</h1></body></html>"#)
            .arg("--keep-ids=false")
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>");
    }

    #[test]
    fn keep_important() {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>"#)
            .arg("--keep-important=false")
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: blue;\">T</h1></body></html>");
    }

    #[test]
    fn rewrite_urls_against() {
        css_inline()
            .write_stdin(r#"<html><head></head><body><a href="page.html"><img src="/logo.png"></a></body></html>"#)
            .arg("--rewrite-urls-against=https://example.com/mail/")
            .assert()
            .success()
            .stdout(r#"<html><head></head><body><a href="https://example.com/mail/page.html"><img src="https://example.com/logo.png"></a></body></html>"#);
    }

    #[test_case("mail/", "relative URL without a base"; "relative")]
    #[test_case("mailto:user@example.com", "relative URL with a cannot-be-a-base base"; "cannot be a base")]
    fn invalid_rewrite_urls_against(url: &str, message: &str) {
        css_inline()
            .write_stdin("<html><head></head><body></body></html>")
            .arg(format!("--rewrite-urls-against={url}"))
            .assert()
            .failure()
            .stderr(format!("Status: ERROR\nDetails: {message}\n"));
    }

    #[test]
    fn keep_used_at_rules() {
        css_inline()
            .write_stdin(r#"<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>"#)
            .arg("--keep-uninlined-css=used_at_rules")
            .assert()
            .success()
            .stdout("<html><head><style>@media print { h1 { color: blue; } }</style></head><body><h1>Test</h1></body></html>");
    }

    #[test]
    fn unknown_short_flag() {
        css_inline()
            .arg("-b")
            .assert()
            .failure()
            .stderr("Error parsing arguments: invalid option '-b'\n");
    }

    #[test]
    fn unknown_boolean_flag() {
        css_inline()
            .arg("--unknown-flag")
            .assert()
            .failure()
            .stderr("Error parsing arguments: invalid option '--unknown-flag'\n");
    }

    #[test]
    fn unknown_flag_with_value() {
        css_inline()
            .arg("--unknown-flag=value")
            .assert()
            .failure()
            .stderr("Error parsing arguments: invalid option '--unknown-flag'\n");
    }

    #[test_case(&["--inline-style-tags"], "--inline-style-tags", "`--style-tags`"; "inline style tags")]
    #[test_case(&["--inline-style-tags=false"], "--inline-style-tags", "`--style-tags`"; "inline style tags with value")]
    #[test_case(&["--inline-style-tags", "false"], "--inline-style-tags", "`--style-tags`"; "inline style tags with separate value")]
    #[test_case(&["--keep-style-tags"], "--keep-style-tags", "`--style-tags=keep`, or `--keep-uninlined-css=all` with inlining"; "keep style tags")]
    #[test_case(&["--keep-link-tags"], "--keep-link-tags", "`--link-tags=keep`"; "keep link tags")]
    #[test_case(&["--keep-at-rules"], "--keep-at-rules", "`--keep-uninlined-css=at_rules`"; "keep at rules")]
    #[test_case(&["--load-remote-stylesheets"], "--load-remote-stylesheets", "`--link-tags`"; "load remote stylesheets")]
    #[test_case(&["--load-remote-stylesheets=false"], "--load-remote-stylesheets", "`--link-tags`"; "load remote stylesheets with value")]
    #[test_case(&["--remove-inlined-selectors"], "--remove-inlined-selectors", "`--keep-uninlined-css=all`"; "remove inlined selectors")]
    #[test_case(&["--remove-unused-at-rules"], "--remove-unused-at-rules", "`--keep-uninlined-css=used_at_rules` or `--keep-uninlined-css=used`"; "remove unused at rules")]
    #[test_case(&["--apply-width-attributes"], "--apply-width-attributes", "`--css-to-attributes`"; "apply width attributes")]
    #[test_case(&["--apply-height-attributes"], "--apply-height-attributes", "`--css-to-attributes`"; "apply height attributes")]
    fn removed_flag(args: &[&str], flag: &str, replacement: &str) {
        css_inline()
            .args(args)
            .write_stdin("<h1>a</h1>")
            .assert()
            .code(2)
            .stdout("")
            .stderr(format!(
                "Error parsing arguments: `{flag}` was removed; use {replacement}\n"
            ));
    }

    #[test]
    fn invalid_boolean_value_for_flag() {
        css_inline()
            .arg("--keep-classes=invalid")
            .assert()
            .failure()
            .stderr("Failed to parse value 'invalid' for flag 'keep-classes': provided string was not `true` or `false`\n");
    }

    #[test]
    fn invalid_numeric_value_for_cache_size() {
        css_inline()
        .arg("--cache-size=invalid")
        .assert()
        .failure()
        .stderr("Failed to parse value 'invalid' for flag 'cache-size': invalid digit found in string\n");
    }

    #[test_case(&["--template-syntax", "jinja", "--template-syntax", "erb"], "<table>{% for r in rows %}<tr><td><%= r %></td></tr>{% endfor %}</table>", r#"<table>{% for r in rows %}<tbody><tr><td style="color: red;"><%= r %></td></tr>{% endfor %}</tbody></table>"#; "presets")]
    #[test_case(&["--template-delimiters", "{", "}"], "<table>{foreach $rows as $r}<tr><td>{$r}</td></tr>{/foreach}</table>", r#"<table>{foreach $rows as $r}<tbody><tr><td style="color: red;">{$r}</td></tr>{/foreach}</tbody></table>"#; "custom delimiters")]
    fn template_syntax(flags: &[&str], body: &str, expected: &str) {
        css_inline()
            .args(flags)
            .write_stdin(format!(
                "<html><head><style>td{{color:red}}</style></head><body>{body}</body></html>"
            ))
            .assert()
            .success()
            .stdout(format!("<html><head></head><body>{expected}</body></html>"));
    }

    #[test]
    fn template_syntax_invalid() {
        css_inline()
            .args(["--template-syntax", "django"])
            .assert()
            .failure()
            .stderr("Failed to parse value 'django' for flag 'template-syntax': unknown template syntax `django`, expected one of: handlebars, jinja, erb, php, blade, freemarker\n");
    }
}
