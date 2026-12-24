# frozen_string_literal: true

require "concurrent/map"
require "nokogiri"
require "uri"

module CSSInline
  module Rails
    # `css_inline` cannot fetch an `/assets/...` href; only the asset pipeline
    # can resolve one. So the hrefs are resolved here and handed over as
    # `extra_css`.
    module CSSHelper
      extend self

      HEAD_END = %r{</head\s*>}i
      LINK = /<link/i

      class FileNotFound < Error; end
      class UnknownStrategy < Error; end

      attr_accessor :cache
      self.cache = Concurrent::Map.new

      def css_for_html(html)
        css = stylesheet_urls(html).filter_map { |url| css_for_url(url) }
        css.join("\n") unless css.empty?
      end

      def css_for_url(url)
        return load_css(url) if CSSLoaders::App.reloading?

        cache.compute_if_absent(url) { load_css(url) }
      end

      private

      # `css_inline` removes stylesheet links anywhere, but parsing a whole body
      # costs about as much as inlining it, so `<head>` alone when no `<link`
      # follows it. Parsed only to read hrefs; `css_inline` gets the original.
      def stylesheet_urls(html)
        Nokogiri::HTML(link_scope(html))
          .css("link[rel]")
          .select { |link| link["rel"].casecmp?("stylesheet") }
          .reject { |link| link["data-css-inline"] == "ignore" }
          .map { |link| link["href"].to_s.strip }
          .reject(&:empty?)
          .select { |url| web_url?(url) }
      end

      def link_scope(html)
        head_end = HEAD_END.match(html)&.end(0)
        return html if head_end.nil? || html.match?(LINK, head_end)

        html[0, head_end]
      end

      # `data:` and `cid:` hrefs are not files any strategy can find.
      def web_url?(url)
        scheme = URI.parse(url).scheme
        scheme.nil? || %w[http https].include?(scheme)
      rescue URI::InvalidURIError
        false
      end

      # Sprockets reads precompiled files as binary and a custom strategy can
      # return anything, so the result is relabelled as UTF-8. A BOM goes:
      # css_inline reads it as part of the first selector.
      #
      # Like premailer-rails, the path decides, so a link on the asset host
      # resolves locally. An unresolved link with a host is someone else's,
      # such as a font CDN, and is skipped.
      def load_css(url)
        CSSInline::Rails.config.fetch(:strategies).each do |strategy|
          css = strategy_for(strategy).load(url)
          return String.new(css, encoding: Encoding::UTF_8).delete_prefix("\uFEFF") if css
        end
        return if URI.parse(url).host

        raise FileNotFound, %(Stylesheet "#{url}" could not be loaded by any strategy.)
      end

      # A name is a symbol, or a string from YAML config; anything else is a
      # strategy object of its own. An unknown name is a typo.
      def strategy_for(key)
        return key unless key.is_a?(Symbol) || key.is_a?(String)

        case key.to_sym
        when :filesystem then CSSLoaders::FileSystemLoader
        when :sprockets then CSSLoaders::SprocketsLoader
        when :propshaft then CSSLoaders::PropshaftLoader
        else raise UnknownStrategy, "Unknown css_inline-rails strategy: #{key.inspect}"
        end
      end
    end
  end
end
