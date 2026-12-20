# css_inline-rails

[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/Stranger6667/css-inline/build.yml?style=flat-square&labelColor=555555&logo=github" height="20">](https://github.com/Stranger6667/css-inline/actions/workflows/build.yml)
[<img alt="ruby gems" src="https://img.shields.io/gem/v/css_inline-rails?logo=ruby&style=flat-square" height="20">](https://rubygems.org/gems/css_inline-rails)
[<img alt="ruby" src="https://img.shields.io/badge/ruby-3.2%2B-CC342D?logo=ruby&style=flat-square" height="20">](https://www.ruby-lang.org/)
[<img alt="rails" src="https://img.shields.io/badge/rails-7.1%2B-D30001?logo=rubyonrails&style=flat-square" height="20">](https://rubyonrails.org/)
[<img alt="license" src="https://img.shields.io/github/license/Stranger6667/css-inline?style=flat-square" height="20">](https://github.com/Stranger6667/css-inline/blob/master/crates/css-inline-ruby/rails/LICENSE)

Inlines CSS into your Rails emails with [`css_inline`](https://github.com/Stranger6667/css-inline),
which runs 43x to 141x faster than `premailer` and 11x to 509x faster than `roadie` in
[the benchmarks](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby#performance).

```ruby
# Gemfile
gem "css_inline-rails"
```

The gem registers an ActionMailer interceptor and a preview interceptor. They inline
`<style>` blocks and linked stylesheets into `style` attributes in every HTML message
you send with `deliver_now` or `deliver_later`, and in every mailer preview. Text-only
messages pass through unchanged.

Requires Ruby 3.2+ and Rails 7.1+.

## Migrating from premailer-rails

### No generated text part

`premailer-rails` generates a `text/plain` part for every HTML-only message unless you
set `generate_text_part: false`. This gem does not generate one.

If your mailers render only `format.html`, they will send HTML-only mail after the
swap. SpamAssassin's `MIME_HTML_ONLY` rule scores such mail, and any spec that reads
`text_part` or `parts` starts failing on `nil`. Add a text template next to each HTML
one (`welcome.text.erb`) and render both formats:

```ruby
mail(to: user.email) do |format|
  format.text
  format.html
end
```

### Renames

Replace these across `app/` and `config/` in one pass. The old names do nothing here:
a leftover `skip_premailer` header goes out to the recipient, and the message gets
inlined anyway.

| premailer-rails | css_inline-rails |
|---|---|
| `skip_premailer: true` | `skip_css_inline: true` |
| `<style data-premailer="ignore">` | `<style data-css-inline="ignore">`, which removes the tag (see below) |
| `<link data-premailer="ignore">` | `<link data-css-inline="ignore">`, which removes the tag. `link_tags: "keep"` keeps every `<link>` and inlines none of them |
| `Premailer::Rails::Hook.perform(mail)` | `CSSInline::Rails::Hook.perform(mail)` |
| `Premailer::Rails.register_interceptors` | `CSSInline::Rails.register_interceptors` |
| `remove_ids: true` | `config.css_inline.inline_options = { keep_ids: false }` |
| `base_url: "https://example.com/"` | Nothing if `action_mailer.default_url_options` points there (see [Relative URLs](#relative-urls)), otherwise `config.css_inline.inline_options = { rewrite_urls_against: "https://example.com/" }` |

premailer leaves an ignored `<style>` in the output without inlining it.
`data-css-inline="ignore"` skips inlining but deletes the block.
`data-css-inline="keep"` is not a substitute: it keeps the block but still inlines its
rules, so a broad rule such as `a { color: inherit }` overrides your linked stylesheet.

Remove `premailer-rails` from the Gemfile and delete `config/initializers/premailer*.rb`:
the app fails to boot with `uninitialized constant Premailer` while it references the old
gem. A custom premailer strategy keeps working unchanged, since both gems call `load(url)`
on it. Add it after the built-in strategies in `config/application.rb`:

```ruby
config.css_inline.strategies += [MyPremailerStrategy]
```

### Linked stylesheets apply last

premailer, like a browser, applies stylesheets in document order. Here every linked
stylesheet applies after every `<style>` block, so at equal specificity a rule in
`email.css` beats a per-mail `<style>` override that follows the link. Give the
override a more specific selector, or move it into a stylesheet linked later.

### Not supported

- The `:network` strategy: remote links are skipped. A Vite dev server URL such as
  `/vite-dev/styles/email.css` raises `FileNotFound`. Add a
  [custom strategy](#custom-strategies) that reads it from the dev server, or skip the
  link in development with `data-css-inline="ignore"`.
- `-premailer-width`, `-premailer-cellpadding` and other `-premailer-*` properties: they
  stay in the `style` attribute instead of becoming HTML attributes. Write
  `width="100%"` and friends in the template.
- `remove_comments`: comments stay in the output.

## Migrating from roadie-rails

Delete `config.roadie.url_options` if it repeats `config.action_mailer.default_url_options`:
the gem rewrites relative URLs against those (see [Relative URLs](#relative-urls)).
Otherwise, `config.roadie.url_options = { host: "example.com", protocol: "https" }` becomes
`config.css_inline.inline_options = { rewrite_urls_against: "https://example.com/" }`.

## How stylesheets are found

Mailer layouts link stylesheets like this:

```erb
<%= stylesheet_link_tag "email" %>
```

That renders a digested path such as `/assets/email-8f3a1c.css`, or
`https://cdn.example.com/assets/email-8f3a1c.css` with an asset host. `css_inline`
cannot fetch that path, so the gem resolves it from the URL path and passes the CSS to
`css_inline` as `extra_css`. It tries three strategies in order:

1. `:filesystem` reads `public/`, where `assets:precompile` puts assets in production.
2. `:sprockets` asks the Sprockets manifest.
3. `:propshaft` asks Propshaft, so development works without precompiling.

If no strategy resolves a link without a host, `deliver_now` raises
`CSSInline::Rails::CSSHelper::FileNotFound` to the caller and sends nothing. With
`deliver_later` the job fails and ActiveJob's retry rules apply. A mailer preview shows
the error. Errors raised by this gem inherit from `CSSInline::Rails::Error`; errors from
`css_inline` while inlining inherit from `CSSInline::InlineError`.

The gem skips a link with a host that no strategy resolves and never fetches it over the
network, because a CDN outage would then fail your mail. That covers Google Fonts, and
also your own asset host when the file is missing locally: the mail goes out without
that stylesheet. `css_inline` removes the skipped `<link>` tags. To keep a font link,
set `config.css_inline.inline_options = { link_tags: "keep" }`, which keeps every
`<link>` and inlines none of their stylesheets.

### Caching

With `config.enable_reloading = false`, the production default, the gem caches each
stylesheet by URL until the process restarts. Digested URLs change with the file, so
a deploy picks up new CSS. With reloading on, as in development, the gem reads
stylesheets for every message.

### Custom strategies

A strategy is any object that responds to `load(url)` and returns the CSS as a string,
or `nil` to let the next strategy try:

```ruby
module S3Loader
  def self.load(url)
    S3_BUCKET.object(URI.parse(url).path.delete_prefix("/")).get.body.read
  rescue Aws::S3::Errors::NoSuchKey
    nil
  end
end

config.css_inline.strategies = [:filesystem, S3Loader]
```

## Media queries and kept tags

Media queries cannot be inlined. With the default `keep_uninlined_css: "at_rules"`,
`css_inline` inlines the rest of each stylesheet and keeps `@media` rules: a `<style>`
block keeps its own, and those from linked files go into a `<style>` block at the end of
`<head>`. Set `keep_uninlined_css` in `inline_options` to `"none"` to drop them, or to
`"all"` to also keep rules such as `:hover`, as premailer does.

`data-css-inline="ignore"` works on any element and skips inlining into it. On a
`<style>` or `<link>` it also removes the tag. `data-css-inline="keep"` inlines a
`<style>` block's rules and also leaves the block in the output, for clients that
support `<style>`:

```erb
<style data-css-inline="keep">
  a:hover { text-decoration: underline; }
</style>
```

## Relative URLs

Mail clients cannot resolve relative URLs such as `/posts/1` or the `image_tag` output
without an asset host. The gem makes them absolute against the mailer's
`default_url_options`, the same URL its `*_url` helpers use:

```ruby
config.action_mailer.default_url_options = { host: "example.com", protocol: "https" }
```

`rewrite_urls_against` in `inline_options` takes precedence, and
`rewrite_urls_against: nil` keeps URLs as written.

## Configuration

Set options in `config/application.rb` or an environment file:

```ruby
config.css_inline.inline_options = { keep_uninlined_css: "used_at_rules" }
config.css_inline.strategies = %i[filesystem propshaft]
```

`link_tags` in `inline_options` takes `"inline"` (default: the strategies load each linked
stylesheet, the gem inlines it and removes the tag), `"keep"` or `"remove"`; the last two
load nothing.

| Key | Default | Meaning |
|---|---|---|
| `inline_options` | `{}` | Passed to `CSSInline.inline`, see [the options](https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby#configuration) |
| `strategies` | `%i[filesystem sprockets propshaft]` | Tried in order for each linked stylesheet |

`inline_options` cannot make `css_inline` load links: the gem resolves them itself, and
`base_url` or `cache` in `inline_options` raises `ArgumentError`.
An `extra_css` you configure comes before the linked CSS, so linked rules win at equal
specificity.

To keep the options in `config/css_inline.yml`:

```ruby
config.css_inline = config_for(:css_inline)
```

Skip a single message:

```ruby
mail(to: "user@example.com", skip_css_inline: true)
```

## License

MIT
