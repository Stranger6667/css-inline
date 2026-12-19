fn main() -> Result<(), Box<dyn std::error::Error>> {
    use core::fmt;
    use css_inline::{
        CssInliner, DefaultChanges, InlineError, InlineOptions, KeepUninlinedCss, Replacement,
        TagHandling, TemplateSyntax, Url,
    };
    use std::{
        borrow::Cow,
        error::Error,
        ffi::OsString,
        fmt::Write as FmtWrite,
        fs::{self, read_to_string, File},
        io::{self, Read, Write},
        num::NonZeroUsize,
        path::PathBuf,
        str::FromStr,
        sync::{
            atomic::{AtomicI32, AtomicUsize, Ordering},
            Mutex,
        },
        thread,
    };

    fn parse_url(url: Option<&str>) -> Result<Option<url::Url>, url::ParseError> {
        Ok(if let Some(url) = url {
            Some(url::Url::parse(url)?)
        } else {
            None
        })
    }

    /// Parse a URL that relative URLs are resolved against.
    fn parse_base_url(url: Option<&str>) -> Result<Option<url::Url>, url::ParseError> {
        match parse_url(url)? {
            Some(url) if url.cannot_be_a_base() => {
                Err(url::ParseError::RelativeUrlWithCannotBeABaseBase)
            }
            url => Ok(url),
        }
    }

    #[derive(Debug)]
    struct ParseError {
        message: String,
    }

    impl fmt::Display for ParseError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.message)
        }
    }

    impl Error for ParseError {}

    struct ParsedArgs {
        help: bool,
        version: bool,
        files: Vec<PathBuf>,
        inline_style_tags: Option<bool>,
        keep_style_tags: Option<bool>,
        keep_link_tags: Option<bool>,
        keep_at_rules: Option<bool>,
        base_url: Option<String>,
        extra_css: Option<String>,
        extra_css_files: Vec<PathBuf>,
        output_filename_prefix: Option<OsString>,
        load_remote_stylesheets: Option<bool>,
        cache_size: Option<usize>,
        minify_css: bool,
        remove_inlined_selectors: Option<bool>,
        remove_unused_at_rules: Option<bool>,
        css_to_attributes: bool,
        apply_width_attributes: bool,
        apply_height_attributes: bool,
        resolve_css_variables: bool,
        media_type: Option<String>,
        keep_classes: bool,
        keep_ids: bool,
        keep_important: bool,
        rewrite_urls_against: Option<String>,
        template_syntax: Vec<TemplateSyntax>,
        style_tags: Option<TagHandling>,
        link_tags: Option<TagHandling>,
        keep_uninlined_css: Option<KeepUninlinedCss>,
    }

    impl Default for ParsedArgs {
        fn default() -> Self {
            Self {
                help: false,
                version: false,
                files: Vec::new(),
                inline_style_tags: None,
                keep_style_tags: None,
                keep_link_tags: None,
                keep_at_rules: None,
                base_url: None,
                extra_css: None,
                extra_css_files: Vec::new(),
                output_filename_prefix: None,
                load_remote_stylesheets: None,
                cache_size: None,
                minify_css: false,
                remove_inlined_selectors: None,
                remove_unused_at_rules: None,
                css_to_attributes: false,
                apply_width_attributes: false,
                apply_height_attributes: false,
                resolve_css_variables: false,
                media_type: None,
                keep_classes: true,
                keep_ids: true,
                keep_important: true,
                rewrite_urls_against: None,
                template_syntax: Vec::new(),
                style_tags: None,
                link_tags: None,
                keep_uninlined_css: None,
            }
        }
    }

    impl From<lexopt::Error> for ParseError {
        fn from(error: lexopt::Error) -> Self {
            Self {
                message: format!("Error parsing arguments: {error}"),
            }
        }
    }

    fn parse_value<T>(value: OsString, flag: &str) -> Result<T, ParseError>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        let value = lexopt::ValueExt::string(value)?;
        value.parse::<T>().map_err(|e| ParseError {
            message: format!("Failed to parse value '{value}' for flag '{flag}': {e}"),
        })
    }

    fn parse_args() -> Result<ParsedArgs, ParseError> {
        use lexopt::prelude::*;

        let mut parser = lexopt::Parser::from_env();
        let mut parsed = ParsedArgs::default();
        while let Some(arg) = parser.next()? {
            match arg {
                Short('h') | Long("help") => parsed.help = true,
                Short('v' | 'V') | Long("version") => parsed.version = true,
                Long("style-tags") => {
                    parsed.style_tags = Some(parse_value(parser.value()?, "style-tags")?);
                }
                Long("link-tags") => {
                    parsed.link_tags = Some(parse_value(parser.value()?, "link-tags")?);
                }
                Long("keep-uninlined-css") => {
                    parsed.keep_uninlined_css =
                        Some(parse_value(parser.value()?, "keep-uninlined-css")?);
                }
                Long("keep-style-tags") => parsed.keep_style_tags = Some(true),
                Long("keep-link-tags") => parsed.keep_link_tags = Some(true),
                Long("keep-at-rules") => parsed.keep_at_rules = Some(true),
                Long("minify-css") => parsed.minify_css = true,
                Long("remove-inlined-selectors") => parsed.remove_inlined_selectors = Some(true),
                Long("remove-unused-at-rules") => parsed.remove_unused_at_rules = Some(true),
                Long("css-to-attributes") => parsed.css_to_attributes = true,
                Long("apply-width-attributes") => parsed.apply_width_attributes = true,
                Long("apply-height-attributes") => parsed.apply_height_attributes = true,
                Long("resolve-css-variables") => parsed.resolve_css_variables = true,
                Long("keep-classes") => {
                    parsed.keep_classes = parse_value(parser.value()?, "keep-classes")?;
                }
                Long("keep-ids") => {
                    parsed.keep_ids = parse_value(parser.value()?, "keep-ids")?;
                }
                Long("keep-important") => {
                    parsed.keep_important = parse_value(parser.value()?, "keep-important")?;
                }
                Long("inline-style-tags") => {
                    parsed.inline_style_tags =
                        Some(parse_value(parser.value()?, "inline-style-tags")?);
                }
                Long("load-remote-stylesheets") => {
                    parsed.load_remote_stylesheets = Some(match parser.optional_value() {
                        Some(value) => parse_value(value, "load-remote-stylesheets")?,
                        None => true,
                    });
                }
                Long("base-url") => parsed.base_url = Some(parser.value()?.string()?),
                Long("rewrite-urls-against") => {
                    parsed.rewrite_urls_against = Some(parser.value()?.string()?);
                }
                Long("extra-css") => parsed.extra_css = Some(parser.value()?.string()?),
                Long("media-type") => parsed.media_type = Some(parser.value()?.string()?),
                Long("template-syntax") => parsed
                    .template_syntax
                    .push(parse_value(parser.value()?, "template-syntax")?),
                Long("template-delimiters") => {
                    let start = parser.value()?.string()?;
                    let end = parser.value()?.string()?;
                    parsed
                        .template_syntax
                        .push(TemplateSyntax::custom(start, end));
                }
                Long("extra-css-file") => parsed.extra_css_files.push(parser.value()?.into()),
                Long("output-filename-prefix") => {
                    parsed.output_filename_prefix = Some(parser.value()?);
                }
                Long("cache-size") => {
                    parsed.cache_size = Some(parse_value(parser.value()?, "cache-size")?);
                }
                Value(path) => parsed.files.push(path.into()),
                _ => return Err(arg.unexpected().into()),
            }
        }
        Ok(parsed)
    }

    fn combine_extra_css(
        extra_css: Option<String>,
        extra_css_files: Vec<PathBuf>,
    ) -> Result<Option<String>, Box<dyn std::error::Error>> {
        let mut buffer = extra_css.unwrap_or_default();

        if !buffer.is_empty() {
            buffer.push('\n');
        }

        for path in extra_css_files {
            let mut file = File::open(&path)
                .map_err(|e| format!("Failed to read CSS file '{}': {e}", path.display()))?;
            file.read_to_string(&mut buffer)?;
            if !buffer.is_empty() {
                buffer.push('\n');
            }
        }

        Ok(if buffer.is_empty() {
            None
        } else {
            Some(buffer)
        })
    }

    /// The deprecation message of a replaced flag, with the flags that replace every replaced flag.
    fn replaced_flag_message(flag: &str, replacement: Replacement) -> String {
        let style_tags = format!("--style-tags={}", replacement.style_tags);
        let kept = format!("--keep-uninlined-css={}", replacement.keep_uninlined_css);
        let mut message =
            format!("WARNING: `{flag}` is deprecated; in place of the deprecated options, pass `");
        if let Some(link_tags) = replacement.link_tags {
            write!(message, "{style_tags} --link-tags={link_tags} {kept}`")
                .expect("Failed to write to buffer");
        } else {
            write!(message, "{style_tags} {kept}` with `--link-tags=inline` (stylesheet loaded, `<link>` removed) or `--link-tags=keep` (`<link>` kept, not loaded)").expect("Failed to write to buffer");
        }
        if replacement.style_at_rules_without_inlining {
            message.push_str("; `<style>` at-rules are no longer kept: `--style-tags=inline` keeps them and inlines the other rules");
        }
        message
    }

    /// The warning for defaults that change in 1.0 and changed the output.
    fn default_changes_message(changes: DefaultChanges) -> Option<String> {
        let mut flags = Vec::new();
        if let Some(kept) = changes.keep_uninlined_css {
            flags.push(format!("--keep-uninlined-css={kept}"));
        }
        if let Some(link_tags) = changes.link_tags {
            flags.push(format!("--link-tags={link_tags}"));
        }
        (!flags.is_empty()).then(|| {
            format!(
                "WARNING: This output depends on defaults that change in css-inline 1.0; to keep it, pass `{}`",
                flags.join(" ")
            )
        })
    }

    fn format_error(filename: Option<&str>, error: impl fmt::Display) {
        let mut buffer = String::with_capacity(128);
        if let Some(filename) = filename {
            writeln!(buffer, "Filename: {filename}").expect("Failed to write to buffer");
        }
        buffer.push_str("Status: ERROR\n");
        writeln!(buffer, "Details: {error}").expect("Failed to write to buffer");
        eprintln!("{}", buffer.trim());
    }

    const VERSION_MESSAGE: &[u8] =
        concat!("css-inline ", env!("CARGO_PKG_VERSION"), "\n").as_bytes();
    const HELP_MESSAGE: &[u8] = concat!(
        "css-inline ",
        env!("CARGO_PKG_VERSION"),
        r#"
Dmitry Dygalo <dmitry@dygalo.dev>

css-inline inlines CSS into HTML 'style' attributes.

USAGE:
   css-inline [OPTIONS] [PATH ...]
   command | css-inline [OPTIONS]

ARGS:
    <PATH>...
        An HTML document to process. In each specified document "css-inline" will look for
        all relevant "style" and "link" tags, will load CSS from them and then inline it
        to the HTML tags, according to the corresponding CSS selectors.
        When multiple documents are specified, they will be processed in parallel, and each inlined
        file will be saved with "inlined." prefix. E.g., for "example.html", there will be
        "inlined.example.html".

OPTIONS:

    --style-tags <VALUE>
        What happens to "style" tags and their CSS: `keep` (do not inline, keep the tags),
        `remove` (do not inline, remove the tags) or `inline` (inline, remove the tags).
        The default value is `inline`.

    --link-tags <VALUE>
        What happens to "link" tags and their CSS, with the same values as `--style-tags`.
        Use `keep` or `remove` for untrusted HTML: `inline` loads stylesheets over the network
        or from local files. The default value is `inline`.

    --keep-uninlined-css <VALUE>
        Which CSS that was not inlined stays in the output: `none`, `at_rules` (such as
        `@media`), `used_at_rules` (at-rules without rules that match no element), `all`
        (every rule that was not inlined, such as `:hover`) or `used` (`all` without rules
        that match no element). Inlined "style" tags keep it in place; inlined "link" tags
        and `--extra-css` keep it in a new "style" tag at the end of "head". The default value
        is `none`.

    --inline-style-tags
        Deprecated: use `--style-tags`. Whether to inline CSS from "style" tags. The default
        value is `true`.

    --keep-style-tags
        Deprecated: use `--style-tags`. Keep "style" tags after inlining.

    --keep-link-tags
        Deprecated: use `--link-tags`. Keep "link" tags after inlining.

    --keep-at-rules
        Deprecated: use `--keep-uninlined-css=at_rules`. Keep "at-rules" after inlining.

    --minify-css
        Minify CSS by removing trailing semicolons and spaces between properties and values.

    --remove-inlined-selectors
        Deprecated: use `--keep-uninlined-css=all`. Remove selectors that were
        successfully inlined from inline <style> blocks.

    --remove-unused-at-rules
        Deprecated: use `--keep-uninlined-css=used_at_rules` or `--keep-uninlined-css=used`.
        Remove rules that match no element from the conditional at-rules (@media,
        @supports, ...) kept in the output.

    --css-to-attributes
        Add HTML attributes that repeat inlined CSS, such as "bgcolor" and "align", for email
        clients that ignore it.

    --apply-width-attributes
        Deprecated: use `--css-to-attributes`. Apply width HTML attributes from CSS width
        properties on supported elements (table, td, th, img).

    --apply-height-attributes
        Deprecated: use `--css-to-attributes`. Apply height HTML attributes from CSS height
        properties on supported elements (table, td, th, img).

    --resolve-css-variables
        Substitute var() references with the values of the custom properties they refer to
        and drop the --* declarations from the inlined styles.

    --keep-classes
        Whether to keep "class" attributes in the output. The default value is `true`. To remove
        them use `--keep-classes=false`.

    --keep-ids
        Whether to keep "id" attributes in the output. The default value is `true`. To remove
        them use `--keep-ids=false`.

    --keep-important
        Whether to keep "!important" in declarations inlined from stylesheets. The default value
        is `true`. To remove it use `--keep-important=false`.

    --base-url
        Used for loading external stylesheets via relative URLs.

    --rewrite-urls-against
        Rewrite relative URLs in "href", "src", "srcset", "poster" and "background" attributes
        and in CSS url() values to absolute URLs against this base, e.g. `https://example.com/`.

    --load-remote-stylesheets
        Deprecated: use `--link-tags`, e.g. `--link-tags=remove` for
        `--load-remote-stylesheets=false`. Whether to load stylesheets from "link" tags.
        The default value is `true`.

    --cache-size
        Set the cache size for remote stylesheets.

    --extra-css
        Additional CSS to inline.

    --extra-css-file <PATH>
        Load additional CSS from a file to inline. Can be used multiple times to load
        from several files. The CSS will be processed alongside any existing styles.

    --media-type
        Inline rules from "@media" blocks that apply to the given media type, e.g. `print`.
        Queries with media features, such as `(min-width: 600px)`, never apply.

    --template-syntax <NAME>
        Keep template code in this syntax as written, for HTML that a template engine renders
        after inlining: `handlebars`, `jinja`, `erb`, `php`, `blade` or `freemarker`.
        Can be used multiple times.

    --template-delimiters <START> <END>
        Keep template code from START to the nearest END as written, e.g. `{` `}` for Smarty.
        Can be used multiple times.

    --output-filename-prefix
        Custom prefix for output files. Defaults to `inlined.`.
"#
    )
    .as_bytes();

    let args = parse_args().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });

    let exit_code = AtomicI32::new(0);
    if args.help {
        io::stdout().write_all(HELP_MESSAGE)?;
    } else if args.version {
        io::stdout().write_all(VERSION_MESSAGE)?;
    } else {
        let base_url = match parse_url(args.base_url.as_deref()) {
            Ok(base_url) => base_url,
            Err(error) => {
                format_error(None, error);
                std::process::exit(1);
            }
        };
        let rewrite_urls_against = match parse_base_url(args.rewrite_urls_against.as_deref()) {
            Ok(rewrite_urls_against) => rewrite_urls_against,
            Err(error) => {
                format_error(None, error);
                std::process::exit(1);
            }
        };
        if args.cache_size == Some(0) {
            eprintln!("ERROR: Cache size must be an integer greater than zero");
            std::process::exit(1);
        }
        let extra_css = match combine_extra_css(args.extra_css, args.extra_css_files) {
            Ok(css) => css,
            Err(error) => {
                format_error(None, error);
                std::process::exit(1);
            }
        };
        let new_options = |base_url: Option<Url>| {
            #[allow(deprecated)]
            let mut options = InlineOptions::default()
                .minify_css(args.minify_css)
                .base_url(base_url)
                .extra_css(extra_css.as_deref().map(Cow::Borrowed))
                .css_to_attributes(args.css_to_attributes)
                .apply_width_attributes(args.apply_width_attributes)
                .apply_height_attributes(args.apply_height_attributes)
                .resolve_css_variables(args.resolve_css_variables)
                .keep_classes(args.keep_classes)
                .keep_ids(args.keep_ids)
                .keep_important(args.keep_important)
                .rewrite_urls_against(rewrite_urls_against.clone())
                .template_syntax(args.template_syntax.iter().cloned());
            #[allow(deprecated)]
            {
                if let Some(enabled) = args.inline_style_tags {
                    options = options.inline_style_tags(enabled);
                }
                if let Some(enabled) = args.keep_style_tags {
                    options = options.keep_style_tags(enabled);
                }
                if let Some(enabled) = args.keep_link_tags {
                    options = options.keep_link_tags(enabled);
                }
                if let Some(enabled) = args.keep_at_rules {
                    options = options.keep_at_rules(enabled);
                }
                if let Some(enabled) = args.load_remote_stylesheets {
                    options = options.load_remote_stylesheets(enabled);
                }
                if let Some(enabled) = args.remove_inlined_selectors {
                    options = options.remove_inlined_selectors(enabled);
                }
                if let Some(enabled) = args.remove_unused_at_rules {
                    options = options.remove_unused_at_rules(enabled);
                }
            }
            if let Some(handling) = args.style_tags {
                options = options.style_tags(handling);
            }
            if let Some(handling) = args.link_tags {
                options = options.link_tags(handling);
            }
            if let Some(kept) = args.keep_uninlined_css {
                options = options.keep_uninlined_css(kept);
            }
            {
                options = options.cache(
                    args.cache_size
                        .and_then(NonZeroUsize::new)
                        .map(css_inline::StylesheetCache::new),
                );
            }
            options.media_type(args.media_type.as_deref().map(Cow::Borrowed))
        };
        let new_inliner = |base_url: Option<Url>| CssInliner::new(new_options(base_url));
        let replacement = new_options(None).replacement();
        for (flag, value) in [
            ("--inline-style-tags", args.inline_style_tags),
            ("--keep-style-tags", args.keep_style_tags),
            ("--remove-inlined-selectors", args.remove_inlined_selectors),
            ("--keep-at-rules", args.keep_at_rules),
            ("--load-remote-stylesheets", args.load_remote_stylesheets),
            ("--keep-link-tags", args.keep_link_tags),
            ("--remove-unused-at-rules", args.remove_unused_at_rules),
        ] {
            if value.is_some() {
                eprintln!("{}", replaced_flag_message(flag, replacement));
            }
        }
        let shared_inliner = new_inliner(base_url.clone());
        // Calls with a per-file inliner merge what they found here.
        let default_changes = Mutex::new(DefaultChanges::default());
        let merge_default_changes = |inliner: &CssInliner<'_>| {
            let found = inliner.default_changes();
            let mut changes = default_changes
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            changes.keep_uninlined_css = changes.keep_uninlined_css.or(found.keep_uninlined_css);
            changes.link_tags = changes.link_tags.or(found.link_tags);
        };
        // Conflicting options fail every document, so they are reported once, before any is read.
        if let Err(error @ InlineError::ConflictingOptions { .. }) = shared_inliner.inline("") {
            format_error(None, error);
            std::process::exit(2);
        }
        if args.files.is_empty() {
            let mut buffer = String::new();
            io::stdin().read_to_string(&mut buffer)?;
            let mut out = io::BufWriter::with_capacity(1 << 16, io::stdout().lock());
            if let Err(error) = shared_inliner
                .inline_to(&buffer, &mut out)
                .and_then(|()| out.flush().map_err(Into::into))
            {
                format_error(None, error);
                exit_code.store(1, Ordering::SeqCst);
            }
        } else {
            let process = |file_path: &PathBuf| {
                let inline = || -> Result<(), Box<dyn Error>> {
                    let contents = read_to_string(file_path)?;
                    // Inline into memory first, so a failure leaves no output file behind
                    let inlined = if base_url.is_some() {
                        shared_inliner.inline(&contents)?
                    } else {
                        // Relative `link` hrefs resolve against the document's own directory
                        let directory = fs::canonicalize(file_path)?
                            .parent()
                            .and_then(|directory| Url::from_directory_path(directory).ok());
                        let inliner = new_inliner(directory);
                        let inlined = inliner.inline(&contents)?;
                        merge_default_changes(&inliner);
                        inlined
                    };
                    let mut new_filename = args
                        .output_filename_prefix
                        .clone()
                        .unwrap_or_else(|| OsString::from("inlined."));
                    new_filename.push(
                        file_path
                            .file_name()
                            .expect("It is already read, therefore it is a file"),
                    );
                    fs::write(file_path.with_file_name(new_filename), inlined)?;
                    Ok(())
                };
                match inline() {
                    Ok(()) => println!("{}: SUCCESS", file_path.display()),
                    Err(error) => {
                        format_error(Some(&file_path.to_string_lossy()), error);
                        exit_code.store(1, Ordering::SeqCst);
                    }
                }
            };
            let next = AtomicUsize::new(0);
            let workers = thread::available_parallelism()
                .map_or(1, NonZeroUsize::get)
                .min(args.files.len());
            thread::scope(|scope| {
                for _ in 0..workers {
                    scope.spawn(|| {
                        while let Some(file_path) =
                            args.files.get(next.fetch_add(1, Ordering::Relaxed))
                        {
                            process(file_path);
                        }
                    });
                }
            });
        }
        merge_default_changes(&shared_inliner);
        let changes = default_changes
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(message) = default_changes_message(changes) {
            eprintln!("{message}");
        }
    }
    std::process::exit(exit_code.into_inner());
}
