# frozen_string_literal: true

require 'open3'
require 'rbconfig'
require 'rspec'
require_relative "../lib/css_inline"

# Warnings that `code` prints in a new Ruby process, as deprecations are shown once per process.
def warnings_in_new_process(code)
  script = "require_relative #{File.expand_path('../lib/css_inline', __dir__).inspect}\n#{code}"
  _, stderr, status = Open3.capture3(RbConfig.ruby, '-e', script)
  raise stderr unless status.success?

  stderr.lines.map { |line| line.chomp.sub(/\A-e:\d+: warning: /, '') }
end

def deprecated(option, call, note = '')
  "`#{option}` is deprecated; in place of the deprecated options, pass `#{call}`#{note}"
end

def make_html(style, body)
  "<html><head><style>#{style}</style></head><body>#{body}</body></html>"
end

SAMPLE_STYLE = """
h1, h2 { color:red; }
strong { text-decoration:none }
p { font-size:2px }
p.footer { font-size: 1px}
"""

SAMPLE_INLINED = "<h1 style=\"color: red;\">Big Text</h1><p style=\"font-size: 2px;\"><strong style=\"text-decoration: none;\">Yes!</strong></p><p class=\"footer\" style=\"font-size: 1px;\">Foot notes</p>"
SAMPLE_HTML = make_html(
    SAMPLE_STYLE,
    "<h1>Big Text</h1><p><strong>Yes!</strong></p><p class=\"footer\">Foot notes</p>"
)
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
EXPECTED_INLINED_FRAGMENT = "<main>\n<h1 style=\"color: blue;\">Hello</h1>\n<section>\n<p style=\"color: red;\">who am i</p>\n</section>\n</main>"

funcs = [
  ["CSSInline::inline", ->(html, **kwargs){ CSSInline::inline(html, **kwargs) }],
  ["CSSInline::inline_many", ->(html, **kwargs){ CSSInline::inline_many([html, html], **kwargs) }],
  ["CSSInline::CSSInliner::inline", ->(html, **kwargs){ CSSInline::CSSInliner.new(**kwargs).inline(html) }],
  ["CSSInline::CSSInliner::inline_many", ->(html, **kwargs){ CSSInline::CSSInliner.new(**kwargs).inline_many([html, html]) }],
]

test_cases = [
  ["keep style tags", { keep_style_tags: true }, make_html(SAMPLE_STYLE, SAMPLE_INLINED)],
  ["drop style tags", {}, "<html><head></head><body>#{SAMPLE_INLINED}</body></html>"]
]

RSpec.describe 'CssInline' do
  funcs.each do |(fname, func)|
    test_cases.each do |(name, kwargs, expected)|
      it "Inline CSS - #{fname} - #{name}" do
        result = func.call(SAMPLE_HTML, **kwargs)
        result = result[0] if result.is_a? Array
        expect(result).to eq(expected)
      end
    end
  end

  it 'Uses optional keyword arguments for configuration' do
    inliner = CSSInline::CSSInliner.new(keep_style_tags: true)
    inlined = inliner.inline(SAMPLE_HTML)
    expected = make_html(
      SAMPLE_STYLE,
      SAMPLE_INLINED
    )
    expect(inlined).to eq(expected)
  end

  it 'Inlines multiple documents in parallel' do
    inliner = CSSInline::CSSInliner.new(keep_style_tags: true)
    inlined = inliner.inline_many([SAMPLE_HTML, SAMPLE_HTML])
    expected = make_html(
      SAMPLE_STYLE,
      SAMPLE_INLINED
    )
    expect(inlined[0]).to eq(expected)
    expect(inlined[1]).to eq(expected)
  end

  it 'Inlines CSS into HTML fragments' do
    inlined = CSSInline::inline_fragment(FRAGMENT, CSS)
    expect(inlined).to eq(EXPECTED_INLINED_FRAGMENT)
  end

  it 'Inlines CSS into HTML fragments via method' do
    inliner = CSSInline::CSSInliner.new()
    inlined = inliner.inline_fragment(FRAGMENT, CSS)
    expect(inlined).to eq(EXPECTED_INLINED_FRAGMENT)
  end

  it 'Raises an error on HTML fragments with keep_at_rules' do
    expect {
      CSSInline::inline_fragment(FRAGMENT, CSS, keep_at_rules: true)
    }.to raise_error(CSSInline::UnsupportedFragmentOptionError, '`keep_at_rules` is not supported for fragment inlining')
  end

  it 'Inlines CSS into multiple HTML fragments in parallel' do
    inlined = CSSInline::inline_many_fragments([FRAGMENT, FRAGMENT], CSS)
    expect(inlined[0]).to eq(EXPECTED_INLINED_FRAGMENT)
    expect(inlined[1]).to eq(EXPECTED_INLINED_FRAGMENT)
  end

  it 'Inlines CSS into multiple HTML fragments in parallel via method' do
    inliner = CSSInline::CSSInliner.new()
    inlined = inliner.inline_many_fragments([FRAGMENT, FRAGMENT], CSS)
    expect(inlined[0]).to eq(EXPECTED_INLINED_FRAGMENT)
    expect(inlined[1]).to eq(EXPECTED_INLINED_FRAGMENT)
  end

  [
    ["http://127.0.0.1:1234/external.css", {}],
    ["../../crates/css-inline/tests/external.css", {}],
    ["external.css", {"base_url": "http://127.0.0.1:1234"}]
  ].each do |href, kwargs|
      it "Resolves remote stylesheets: #{href}" do
        # Fails with the following on Windows:
        # error trying to connect: tcp set_nonblocking error: An operation was attempted on something that is not a socket. (os error 10038)
        skip 'Skipping on Windows' if RUBY_PLATFORM =~ /mswin|mingw|cygwin/
        inlined = CSSInline::inline("<html>
<head>
<link href=\"#{href}\" rel=\"stylesheet\">
<style>
h2 { color: red; }
</style>
</head>
<body>
<h1>Big Text</h1>
<h2>Smaller Text</h2>
</body>
</html>", **kwargs)
        expect(inlined).to eq('''<html><head>


</head>
<body>
<h1 style="color: blue;">Big Text</h1>
<h2 style="color: red;">Smaller Text</h2>

</body></html>''')
      end
  end

  it 'Caches remote stylesheets' do
    inliner = CSSInline::CSSInliner.new(cache: CSSInline::StylesheetCache.new(size: 5))
    expect(inliner.inline(SAMPLE_HTML)).to eq("<html><head></head><body>#{SAMPLE_INLINED}</body></html>")
  end

  it 'Caches remote stylesheets with default' do
    inliner = CSSInline::CSSInliner.new(cache: CSSInline::StylesheetCache.new())
    expect(inliner.inline(SAMPLE_HTML)).to eq("<html><head></head><body>#{SAMPLE_INLINED}</body></html>")
  end

  [
    0,
    -1,
    "foo"
  ].each do |size|
    it "Errors on invalid cache size - #{size}" do
      expect { CSSInline::CSSInliner.new(cache: CSSInline::StylesheetCache.new(size: size)) }.to raise_error('Cache size must be an integer greater than zero')
    end
  end

  [
    ["CSSInline::inline", ->(**kwargs){ CSSInline::inline(SAMPLE_HTML, **kwargs) }],
    ["CSSInline::inline_fragment", ->(**kwargs){ CSSInline::inline_fragment(FRAGMENT, CSS, **kwargs) }],
    ["CSSInline::inline_many", ->(**kwargs){ CSSInline::inline_many([SAMPLE_HTML], **kwargs) }],
    ["CSSInline::inline_many_fragments", ->(**kwargs){ CSSInline::inline_many_fragments([FRAGMENT], CSS, **kwargs) }],
  ].each do |(fname, func)|
    [["a StylesheetCache", CSSInline::StylesheetCache.new], ["nil", nil]].each do |(label, cache)|
      it "Errors on cache: #{label} in #{fname}" do
        expect { func.call(cache: cache) }.to raise_error(ArgumentError, '`cache` is only supported by `CSSInliner`')
      end
    end
  end

  it 'Runs initialize of CSSInliner subclasses' do
    subclass = Class.new(CSSInline::CSSInliner) do
      attr_reader :initialized

      def initialize(**kwargs)
        super(keep_style_tags: true, **kwargs)
        @initialized = true
      end
    end
    inliner = subclass.new
    expect(inliner.initialized).to be true
    expect(inliner.inline(SAMPLE_HTML)).to eq(make_html(SAMPLE_STYLE, SAMPLE_INLINED))
  end

  it 'Runs initialize of StylesheetCache subclasses' do
    subclass = Class.new(CSSInline::StylesheetCache) do
      attr_reader :initialized

      def initialize
        super(size: 2)
        @initialized = true
      end
    end
    cache = subclass.new
    expect(cache.initialized).to be true
    expect(CSSInline::CSSInliner.new(cache: cache).inline(SAMPLE_HTML)).to eq("<html><head></head><body>#{SAMPLE_INLINED}</body></html>")
  end

  [
    ["CSSInliner", -> { CSSInline::CSSInliner.new }],
    ["StylesheetCache", -> { CSSInline::StylesheetCache.new }],
  ].each do |(name, build)|
    %i[dup clone].each do |copy|
      it "Errors on #{copy} of #{name}" do
        expect { build.call.public_send(copy) }.to raise_error(TypeError, "can't copy CSSInline::#{name}")
      end
    end
  end

  it 'Errors on an uninitialized CSSInliner' do
    expect { CSSInline::CSSInliner.allocate.inline(SAMPLE_HTML) }.to raise_error(TypeError, 'uninitialized CSSInline::CSSInliner')
  end

  it 'Inlines inside a Ractor' do
    ractor = Ractor.new(SAMPLE_HTML) { |html| CSSInline::inline(html) }
    result = ractor.respond_to?(:value) ? ractor.value : ractor.take
    expect(result).to eq("<html><head></head><body>#{SAMPLE_INLINED}</body></html>")
  end

  it 'Exposes the gem version' do
    gemspec = Gem::Specification.load(File.expand_path("../css_inline.gemspec", __dir__))
    expect(CSSInline::VERSION).to eq(gemspec.version.to_s)
    expect(CSSInline::VERSION).to be_frozen
  end

  it 'Errors on unknown StylesheetCache options' do
    expect { CSSInline::StylesheetCache.new(sz: 5) }.to raise_error(ArgumentError, 'unknown option `sz`')
  end

  it 'Errors on unknown options' do
    expect { CSSInline::CSSInliner.new(keep_style_tag: true) }.to raise_error(ArgumentError, 'unknown option `keep_style_tag`')
  end

  %w[
    inline_style_tags keep_style_tags keep_link_tags keep_at_rules minify_css load_remote_stylesheets
    remove_inlined_selectors css_to_attributes apply_width_attributes apply_height_attributes
    resolve_css_variables keep_classes remove_unused_at_rules keep_ids keep_important
  ].each do |name|
    it "Errors on a non-boolean #{name}" do
      expect { CSSInline::CSSInliner.new(name.to_sym => "no") }.to raise_error(TypeError, "`#{name}` must be true, false or nil")
    end

    it "Accepts true, false and nil for #{name}" do
      [true, false, nil].each do |value|
        expect { CSSInline::CSSInliner.new(name.to_sym => value) }.not_to raise_error
      end
    end
  end

  it 'Errors on a non-boolean option in module functions' do
    expect { CSSInline::inline(SAMPLE_HTML, keep_style_tags: "no") }.to raise_error(TypeError, "`keep_style_tags` must be true, false or nil")
  end

  it 'Shows the stylesheet location in base url errors' do
    expect { CSSInline::CSSInliner.new(base_url: 'foo') }.to raise_error(CSSInline::InvalidUrlError, 'relative URL without a base: foo')
  end

  it 'Shows the stylesheet location in network errors' do
    expect {
        CSSInline::CSSInliner.new.inline('''
        <html>
        <head>
        <link href="http:" rel="stylesheet">
        </head>
        <body>
        </body>
        </html>
        ''')
    }.to raise_error(CSSInline::NetworkError, 'builder error: http:')
  end

  it 'Raises MissingStylesheetError for a missing stylesheet file' do
    expect {
      CSSInline::inline('<html><head><link href="spec/missing.css" rel="stylesheet"></head><body></body></html>')
    }.to raise_error(CSSInline::MissingStylesheetError, 'Missing stylesheet file: spec/missing.css')
  end

  it 'Raises IoError for an unreadable stylesheet' do
    expect {
      CSSInline::inline('<html><head><link href="spec" rel="stylesheet"></head><body></body></html>')
    }.to raise_error(CSSInline::IoError)
  end

  %w[MissingStylesheetError IoError NetworkError UnsupportedFragmentOptionError InvalidUrlError].each do |name|
    it "#{name} is an InlineError and not an ArgumentError" do
      error = CSSInline.const_get(name)
      expect(error.ancestors).to include(CSSInline::InlineError, StandardError)
      expect(error.ancestors).not_to include(ArgumentError)
    end
  end

  it 'Removes inlined selectors' do
    html = '<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(remove_inlined_selectors: true)
    result = inliner.inline(html)
    expect(result).to eq('<html><head><style>h2 { color: red; }</style></head><body><h1 style="color: blue;">Test</h1></body></html>')
  end

  it 'Rewrites relative URLs to absolute ones' do
    html = '<html><head></head><body><a href="page.html"><img src="/logo.png"></a></body></html>'
    inliner = CSSInline::CSSInliner.new(rewrite_urls_against: 'https://example.com/mail/')
    result = inliner.inline(html)
    expect(result).to eq('<html><head></head><body><a href="https://example.com/mail/page.html"><img src="https://example.com/logo.png"></a></body></html>')
  end

  it 'Errors on a relative rewrite_urls_against value' do
    expect { CSSInline::CSSInliner.new(rewrite_urls_against: 'mail/') }.to raise_error(CSSInline::InvalidUrlError, 'relative URL without a base: mail/')
  end

  it 'Removes classes' do
    html = '<html><head><style>.a { color: blue; }</style></head><body><h1 class="a">Test</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(keep_classes: false)
    result = inliner.inline(html)
    expect(result).to eq('<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>')
  end

  it 'Removes ids' do
    html = '<html><head><style>#a { color: blue; }</style></head><body><h1 id="a">Test</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(keep_ids: false)
    result = inliner.inline(html)
    expect(result).to eq('<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>')
  end

  it 'Removes !important from inlined declarations' do
    html = '<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(keep_important: false)
    result = inliner.inline(html)
    expect(result).to eq('<html><head></head><body><h1 style="color: blue;">T</h1></body></html>')
  end

  it 'Adds HTML attributes that repeat inlined CSS' do
    html = '<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head><body><table><tr><td>a</td></tr></table></body></html>'
    inliner = CSSInline::CSSInliner.new(css_to_attributes: true)
    result = inliner.inline(html)
    expect(result).to eq('<html><head></head><body><table align="center" style="margin: 0 auto;"><tbody><tr><td bgcolor="#ff0000" style="background-color: #ff0000;">a</td></tr></tbody></table></body></html>')
  end

  %w[apply_width_attributes apply_height_attributes].each do |name|
    it "Warns that #{name} is deprecated" do
      expect { CSSInline::CSSInliner.new(name.to_sym => true) }.to output(/`#{name}` is deprecated, use `css_to_attributes`/).to_stderr
    end
  end

  tag_handling_style = '<style>h1 { color: blue; } h1:hover { color: red; }</style>'
  tag_handling_html = "<html><head>#{tag_handling_style}</head><body><h1>T</h1></body></html>"
  tag_handling_link = '<link rel="stylesheet" href="missing.css">'
  inlined_h1 = '<h1 style="color: blue;">T</h1>'

  {
    'keep' => [tag_handling_style, '<h1>T</h1>'],
    'remove' => ['', '<h1>T</h1>'],
    'inline' => ['', inlined_h1]
  }.each do |value, (head, body)|
    it "Handles style tags with #{value}" do
      expected = "<html><head>#{head}</head><body>#{body}</body></html>"
      expect(CSSInline.inline(tag_handling_html, style_tags: value)).to eq(expected)
      expect(CSSInline::CSSInliner.new(style_tags: value).inline(tag_handling_html)).to eq(expected)
    end
  end

  { 'keep' => tag_handling_link, 'remove' => '' }.each do |value, head|
    it "Handles link tags with #{value}" do
      html = "<html><head>#{tag_handling_link}</head><body><h1>T</h1></body></html>"
      expect(CSSInline.inline(html, link_tags: value)).to eq("<html><head>#{head}</head><body><h1>T</h1></body></html>")
    end
  end

  %w[style_tags link_tags].each do |name|
    it "Rejects an unknown #{name} value" do
      expect { CSSInline::CSSInliner.new(name.to_sym => 'drop') }.to raise_error(ArgumentError, 'unknown tag handling `drop`, expected one of: keep, remove, inline')
    end
  end

  keep_uninlined_css_style = '<style>h1 { color: blue; } h1:hover { color: red; } .unused { color: red; } ' \
                             '@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>'
  keep_uninlined_css_html = "<html><head>#{keep_uninlined_css_style}</head><body><h1>T</h1></body></html>"

  {
    'none' => '',
    'at_rules' => '<style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>',
    'used_at_rules' => '<style>@media (max-width: 600px) { h1 { color: red; } }</style>',
    'all' => "<style>h1:hover { color: red; }\n.unused { color: red; }\n" \
             '@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>',
    'used' => "<style>h1:hover { color: red; }\n@media (max-width: 600px) { h1 { color: red; } }</style>"
  }.each do |value, head|
    it "Keeps uninlined CSS with #{value}" do
      expected = "<html><head>#{head}</head><body>#{inlined_h1}</body></html>"
      expect(CSSInline.inline(keep_uninlined_css_html, keep_uninlined_css: value)).to eq(expected)
      expect(CSSInline::CSSInliner.new(keep_uninlined_css: value).inline(keep_uninlined_css_html)).to eq(expected)
    end
  end

  it 'Rejects an unknown keep_uninlined_css value' do
    expect { CSSInline::CSSInliner.new(keep_uninlined_css: 'some') }.to raise_error(ArgumentError, 'unknown keep_uninlined_css value `some`, expected one of: none, at_rules, used_at_rules, all, used')
  end

  at_rules_without_inlining = '; `<style>` at-rules are no longer kept: `style_tags: "inline"` keeps them and inlines the other rules'
  [
    [{ inline_style_tags: false }, [deprecated('inline_style_tags', 'style_tags: "remove", link_tags: "inline", keep_uninlined_css: "none"')]],
    [{ inline_style_tags: false, keep_style_tags: true }, %w[inline_style_tags keep_style_tags].map { |option| deprecated(option, 'style_tags: "keep", link_tags: "inline", keep_uninlined_css: "none"') }],
    [{ keep_style_tags: true }, [deprecated('keep_style_tags', 'style_tags: "inline", link_tags: "inline", keep_uninlined_css: "all"')]],
    [{ remove_inlined_selectors: true, remove_unused_at_rules: true }, %w[remove_inlined_selectors remove_unused_at_rules].map { |option| deprecated(option, 'style_tags: "inline", link_tags: "inline", keep_uninlined_css: "used"') }],
    [{ keep_at_rules: true }, [deprecated('keep_at_rules', 'style_tags: "inline", link_tags: "inline", keep_uninlined_css: "at_rules"')]],
    [{ keep_at_rules: true, remove_unused_at_rules: true }, %w[keep_at_rules remove_unused_at_rules].map { |option| deprecated(option, 'style_tags: "inline", link_tags: "inline", keep_uninlined_css: "used_at_rules"') }],
    [{ inline_style_tags: false, keep_at_rules: true }, %w[inline_style_tags keep_at_rules].map { |option| deprecated(option, 'style_tags: "remove", link_tags: "inline", keep_uninlined_css: "at_rules"', at_rules_without_inlining) }],
    [{ load_remote_stylesheets: false }, [deprecated('load_remote_stylesheets', 'style_tags: "inline", link_tags: "remove", keep_uninlined_css: "none"')]],
    [{ keep_link_tags: true }, [deprecated('keep_link_tags', 'style_tags: "inline", keep_uninlined_css: "none"', ' with `link_tags: "inline"` (stylesheet loaded, `<link>` removed) or `link_tags: "keep"` (`<link>` kept, not loaded)')]],
    [{ keep_at_rules: true, style_tags: 'inline' }, [deprecated('keep_at_rules', 'style_tags: "inline", link_tags: "inline", keep_uninlined_css: "at_rules"')]]
  ].each do |options, expected|
    it "Prints the replacement of #{options}" do
      expect(warnings_in_new_process("CSSInline::CSSInliner.new(**#{options.inspect})")).to eq(expected)
    end
  end

  it 'Warns about each deprecated option once per process' do
    caught = warnings_in_new_process(<<~RUBY)
      CSSInline.inline('<h1>a</h1>', keep_at_rules: true)
      CSSInline::CSSInliner.new(keep_at_rules: false, remove_unused_at_rules: true)
      CSSInline.inline_many(['<h1>a</h1>'], remove_unused_at_rules: false)
    RUBY
    expect(caught.map { |message| message.split(';').first }).to eq(['`keep_at_rules` is deprecated', '`remove_unused_at_rules` is deprecated'])
  end

  {
    inline_style_tags: true,
    keep_style_tags: false,
    remove_inlined_selectors: false,
    keep_link_tags: false,
    load_remote_stylesheets: true,
    keep_at_rules: false,
    remove_unused_at_rules: false
  }.each do |name, default|
    it "Warns that #{name} is deprecated when set to its default" do
      expect(warnings_in_new_process("CSSInline::CSSInliner.new(#{name}: #{default})")).to eq([deprecated(name, 'style_tags: "inline", link_tags: "inline", keep_uninlined_css: "none"')])
    end
  end

  %w[apply_width_attributes apply_height_attributes].each do |name|
    it "Warns that #{name} is deprecated when set to its default" do
      expect { CSSInline::CSSInliner.new(name.to_sym => false) }.to output(/`#{name}` is deprecated/).to_stderr
    end
  end

  default_changes = 'This output depends on defaults that change in css-inline 1.0; to keep it, pass `%s`'
  media_rule_html = '<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style></head><body><h1>a</h1></body></html>'
  print_link_html = '<html><head><link rel="stylesheet" media="print" href="print.css"></head><body><h1>a</h1></body></html>'
  loaded_link_html = '<html><head><link rel="stylesheet" href="../css-inline/tests/external.css"></head><body><h1>a</h1></body></html>'

  [
    [media_rule_html, {}, 'keep_uninlined_css: "none"'],
    [print_link_html, {}, 'keep_uninlined_css: "none", link_tags: "inline"'],
    [loaded_link_html, {}, 'link_tags: "inline"'],
    [media_rule_html, { style_tags: 'inline' }, 'keep_uninlined_css: "none"'],
    [print_link_html, { keep_uninlined_css: 'none' }, 'link_tags: "inline"'],
    [media_rule_html, { keep_uninlined_css: 'none' }, nil],
    [media_rule_html, { keep_at_rules: false }, nil],
    [print_link_html, { link_tags: 'inline', keep_uninlined_css: 'none' }, nil]
  ].each do |html, options, call|
    it "Warns about default changes for #{html} with #{options}" do
      caught = warnings_in_new_process("CSSInline.inline(#{html.inspect}, **#{options.inspect})").grep_v(/is deprecated/)
      expect(caught).to eq(call.nil? ? [] : [format(default_changes, call)])
    end
  end

  [
    'CSSInline.inline(HTML)',
    "CSSInline.inline_fragment(HTML, '')",
    'CSSInline.inline_many([HTML])',
    "CSSInline.inline_many_fragments([HTML], '')",
    'CSSInline::CSSInliner.new.inline(HTML)',
    "CSSInline::CSSInliner.new.inline_fragment(HTML, '')",
    'CSSInline::CSSInliner.new.inline_many([HTML])',
    "CSSInline::CSSInliner.new.inline_many_fragments([HTML], '')"
  ].each do |code|
    it "Warns about default changes once per process with #{code}" do
      caught = warnings_in_new_process("HTML = #{media_rule_html.inspect}\n#{code}\n#{code}\nCSSInline.inline(#{print_link_html.inspect})")
      expect(caught).to eq([format(default_changes, 'keep_uninlined_css: "none"')])
    end
  end

  it 'Does not warn without deprecated options' do
    expect { CSSInline::CSSInliner.new.inline(tag_handling_html) }.not_to output.to_stderr
  end

  keep_at_rules_html = '<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style></head><body><h1>T</h1></body></html>'

  it 'Keeps at-rules in a new style tag without the new options' do
    expect(CSSInline.inline(keep_at_rules_html, keep_at_rules: true)).to eq('<html><head><style>@media (max-width: 600px) { h1 { color: red; } } </style></head><body><h1 style="color: blue;">T</h1></body></html>')
  end

  it 'Resolves keep_at_rules with the new options' do
    expect(CSSInline.inline(keep_at_rules_html, keep_at_rules: true, style_tags: 'inline')).to eq(CSSInline.inline(keep_at_rules_html, keep_uninlined_css: 'at_rules'))
  end

  [
    [{ keep_at_rules: false, keep_uninlined_css: 'at_rules' }, '`keep_at_rules=false` conflicts with `keep_uninlined_css="at_rules"`; remove `keep_at_rules`'],
    [{ keep_link_tags: true, style_tags: 'inline' }, '`keep_link_tags=true` without `load_remote_stylesheets=false` needs `link_tags`: "inline" loads the stylesheet and removes the `<link>`, "keep" keeps the `<link>` without loading it']
  ].each do |options, message|
    it "Rejects #{options.keys.first} conflicting with #{options.keys.last}" do
      expect { CSSInline.inline(keep_at_rules_html, **options) }.to raise_error(ArgumentError, message)
    end
  end

  it 'Removes unused rules from kept at-rules' do
    html = '<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(keep_at_rules: true, remove_unused_at_rules: true)
    result = inliner.inline(html)
    expect(result).to eq('<html><head><style>@media print { h1 { color: blue; } } </style></head><body><h1>Test</h1></body></html>')
  end

  it 'Keeps CSS variables by default' do
    html = '<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>'
    result = CSSInline::inline(html)
    expect(result).to eq('<html style="--c: red;"><head></head><body><h1 style="color: var(--c);">Test</h1></body></html>')
  end

  it 'Resolves CSS variables' do
    html = '<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(resolve_css_variables: true)
    result = inliner.inline(html)
    expect(result).to eq('<html><head></head><body><h1 style="color: red;">Test</h1></body></html>')
    expect(result).not_to include('var(')
    expect(result).not_to include('--c')
  end

  it 'Inlines rules from media blocks that apply to the media type' do
    html = '<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>'
    inliner = CSSInline::CSSInliner.new(media_type: 'print')
    expect(inliner.inline(html)).to eq('<html><head></head><body><h1 style="color: red;">Test</h1></body></html>')
  end

  it 'Keeps template code in the listed syntaxes as written' do
    html = '<html><head><style>td { color: red; }</style></head><body><table>{% for x in xs %}<tr><td>[[ x ]]</td></tr>{% endfor %}</table></body></html>'
    inliner = CSSInline::CSSInliner.new(template_syntax: ['jinja'], template_delimiters: [['[[', ']]']])
    expect(inliner.inline(html)).to eq('<html><head></head><body><table>{% for x in xs %}<tbody><tr><td style="color: red;">[[ x ]]</td></tr>{% endfor %}</tbody></table></body></html>')
  end

  it 'Rejects an unknown template syntax' do
    expect { CSSInline::CSSInliner.new(template_syntax: ['django']) }.to raise_error(ArgumentError, 'unknown template syntax `django`, expected one of: handlebars, jinja, erb, php, blade, freemarker')
  end

end
