#![cfg(feature = "async")]
use css_inline::{
    CssInliner, InlineError, RetrieveFuture, StylesheetResolver, TagHandling, TemplateSyntax, Url,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use test_case::test_case;

const HTML: &str = r#"<html>
<head>
<link href="a.css" rel="stylesheet">
<link href="b.css" rel="stylesheet">
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>"#;

fn stylesheet(location: &str) -> css_inline::Result<String> {
    match location.rsplit('/').next() {
        Some("a.css") => Ok("h1 { color: blue; }".to_string()),
        Some("b.css") => Ok("h2 { color: red; }".to_string()),
        _ => Err(std::io::Error::new(std::io::ErrorKind::NotFound, location.to_string()).into()),
    }
}

#[derive(Debug, Default)]
struct Counting {
    hits: AtomicUsize,
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
}

impl StylesheetResolver for Counting {
    fn retrieve_async<'a>(&'a self, location: &'a str) -> RetrieveFuture<'a> {
        Box::pin(async move {
            self.hits.fetch_add(1, Ordering::SeqCst);
            let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_in_flight.fetch_max(now, Ordering::SeqCst);
            tokio::task::yield_now().await;
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
            stylesheet(location)
        })
    }
}

struct Blocking;

impl StylesheetResolver for Blocking {
    fn retrieve(&self, location: &str) -> css_inline::Result<String> {
        stylesheet(location)
    }
}

#[tokio::test]
async fn skips_stylesheets_for_other_media() {
    let resolver = Arc::new(Counting::default());
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(resolver.clone())
        .build();
    let html = r#"<link href="a.css" rel="stylesheet" media="print"><link href="b.css" rel="stylesheet"><h1>Big Text</h1><h2>Smaller Text</h2>"#;
    let inlined = inliner.inline_async(html).await.expect("Inlining failed");
    assert_eq!(resolver.hits.load(Ordering::SeqCst), 1);
    assert!(inlined.contains(r#"<h1>Big Text</h1><h2 style="color: red;">Smaller Text</h2>"#));
}

#[tokio::test]
async fn fetches_stylesheets_concurrently() {
    let resolver = Arc::new(Counting::default());
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(resolver.clone())
        .build();
    inliner.inline_async(HTML).await.expect("Inlining failed");
    assert_eq!(resolver.hits.load(Ordering::SeqCst), 2);
    assert_eq!(resolver.max_in_flight.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn matches_blocking_output() {
    let expected = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Blocking))
        .build()
        .inline(HTML)
        .expect("Inlining failed");
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Counting::default()))
        .build();
    assert_eq!(
        inliner.inline_async(HTML).await.expect("Inlining failed"),
        expected
    );
    let mut out = Vec::new();
    inliner
        .inline_to_async(HTML, &mut out)
        .await
        .expect("Inlining failed");
    assert_eq!(String::from_utf8(out).expect("Invalid UTF-8"), expected);
}

#[tokio::test]
async fn fragment_matches_blocking_output() {
    let fragment = r#"<link href="a.css" rel="stylesheet"><h1>Big Text</h1><h2>Smaller Text</h2>"#;
    let css = "h2 { font-size: 1px; }";
    let expected = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Blocking))
        .build()
        .inline_fragment(fragment, css)
        .expect("Inlining failed");
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Counting::default()))
        .build();
    assert_eq!(
        inliner
            .inline_fragment_async(fragment, css)
            .await
            .expect("Inlining failed"),
        expected
    );
}

#[tokio::test]
async fn falls_back_to_blocking_retrieve() {
    let expected = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Blocking))
        .build()
        .inline(HTML)
        .expect("Inlining failed");
    let inlined = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Blocking))
        .build()
        .inline_async(HTML)
        .await
        .expect("Inlining failed");
    assert_eq!(inlined, expected);
}

#[tokio::test]
async fn rewrite_urls_against() {
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Counting::default()))
        .rewrite_urls_against(Some(
            Url::parse("https://example.com/mail/").expect("Invalid URL"),
        ))
        .build();
    let html = r#"<link href="a.css" rel="stylesheet"><h1><img src="logo.png"></h1>"#;
    assert_eq!(
        inliner
            .inline_fragment_async(html, "h1 { background: url(bg.png) }")
            .await
            .expect("Inlining failed"),
        r#"<h1 style="color: blue;background: url(https://example.com/mail/bg.png);"><img src="https://example.com/mail/logo.png"></h1>"#
    );
}

#[tokio::test]
async fn fetches_each_full_url_once() {
    let html = r#"<link href="a.css" rel="stylesheet"><link href="./a.css" rel="stylesheet"><h1>Big Text</h1>"#;
    let resolver = Arc::new(Counting::default());
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .base_url(Some(
            Url::parse("http://127.0.0.1:1234/").expect("Invalid URL"),
        ))
        .resolver(resolver.clone())
        .build();
    let inlined = inliner.inline_async(html).await.expect("Inlining failed");
    assert!(inlined.contains(r#"<h1 style="color: blue;">"#));
    assert_eq!(resolver.hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn propagates_resolver_errors() {
    let html = r#"<link href="missing.css" rel="stylesheet"><h1>Big Text</h1>"#;
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Counting::default()))
        .build();
    let error = inliner.inline_async(html).await.expect_err("Should fail");
    assert_eq!(error.to_string(), "missing.css");
}

#[tokio::test]
#[cfg(feature = "stylesheet-cache")]
async fn does_not_fetch_cached_stylesheets() {
    let resolver = Arc::new(Counting::default());
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(resolver.clone())
        .cache(css_inline::StylesheetCache::new(
            std::num::NonZeroUsize::new(3).expect("Invalid size"),
        ))
        .build();
    for _ in 0..3 {
        inliner.inline_async(HTML).await.expect("Inlining failed");
    }
    assert_eq!(resolver.hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
#[cfg(feature = "stylesheet-cache")]
async fn inliners_share_a_cloned_cache() {
    let resolver = Arc::new(Counting::default());
    let cache =
        css_inline::StylesheetCache::new(std::num::NonZeroUsize::new(3).expect("Invalid size"));
    for _ in 0..2 {
        CssInliner::options()
            .link_tags(TagHandling::Inline)
            .resolver(resolver.clone())
            .cache(cache.clone())
            .build()
            .inline_async(HTML)
            .await
            .expect("Inlining failed");
    }
    assert_eq!(resolver.hits.load(Ordering::SeqCst), 2);
}

#[test]
fn inlining_future_is_send() {
    fn assert_send<T: Send>(_: T) {}
    let inliner = CssInliner::options().link_tags(TagHandling::Inline).build();
    assert_send(inliner.inline_async(HTML));
}

#[tokio::test]
#[cfg(feature = "http")]
async fn default_resolver_fetches_over_http() {
    let html =
        r#"<link href="http://127.0.0.1:1234/external.css" rel="stylesheet"><h1>Big Text</h1>"#;
    let inlined = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .build()
        .inline_async(html)
        .await
        .expect("Inlining failed");
    assert!(inlined.contains(r#"<h1 style="color: blue;">"#));
}

#[tokio::test]
#[cfg(feature = "http")]
async fn default_resolver_rejects_http_error_status() {
    let html =
        r#"<link href="http://127.0.0.1:1234/missing.css" rel="stylesheet"><h1>Big Text</h1>"#;
    let error = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .build()
        .inline_async(html)
        .await
        .expect_err("Should fail");
    assert!(matches!(error, InlineError::Network { .. }));
}

#[tokio::test]
#[cfg(feature = "file")]
async fn default_resolver_reads_relative_paths_starting_with_http_from_disk() {
    let html = r#"<link href="httpdocs/missing.css" rel="stylesheet"><h1>Big Text</h1>"#;
    let error = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .build()
        .inline_async(html)
        .await
        .expect_err("Should fail");
    assert!(matches!(error, InlineError::MissingStylesheet { .. }));
}

#[tokio::test]
async fn shortcuts_match_blocking_output() {
    let html = "<html><head><style>h1 { color: blue; }</style></head><body><h1>Big Text</h1></body></html>";
    let fragment = "<h1>Big Text</h1>";
    let css = "h1 { color: blue; }";
    assert_eq!(
        css_inline::inline_async(html)
            .await
            .expect("Inlining failed"),
        css_inline::inline(html).expect("Inlining failed")
    );
    let mut out = Vec::new();
    css_inline::inline_to_async(html, &mut out)
        .await
        .expect("Inlining failed");
    assert_eq!(
        String::from_utf8(out).expect("Invalid UTF-8"),
        css_inline::inline(html).expect("Inlining failed")
    );
    assert_eq!(
        css_inline::inline_fragment_async(fragment, css)
            .await
            .expect("Inlining failed"),
        css_inline::inline_fragment(fragment, css).expect("Inlining failed")
    );
    let mut out = Vec::new();
    css_inline::inline_fragment_to_async(fragment, css, &mut out)
        .await
        .expect("Inlining failed");
    assert_eq!(
        String::from_utf8(out).expect("Invalid UTF-8"),
        css_inline::inline_fragment(fragment, css).expect("Inlining failed")
    );
}

#[tokio::test]
async fn default_resolver_reports_invalid_url() {
    let html = r#"<link href="http:" rel="stylesheet"><h1>Big Text</h1>"#;
    let error = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .build()
        .inline_async(html)
        .await
        .expect_err("Should fail");
    #[cfg(feature = "http")]
    let expected = ("builder error: http:", Some("empty host".to_string()));
    #[cfg(not(feature = "http"))]
    let expected = ("Loading external URLs requires the `http` feature", None);
    let source = std::error::Error::source(&error).map(ToString::to_string);
    assert_eq!((error.to_string().as_str(), source), expected);
}

#[test]
#[cfg(all(unix, feature = "file"))]
fn default_resolver_reads_files_without_blocking_executor() {
    // Opening a FIFO blocks until a writer opens it, and the writer runs on the same executor thread
    let dir = std::env::temp_dir().join(format!("css-inline-fifo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("Failed to create a directory");
    let fifo = dir.join("style.css");
    let _ = std::fs::remove_file(&fifo);
    assert!(std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("Failed to run mkfifo")
        .success());
    let html = format!(
        r#"<link href="{}" rel="stylesheet"><h1>Big Text</h1>"#,
        fifo.display()
    );
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("Failed to build a runtime");
        let inliner = CssInliner::options().link_tags(TagHandling::Inline).build();
        let (inlined, ()) = runtime.block_on(async {
            tokio::join!(inliner.inline_async(&html), async {
                std::fs::write(&fifo, "h1 { color: blue; }").expect("Failed to write");
            })
        });
        tx.send(inlined).expect("Failed to send");
    });
    let inlined = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("Reading a local stylesheet blocked the executor")
        .expect("Inlining failed");
    assert!(inlined.contains(r#"<h1 style="color: blue;">"#));
}

#[tokio::test]
async fn keeps_template_code() {
    let html = r#"<html><head><link href="a.css" rel="stylesheet"></head><body><table>{% for x in xs %}<tr><td><h1>{{ x }}</h1></td></tr>{% endfor %}</table></body></html>"#;
    let inliner = CssInliner::options()
        .link_tags(TagHandling::Inline)
        .resolver(Arc::new(Counting::default()))
        .template_syntax([TemplateSyntax::Jinja])
        .build();
    assert_eq!(
        inliner.inline_async(html).await.expect("Inlining failed"),
        r#"<html><head></head><body><table>{% for x in xs %}<tbody><tr><td><h1 style="color: blue;">{{ x }}</h1></td></tr>{% endfor %}</tbody></table></body></html>"#
    );
}

#[test_case(None)]
#[test_case(Some(TagHandling::Keep))]
#[test_case(Some(TagHandling::Remove))]
#[tokio::test]
async fn resolver_without_inlined_link_tags(handling: Option<TagHandling>) {
    let resolver = Arc::new(Counting::default());
    let mut options = CssInliner::options().resolver(resolver.clone());
    if let Some(handling) = handling {
        options = options.link_tags(handling);
    }
    let inliner = options.build();
    for error in [
        inliner.inline_async(HTML).await.expect_err("Should fail"),
        inliner
            .inline_fragment_async(HTML, "")
            .await
            .expect_err("Should fail"),
    ] {
        assert!(matches!(error, InlineError::UnusedLoadingOptions { .. }));
    }
    assert_eq!(resolver.hits.load(Ordering::SeqCst), 0);
}
