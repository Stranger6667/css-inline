use assert_cmd::{cargo::cargo_bin_cmd, Command};

fn css_inline() -> Command {
    let mut command = cargo_bin_cmd!("css-inline");
    command.env_remove("CSS_INLINE_OFFLINE");
    command
}

#[cfg(feature = "cli")]
pub mod tests {
    use super::css_inline;
    use std::fs;
    use test_case::test_case;

    /// `ErrorKind::NotFound` rendered the way the current platform words it.
    fn not_found_message() -> String {
        std::io::Error::from_raw_os_error(2).to_string()
    }

    #[test]
    #[cfg(feature = "file")]
    fn success() {
        css_inline()
            .arg("tests/example.html")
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
    #[cfg(feature = "file")]
    fn keep_style_tags() {
        css_inline()
            .arg("tests/example.html")
            .arg("--keep-style-tags")
            .arg("--output-filename-prefix=inlined.keep-style-tags.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.keep-style-tags.example.html").unwrap();
        assert_eq!(
            content,
            "<html><head>\n    \n    \
        <style>\n        h1 {\n            text-decoration: none;\n        }\n    </style>\n    \
        <style>\n        .test-class {\n            color: #ffffff;\n        }\n\n        a {\n            color: #17bebb;\n        }\n    </style>\n\
        </head>\n\
        <body>\n\
        <a class=\"test-class\" href=\"https://example.com\" style=\"color: #ffffff;\">Test</a>\n\
        <h1 style=\"text-decoration: none;color: blue;\">Test</h1>\n\n\n\
        </body></html>"
        )
    }

    #[test]
    #[cfg(feature = "file")]
    fn keep_at_rules() {
        css_inline()
            .arg("tests/example.html")
            .arg("--keep-at-rules")
            .arg("--output-filename-prefix=inlined.keep-at-rules.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.keep-at-rules.example.html").unwrap();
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
    #[cfg(feature = "file")]
    fn minify_css() {
        css_inline()
            .arg("tests/example.html")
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
    #[cfg(feature = "file")]
    fn dont_inline_styles() {
        css_inline()
            .arg("tests/example.html")
            .arg("--inline-style-tags=false")
            .arg("--output-filename-prefix=inlined.dont-inline-styles.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content = fs::read_to_string("tests/inlined.dont-inline-styles.example.html").unwrap();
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
    fn no_remote_stylesheets() {
        css_inline()
            .arg("tests/example.html")
            .arg("--load-remote-stylesheets=false")
            .arg("--output-filename-prefix=inlined.no-remote-stylesheets.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
        let content =
            fs::read_to_string("tests/inlined.no-remote-stylesheets.example.html").unwrap();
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

    #[cfg(feature = "file")]
    #[test_case(&[]; "default")]
    #[test_case(&["--load-remote-stylesheets"]; "bare")]
    #[test_case(&["--load-remote-stylesheets=true"]; "explicit true")]
    fn load_remote_stylesheets(flags: &[&str]) {
        css_inline()
            .args(flags)
            .arg("--base-url=file://tests/")
            .write_stdin(r#"<html><head><link href="external.css" rel="stylesheet"></head><body><h1>Hello world!</h1></body></html>"#)
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: blue;\">Hello world!</h1></body></html>");
    }

    #[test_case(&["--offline"], None; "flag")]
    #[test_case(&[], Some("1"); "env one")]
    #[test_case(&[], Some("true"); "env true")]
    #[test_case(&["--offline"], Some("false"); "flag overrides env")]
    fn offline_rejects_remote_stylesheets(flags: &[&str], env: Option<&str>) {
        let mut command = css_inline();
        if let Some(value) = env {
            command.env("CSS_INLINE_OFFLINE", value);
        }
        command
            .args(flags)
            .write_stdin(r#"<html><head><link href="http://127.0.0.1:1234/external.css" rel="stylesheet"></head><body><h1>Hello world!</h1></body></html>"#)
            .assert()
            .failure()
            .stderr("Status: ERROR\nDetails: `http://127.0.0.1:1234/external.css` is not in the stylesheet cache and offline mode is enabled; disable offline mode to fetch it\n");
    }

    #[cfg(feature = "file")]
    #[test_case(&["--offline"], None; "flag")]
    #[test_case(&[], Some("0"); "env zero")]
    fn offline_loads_local_stylesheets(flags: &[&str], env: Option<&str>) {
        let mut command = css_inline();
        if let Some(value) = env {
            command.env("CSS_INLINE_OFFLINE", value);
        }
        command
            .args(flags)
            .arg("--base-url=file://tests/")
            .write_stdin(r#"<html><head><link href="external.css" rel="stylesheet"></head><body><h1>Hello world!</h1></body></html>"#)
            .assert()
            .success()
            .stdout("<html><head></head><body><h1 style=\"color: blue;\">Hello world!</h1></body></html>");
    }

    #[test]
    fn invalid_offline_env_value() {
        css_inline()
            .env("CSS_INLINE_OFFLINE", "maybe")
            .write_stdin("<html></html>")
            .assert()
            .code(2)
            .stderr("Failed to parse value 'maybe' for environment variable 'CSS_INLINE_OFFLINE': expected one of `1`, `true`, `yes`, `on`, `0`, `false`, `no`, `off`\n");
    }

    #[test]
    #[cfg(feature = "file")]
    fn base_url_overrides_file_directory() {
        css_inline()
            .arg("tests/example.html")
            .arg("--base-url=file://src/")
            .arg("--output-filename-prefix=inlined.base-url-override.")
            .assert()
            .failure()
            .stderr("Filename: tests/example.html\nStatus: ERROR\nDetails: Missing stylesheet file: src/external.css\n");
    }

    #[test]
    #[cfg(all(feature = "file", feature = "stylesheet-cache"))]
    fn cache_valid() {
        css_inline()
            .arg("tests/example.html")
            .arg("--output-filename-prefix=inlined.cache-valid.")
            .arg("--cache-size=6")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
    }

    #[test]
    #[cfg(feature = "stylesheet-cache")]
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
    #[cfg(feature = "file")]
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
    #[cfg(feature = "file")]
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
    #[cfg(feature = "file")]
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
    #[cfg(feature = "file")]
    fn missing_stylesheet() {
        css_inline()
            .arg("--load-remote-stylesheets")
            .arg("--base-url=file://tests/")
            .write_stdin(r#"<html><head><link href="missing.css" rel="stylesheet"></head><body></body></html>"#)
            .assert()
            .failure()
            .stderr("Status: ERROR\nDetails: Missing stylesheet file: tests/missing.css\n");
    }

    #[test]
    #[cfg(feature = "file")]
    fn missing_stylesheet_in_file() {
        let _ = fs::remove_file("tests/inlined.missing-stylesheet.html");
        css_inline()
            .arg("--load-remote-stylesheets")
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
    #[cfg(feature = "file")]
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
    #[test_case(&["--keep-style-tags=true"]; "unexpected value")]
    #[test_case(&["--inline-style-tags=invalid"]; "invalid value")]
    fn usage_error_exit_code(args: &[&str]) {
        css_inline().args(args).assert().code(2);
    }

    #[test]
    #[cfg(feature = "file")]
    fn keep_link_tags_flag() {
        css_inline()
            .arg("tests/example.html")
            .arg("--keep-link-tags")
            .arg("--output-filename-prefix=inlined.keep-link-tags.")
            .assert()
            .success()
            .stdout("tests/example.html: SUCCESS\n");
    }

    #[test]
    fn remove_inlined_selectors() {
        css_inline()
            .write_stdin(r#"<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>"#)
            .arg("--remove-inlined-selectors")
            .assert()
            .success()
            .stdout("<html><head><style>h2 { color: red; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>");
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
    fn remove_unused_at_rules() {
        css_inline()
            .write_stdin(r#"<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>"#)
            .arg("--keep-at-rules")
            .arg("--remove-unused-at-rules")
            .assert()
            .success()
            .stdout("<html><head><style>@media print { h1 { color: blue; } } </style></head><body><h1>Test</h1></body></html>");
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

    #[test]
    fn invalid_boolean_value_for_flag() {
        css_inline()
            .arg("--inline-style-tags=invalid")
            .assert()
            .failure()
            .stderr("Failed to parse value 'invalid' for flag 'inline-style-tags': provided string was not `true` or `false`\n");
    }

    #[test]
    #[cfg(feature = "stylesheet-cache")]
    fn invalid_numeric_value_for_cache_size() {
        css_inline()
        .arg("--cache-size=invalid")
        .assert()
        .failure()
        .stderr("Failed to parse value 'invalid' for flag 'cache-size': invalid digit found in string\n");
    }
}

#[cfg(not(feature = "cli"))]
pub mod tests {
    use super::css_inline;

    #[test]
    fn test_no_cli_feature() {
        let cmd = css_inline().assert().failure();
        let stdout = &cmd.get_output().stderr;
        assert_eq!(
            stdout,
            b"`css-inline` CLI is only available with the `cli` feature\n"
        );
    }
}
