# frozen_string_literal: true

require 'rspec'
require_relative "../lib/css_inline"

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
SAMPLE_UNINLINED = make_html('h2 { color: red; }', SAMPLE_INLINED)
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
  ["keep uninlined css", { keep_uninlined_css: 'all' }, SAMPLE_UNINLINED],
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
    inliner = CSSInline::CSSInliner.new(keep_uninlined_css: 'all')
    expect(inliner.inline(SAMPLE_HTML)).to eq(SAMPLE_UNINLINED)
  end

  it 'Inlines multiple documents in parallel' do
    inliner = CSSInline::CSSInliner.new(keep_uninlined_css: 'all')
    inlined = inliner.inline_many([SAMPLE_HTML, SAMPLE_HTML])
    expect(inlined[0]).to eq(SAMPLE_UNINLINED)
    expect(inlined[1]).to eq(SAMPLE_UNINLINED)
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

  it 'Inlines CSS into HTML fragments with kept at-rules' do
    inlined = CSSInline::inline_fragment(FRAGMENT, CSS, keep_uninlined_css: 'at_rules')
    expect(inlined).to eq(EXPECTED_INLINED_FRAGMENT)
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
    ["http://127.0.0.1:1234/external.css", { link_tags: "inline" }],
    ["../../crates/css-inline/tests/external.css", { link_tags: "inline" }],
    ["external.css", { base_url: "http://127.0.0.1:1234", link_tags: "inline" }]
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
    inliner = CSSInline::CSSInliner.new(link_tags: 'inline', cache: CSSInline::StylesheetCache.new(size: 5))
    expect(inliner.inline(SAMPLE_HTML)).to eq("<html><head></head><body>#{SAMPLE_INLINED}</body></html>")
  end

  it 'Caches remote stylesheets with default' do
    inliner = CSSInline::CSSInliner.new(link_tags: 'inline', cache: CSSInline::StylesheetCache.new())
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
        super(keep_uninlined_css: 'all', **kwargs)
        @initialized = true
      end
    end
    inliner = subclass.new
    expect(inliner.initialized).to be true
    expect(inliner.inline(SAMPLE_HTML)).to eq(SAMPLE_UNINLINED)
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
    expect(CSSInline::CSSInliner.new(link_tags: 'inline', cache: cache).inline(SAMPLE_HTML)).to eq("<html><head></head><body>#{SAMPLE_INLINED}</body></html>")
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

  {
    inline_style_tags: '`style_tags`',
    keep_style_tags: '`style_tags: "keep"`, or `keep_uninlined_css: "all"` with inlining',
    keep_link_tags: '`link_tags: "keep"`',
    keep_at_rules: '`keep_uninlined_css: "at_rules"`',
    load_remote_stylesheets: '`link_tags`',
    remove_inlined_selectors: '`keep_uninlined_css: "all"`',
    remove_unused_at_rules: '`keep_uninlined_css: "used_at_rules"` or `keep_uninlined_css: "used"`',
    apply_width_attributes: '`css_to_attributes`',
    apply_height_attributes: '`css_to_attributes`'
  }.each do |name, replacement|
    [
      ["CSSInline::CSSInliner.new", ->(**kwargs){ CSSInline::CSSInliner.new(**kwargs) }],
      ["CSSInline::inline", ->(**kwargs){ CSSInline::inline(SAMPLE_HTML, **kwargs) }],
      ["CSSInline::inline_fragment", ->(**kwargs){ CSSInline::inline_fragment(FRAGMENT, CSS, **kwargs) }],
      ["CSSInline::inline_many", ->(**kwargs){ CSSInline::inline_many([SAMPLE_HTML], **kwargs) }],
      ["CSSInline::inline_many_fragments", ->(**kwargs){ CSSInline::inline_many_fragments([FRAGMENT], CSS, **kwargs) }],
    ].each do |(fname, func)|
      it "Rejects the removed #{name} in #{fname}" do
        expect { func.call(name => true) }.to raise_error(ArgumentError, "`#{name}` was removed; use #{replacement}")
      end
    end
  end

  %w[minify_css css_to_attributes resolve_css_variables keep_classes keep_ids keep_important].each do |name|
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
    expect { CSSInline::inline(SAMPLE_HTML, keep_classes: "no") }.to raise_error(TypeError, "`keep_classes` must be true, false or nil")
  end

  it 'Shows the stylesheet location in base url errors' do
    expect { CSSInline::CSSInliner.new(base_url: 'foo') }.to raise_error(CSSInline::InvalidUrlError, 'relative URL without a base: foo')
  end

  it 'Shows the stylesheet location in network errors' do
    expect {
        CSSInline::CSSInliner.new(link_tags: 'inline').inline('''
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
      CSSInline::inline('<html><head><link href="spec/missing.css" rel="stylesheet"></head><body></body></html>', link_tags: 'inline')
    }.to raise_error(CSSInline::MissingStylesheetError, 'Missing stylesheet file: spec/missing.css')
  end

  it 'Raises IoError for an unreadable stylesheet' do
    expect {
      CSSInline::inline('<html><head><link href="spec" rel="stylesheet"></head><body></body></html>', link_tags: 'inline')
    }.to raise_error(CSSInline::IoError)
  end

  %w[MissingStylesheetError IoError NetworkError InvalidUrlError].each do |name|
    it "#{name} is an InlineError and not an ArgumentError" do
      error = CSSInline.const_get(name)
      expect(error.ancestors).to include(CSSInline::InlineError, StandardError)
      expect(error.ancestors).not_to include(ArgumentError)
    end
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
    inliner = CSSInline::CSSInliner.new(media_type: 'print', keep_uninlined_css: 'none')
    expect(inliner.inline(html)).to eq('<html><head></head><body><h1 style="color: red;">Test</h1></body></html>')
  end

  it 'Keeps template code in the listed syntaxes as written' do
    html = '<html><head><style>td { color: red; }</style></head><body><table>{% for x in xs %}<tr><td>[[ x ]]</td></tr>{% endfor %}</table></body></html>'
    inliner = CSSInline::CSSInliner.new(template_syntax: ['jinja'], template_delimiters: [['[[', ']]']])
    expect(inliner.inline(html)).to eq('<html><head></head><body><table>{% for x in xs %}<tbody><tr><td style="color: red;">[[ x ]]</td></tr>{% endfor %}</tbody></table></body></html>')
  end

  defaults_html = '<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style>' \
                  '<link rel="stylesheet" href="missing.css"></head><body><h1>T</h1></body></html>'

  it 'Keeps at-rules and link tags by default' do
    expected = '<html><head><style>@media (max-width: 600px) { h1 { color: red; } }</style>' \
               '<link rel="stylesheet" href="missing.css"></head><body><h1 style="color: blue;">T</h1></body></html>'
    expect(CSSInline.inline(defaults_html)).to eq(expected)
    expect(CSSInline::CSSInliner.new.inline(defaults_html)).to eq(expected)
  end

  def unused_loading_options_message(names)
    if names.length == 1
      return "`#{names[0]}` is used only with `link_tags=\"inline\"`: set `link_tags=\"inline\"` or remove it"
    end
    subject = names[0...-1].map { |name| "`#{name}`" }.join(', ') + " and `#{names[-1]}`"
    "#{subject} are used only with `link_tags=\"inline\"`: set `link_tags=\"inline\"` or remove them"
  end

  [['without link_tags', {}], ['with link_tags keep', { link_tags: 'keep' }], ['with link_tags remove', { link_tags: 'remove' }]].each do |(label, link_tags)|
    [
      ["CSSInline::inline", ->(**kwargs){ CSSInline::inline(defaults_html, **kwargs) }],
      ["CSSInline::inline_fragment", ->(**kwargs){ CSSInline::inline_fragment(defaults_html, '', **kwargs) }],
      ["CSSInline::inline_many", ->(**kwargs){ CSSInline::inline_many([defaults_html], **kwargs) }],
      ["CSSInline::inline_many_fragments", ->(**kwargs){ CSSInline::inline_many_fragments([defaults_html], '', **kwargs) }],
      ["CSSInline::CSSInliner#inline", ->(**kwargs){ CSSInline::CSSInliner.new(**kwargs).inline(defaults_html) }],
    ].each do |(fname, func)|
      it "Rejects base_url #{label} in #{fname}" do
        expect { func.call(base_url: 'http://127.0.0.1:1234/', **link_tags) }
          .to raise_error(ArgumentError, unused_loading_options_message(['base_url']))
      end
    end

    it "Rejects cache #{label}" do
      inliner = CSSInline::CSSInliner.new(cache: CSSInline::StylesheetCache.new, **link_tags)
      expect { inliner.inline(defaults_html) }.to raise_error(ArgumentError, unused_loading_options_message(['cache']))
    end
  end

  it 'Rejects base_url and cache without link_tags' do
    inliner = CSSInline::CSSInliner.new(base_url: 'http://127.0.0.1:1234/', cache: CSSInline::StylesheetCache.new)
    expect { inliner.inline(defaults_html) }
      .to raise_error(ArgumentError, unused_loading_options_message(['base_url', 'cache']))
  end

  it 'Accepts base_url and cache with link_tags inline' do
    inliner = CSSInline::CSSInliner.new(base_url: 'http://127.0.0.1:1234/', cache: CSSInline::StylesheetCache.new, link_tags: 'inline')
    expect(inliner.inline('<h1>a</h1>')).to eq('<html><head></head><body><h1>a</h1></body></html>')
  end

  it 'Rejects an unknown template syntax' do
    expect { CSSInline::CSSInliner.new(template_syntax: ['django']) }.to raise_error(ArgumentError, 'unknown template syntax `django`, expected one of: handlebars, jinja, erb, php, blade, freemarker')
  end

end
