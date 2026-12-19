# frozen_string_literal: true

require "spec_helper"

RSpec.describe CSSInline::Rails do
  describe ".default_config" do
    it "hands out an independent copy each time" do
      first = described_class.default_config
      first[:strategies] << :extra

      expect(described_class.default_config[:strategies]).not_to include(:extra)
    end
  end

  it "reads config with method syntax, as `config.css_inline` in an application" do
    expect(described_class.config.strategies).to eq(%i[filesystem sprockets propshaft])
  end

  # Apps that order interceptors themselves call this, as with premailer-rails.
  it "registers the delivery interceptor on demand" do
    described_class.register_interceptors
    message = html_message
    message.delivery_method(:test)

    message.deliver

    expect(Mail::TestMailer.deliveries.last.decoded).to include('style="color: red;"')
  end

  def run_ruby(script)
    output, status = Open3.capture2e(RbConfig.ruby, "-e", script)
    raise output unless status.success?

    output
  end

  # Railties and an asset pipeline are already loaded in this process.
  it "inlines with ActionMailer alone" do
    output = run_ruby(<<~RUBY)
      require "action_mailer"
      require "css_inline/rails"
      abort "railties loaded" if defined?(::Rails::Railtie)
      abort "propshaft loaded" if defined?(::Propshaft)
      CSSInline::Rails.register_interceptors
      stylesheet = Object.new
      def stylesheet.load(_url) = "h1 { color: red; }"
      CSSInline::Rails.config.strategies += [stylesheet]
      mail = Mail.new(from: "a@example.com", to: "b@example.com", content_type: "text/html",
        body: '<link rel="stylesheet" href="/assets/email.css"><h1>Hello</h1>')
      mail.delivery_method(:test)
      mail.deliver
      print Mail::TestMailer.deliveries.last.decoded
    RUBY

    expect(output).to include('style="color: red;"')
  end

  describe "in a booted application" do
    # A process holds one application, hence the subprocess.
    def deliver_from_fresh_app(app_config: "", require_after_boot: false)
      require_gem = 'require "css_inline/rails"'
      script = <<~RUBY
        require "rails"
        require "action_mailer/railtie"
        #{require_gem unless require_after_boot}
        class FreshApp < Rails::Application
          config.eager_load = false
          config.logger = Logger.new(IO::NULL)
          config.secret_key_base = "0" * 64
          config.action_mailer.delivery_method = :test
          #{app_config}
        end
        FreshApp.initialize!
        #{require_gem if require_after_boot}
        class FreshMailer < ActionMailer::Base
          def hello
            mail(from: "a@example.com", to: "b@example.com", content_type: "text/html",
              body: "<style>h1 { color: red; }</style><h1>Hello</h1>")
          end
        end
        FreshMailer.hello.deliver_now
        print ActionMailer::Base.deliveries.last.decoded
      RUBY
      run_ruby(script)
    end

    # `require: false` plus a require in config/initializers.
    it "installs the hook when required after the application booted" do
      expect(deliver_from_fresh_app(require_after_boot: true)).to include('style="color: red;"')
    end

    # As with `config.css_inline = config_for(:css_inline)`.
    it "reads a config.css_inline the application assigns anew" do
      output = deliver_from_fresh_app(app_config: "config.css_inline = {inline_options: {style_tags: \"keep\"}}")

      expect(output).to include("<style>h1 { color: red; }</style>")
      expect(output).not_to include('style="color: red;"')
    end
  end

  it "roots its errors in one class" do
    expect(CSSInline::Rails::CSSHelper::FileNotFound.ancestors).to include(CSSInline::Rails::Error)
  end

  describe "gemspec" do
    subject(:spec) do
      path = File.expand_path("../../css_inline-rails.gemspec", __dir__)
      # Evaluated directly: `Gem::Specification.load` caches by path, which would ignore a replaced VERSION
      eval(File.read(path), binding, path) # rubocop:disable Security/Eval
    end

    def requirement(name)
      spec.dependencies.find { |dep| dep.name == name }.requirement.to_s
    end

    def with_version(version)
      original = CSSInline::Rails::VERSION
      CSSInline::Rails.send(:remove_const, :VERSION)
      CSSInline::Rails.const_set(:VERSION, version)
      yield
    ensure
      CSSInline::Rails.send(:remove_const, :VERSION)
      CSSInline::Rails.const_set(:VERSION, original)
    end

    it "pins css_inline to its own minor version before 1.0" do
      with_version("0.28.0") { expect(requirement("css_inline")).to eq("~> 0.28.0") }
    end

    it "accepts later css_inline minor versions from 1.0" do
      with_version("1.2.0") { expect(requirement("css_inline")).to eq("~> 1.2") }
    end

    it "requires the oldest Rails that CI tests" do
      expect(requirement("actionmailer")).to eq(">= 7.1")
    end
  end

  describe ".inline" do
    # premailer keeps them too; dropping them breaks responsive and dark-mode mail.
    it "keeps media queries by default" do
      html = sample_html.sub("</style>", "@media (max-width: 600px) { h1 { color: blue; } }</style>")

      expect(described_class.inline(html)).to include("@media (max-width: 600px)")
    end

    it "keeps media queries in their style tag by default" do
      html = sample_html.sub("<style>", '<style id="email">').sub("</style>", "@media (max-width: 600px) { h1 { color: blue; } }</style>")

      expect(described_class.inline(html)).to include('<style id="email">@media (max-width: 600px) { h1 { color: blue; } }</style>')
    end

    it "passes keep_uninlined_css through to css_inline" do
      described_class.config[:inline_options] = {keep_uninlined_css: "all"}
      html = sample_html.sub("</style>", "h1:hover { color: blue; }</style>")

      expect(described_class.inline(html)).to include("<style>h1:hover { color: blue; }</style>")
    end

    it "drops media queries with keep_uninlined_css: none" do
      described_class.config[:inline_options] = {keep_uninlined_css: "none"}
      html = sample_html.sub("</style>", "@media (max-width: 600px) { h1 { color: blue; } }</style>")

      expect(described_class.inline(html)).not_to include("@media")
    end

    it "drops media queries with keep_at_rules: false" do
      described_class.config[:inline_options] = {keep_at_rules: false}
      html = sample_html.sub("</style>", "@media (max-width: 600px) { h1 { color: blue; } }</style>")

      expect(described_class.inline(html)).not_to include("@media")
    end

    it "inlines linked stylesheets with inline_style_tags: false" do
      described_class.config[:inline_options] = {inline_style_tags: false}
      described_class.config[:strategies] = [RecordingStrategy.new("h1 { color: blue; }")]

      expect(described_class.inline(linked_html("/assets/a.css"))).to include('<h1 style="color: blue;">')
    end

    it "keeps media queries from linked stylesheets with inline_style_tags: false" do
      described_class.config[:inline_options] = {inline_style_tags: false}
      described_class.config[:strategies] = [
        RecordingStrategy.new("h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }")
      ]

      result = described_class.inline(linked_html("/assets/a.css"))

      expect(result).to include('<h1 style="color: blue;">', "@media (max-width: 600px)")
    end

    it "reads inline_options with string keys, as YAML config gives them" do
      described_class.config[:inline_options] = {"keep_style_tags" => true}
      html = sample_html.sub("</style>", "h1:hover { color: blue; }</style>")

      expect(described_class.inline(html)).to include("<style>h1:hover { color: blue; }</style>")
    end

    it "passes inline_options through to css_inline" do
      described_class.config[:inline_options] = {keep_style_tags: true}
      html = sample_html.sub("</style>", "h1:hover { color: blue; }</style>")

      expect(described_class.inline(html)).to include("<style>h1:hover { color: blue; }</style>")
    end

    it "combines configured extra_css with resolved stylesheets" do
      described_class.config[:inline_options] = {extra_css: "h1 { font-size: 2px; }"}
      described_class.config[:strategies] = [RecordingStrategy.new("h1 { color: blue; }")]

      result = described_class.inline(linked_html("/assets/a.css"))

      expect(result).to include("font-size: 2px;")
      expect(result).to include("color: blue;")
    end

    # Left on, css_inline raises on an /assets/... href it cannot fetch.
    it "forces load_remote_stylesheets off even if configured on" do
      described_class.config[:inline_options] = {load_remote_stylesheets: true}
      described_class.config[:strategies] = []

      html = linked_html("/assets/missing.css").sub("<link ", '<link data-css-inline="ignore" ')

      expect { described_class.inline(html) }.not_to raise_error
    end

    it "warns about no deprecated option with the default config" do
      # A configuration no other example uses, so the inliner is built here
      described_class.config[:inline_options] = {extra_css: "/* deprecation check */"}

      expect { described_class.inline(linked_html("https://fonts.example.com/font.css")) }
        .not_to output(/deprecated/).to_stderr
    end

    [nil, "inline"].each do |value|
      it "inlines linked stylesheets and removes their link tags with link_tags: #{value.inspect}" do
        described_class.config[:inline_options] = {link_tags: value}.compact
        described_class.config[:strategies] = [RecordingStrategy.new("h1 { color: blue; }")]

        result = described_class.inline(linked_html("/assets/a.css"))

        expect(result).to include('<h1 style="color: blue;">')
        expect(result).not_to include("<link")
      end
    end

    {"keep" => true, "remove" => false}.each do |value, kept|
      it "does not inline linked stylesheets with link_tags: #{value}" do
        strategy = RecordingStrategy.new("h1 { color: blue; }")
        described_class.config[:inline_options] = {link_tags: value}
        described_class.config[:strategies] = [strategy]

        result = described_class.inline(linked_html("/assets/a.css"))

        expect(strategy.urls).to be_empty
        expect(result).not_to include("color: blue;")
        expect(result.include?('<link rel="stylesheet" href="/assets/a.css">')).to eq(kept)
      end
    end

    it "rejects an unknown link_tags value" do
      described_class.config[:inline_options] = {link_tags: "inline_keep"}

      expect { described_class.inline(sample_html) }
        .to raise_error(ArgumentError, "unknown tag handling `inline_keep`, expected one of: keep, remove, inline")
    end

    it "keeps link tags with keep_link_tags: true and link_tags: keep" do
      described_class.config[:inline_options] = {keep_link_tags: true, link_tags: "keep"}
      described_class.config[:strategies] = []

      expect(described_class.inline(linked_html("https://fonts.example.com/font.css")))
        .to include('href="https://fonts.example.com/font.css"')
    end

    {
      {keep_link_tags: true} => "`keep_link_tags=true` needs `link_tags`: \"inline\" inlines the stylesheet and removes the `<link>`, \"keep\" keeps the `<link>` without inlining it",
      {keep_link_tags: true, link_tags: "inline"} => "`keep_link_tags=true` conflicts with `link_tags=\"inline\"`; remove `keep_link_tags`",
      {keep_at_rules: false, keep_uninlined_css: "at_rules"} => "`keep_at_rules=false` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `keep_at_rules`",
      {inline_style_tags: false, style_tags: "inline"} => "`inline_style_tags=false` conflicts with `style_tags=\"inline\"`; remove `inline_style_tags`",
      {keep_style_tags: true, keep_uninlined_css: "at_rules"} => "`keep_style_tags=true` conflicts with `keep_uninlined_css=\"at_rules\"`; remove `keep_style_tags`",
      {remove_unused_at_rules: true, keep_uninlined_css: "all"} => "`remove_unused_at_rules=true` conflicts with `keep_uninlined_css=\"all\"`; remove `remove_unused_at_rules`"
    }.each do |inline_options, message|
      it "rejects #{inline_options}" do
        described_class.config[:inline_options] = inline_options
        described_class.config[:strategies] = []

        expect { described_class.inline(sample_html) }.to raise_error(ArgumentError, message)
      end
    end

    # The deprecation warnings are shown once per process, hence the subprocess.
    def warnings_for(inline_options)
      run_ruby(<<~RUBY)
        $stderr = $stdout
        require "rails"
        require "action_mailer"
        require "css_inline/rails"
        CSSInline::Rails.config.inline_options = #{inline_options.inspect}
        html = "<html><head><style>h1 { color: red; }</style></head><body><h1>Hello</h1></body></html>"
        2.times { CSSInline::Rails.inline(html) }
      RUBY
    end

    def deprecated(option, call)
      "`#{option}` in `inline_options` is deprecated; in place of the deprecated options, set `inline_options: { #{call} }`\n"
    end

    {
      {keep_at_rules: true} => [[:keep_at_rules, 'keep_uninlined_css: "at_rules"']],
      {keep_at_rules: true, remove_unused_at_rules: true} => [
        [:keep_at_rules, 'keep_uninlined_css: "used_at_rules"'],
        [:remove_unused_at_rules, 'keep_uninlined_css: "used_at_rules"']
      ],
      {inline_style_tags: false} => [[:inline_style_tags, 'style_tags: "remove"']],
      {keep_style_tags: true} => [[:keep_style_tags, 'style_tags: "inline", keep_uninlined_css: "all"']],
      {remove_inlined_selectors: true, keep_uninlined_css: "used"} => [[:remove_inlined_selectors, 'keep_uninlined_css: "used"']],
      {keep_link_tags: true, link_tags: "keep"} => [[:keep_link_tags, 'link_tags: "keep"']]
    }.each do |inline_options, messages|
      it "warns once per process with the settings that replace #{inline_options}" do
        expected = messages.map { |option, call| deprecated(option, call) }.join

        expect(warnings_for(inline_options)).to eq(expected)
      end
    end

    it "warns once per process that load_remote_stylesheets has no effect" do
      expect(warnings_for({load_remote_stylesheets: false}))
        .to eq("`load_remote_stylesheets` in `inline_options` is deprecated and has no effect; remove it\n")
    end

    describe "with url_options" do
      let(:html) { '<a href="/a">A</a><img src="images/logo.png">' }

      it "makes relative URLs absolute against them" do
        result = described_class.inline(html, url_options: {host: "example.com"})

        expect(result).to include('href="http://example.com/a"', 'src="http://example.com/images/logo.png"')
      end

      it "builds the base from protocol, port and script_name" do
        url_options = {host: "example.com", protocol: "https", port: 8443, script_name: "/app"}

        expect(described_class.inline(html, url_options:)).to include('src="https://example.com:8443/app/images/logo.png"')
      end

      it "reads a protocol written in the host" do
        expect(described_class.inline(html, url_options: {host: "https://example.com"})).to include('href="https://example.com/a"')
      end

      it "prefers rewrite_urls_against from inline_options" do
        described_class.config[:inline_options] = {rewrite_urls_against: "https://cdn.example.org/"}

        expect(described_class.inline(html, url_options: {host: "example.com"})).to include('href="https://cdn.example.org/a"')
      end

      it "keeps URLs relative with rewrite_urls_against: nil" do
        described_class.config[:inline_options] = {"rewrite_urls_against" => nil}

        expect(described_class.inline(html, url_options: {host: "example.com"})).to include('href="/a"')
      end

      it "keeps URLs relative without a host" do
        expect(described_class.inline(html, url_options: {protocol: "https"})).to include('href="/a"')
      end

      # css_inline rejects a base without a scheme.
      it "keeps URLs relative for a protocol-relative host" do
        expect(described_class.inline(html, url_options: {host: "example.com", protocol: "//"})).to include('href="/a"')
      end
    end

    # Dart Sass' compressed output starts with one when the CSS has non-ASCII.
    it "applies the first rule of a stylesheet that starts with a BOM" do
      Dir.mktmpdir do |dir|
        FileUtils.mkdir_p(File.join(dir, "public/assets"))
        File.write(File.join(dir, "public/assets/a.css"), %(\uFEFFh1{color:red}))
        use_rails_app(root: dir)

        expect(described_class.inline(linked_html("/assets/a.css"))).to include('<h1 style="color: red;">')
      end
    end

    it "combines non-ASCII extra_css with a stylesheet read under a non-UTF-8 locale" do
      Dir.mktmpdir do |dir|
        FileUtils.mkdir_p(File.join(dir, "public/assets"))
        File.write(File.join(dir, "public/assets/a.css"), %(h1 { font-family: "\u2014"; }))
        use_rails_app(root: dir)
        described_class.config[:inline_options] = {extra_css: %(body { font-family: "\u00e9"; })}
        original = Encoding.default_external
        Encoding.default_external = Encoding::US_ASCII

        expect(described_class.inline(linked_html("/assets/a.css"))).to include("\u2014", "\u00e9")
      ensure
        Encoding.default_external = original
      end
    end
  end
end
