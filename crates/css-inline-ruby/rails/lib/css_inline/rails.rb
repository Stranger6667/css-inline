# frozen_string_literal: true

require "css_inline"
require "action_mailer"
require "active_support/ordered_options"
require "action_dispatch/http/url"
# `action_mailer` only autoloads it; `Hook` needs `Mail::Part`.
require "mail"

module CSSInline
  module Rails
    class Error < StandardError; end

    # Fresh each call, so mutating `config` cannot reach the defaults.
    def self.default_config
      ActiveSupport::OrderedOptions.new.merge!(
        strategies: %i[filesystem sprockets propshaft],
        inline_options: {}
      )
    end

    # No writer: the Railtie hands this object out as `config.css_inline`.
    class << self
      attr_reader :config
    end
    @config = default_config

    # Called by the Railtie. Apps that order interceptors themselves can call
    # it earlier; Mail ignores a second registration.
    def self.register_interceptors
      ActionMailer::Base.include(MailerURLOptions)
      ActionMailer::Base.register_interceptor(Hook)
      ActionMailer::Base.register_preview_interceptor(Hook)
    end

    # `keep_uninlined_css: "at_rules"` by default: media queries cannot be
    # inlined, and dropping them breaks responsive and dark-mode mail.
    #
    # `url_options` are a mailer's `url_options`; the URL they build is the
    # default `rewrite_urls_against`, so relative links work in mail clients.
    def self.inline(html, url_options: nil)
      options = config.fetch(:inline_options, {}).to_h.symbolize_keys
      options[:keep_uninlined_css] = keep_uninlined_css_for(options) unless options.key?(:keep_uninlined_css)
      # Linked stylesheets come from the strategies as `extra_css`; css_inline never loads them.
      options.delete(:load_remote_stylesheets)
      link_tags = link_tags_for(options.delete(:keep_link_tags), options[:link_tags]&.to_s)
      feeds_links = link_tags == "inline"
      options[:link_tags] = feeds_links ? "remove" : link_tags
      unless options.key?(:rewrite_urls_against)
        base_url = base_url_for(url_options)
        options[:rewrite_urls_against] = base_url if base_url
      end
      # Configured `extra_css` is kept, not replaced by what the links resolved to.
      linked_css = CSSHelper.css_for_html(html) if feeds_links
      extra_css = [options[:extra_css], linked_css].compact.join("\n")
      options[:extra_css] = extra_css unless extra_css.empty?
      inliner_for(options).inline(html)
    end

    # The value the deprecated style options give, with `keep_at_rules: true`
    # when it is not set.
    def self.keep_uninlined_css_for(options)
      unused = options[:remove_unused_at_rules] == true
      if options[:inline_style_tags] != false && (options[:remove_inlined_selectors] == true || options[:keep_style_tags] == true)
        unused ? "used" : "all"
      elsif options[:keep_at_rules] != false
        unused ? "used_at_rules" : "at_rules"
      else
        "none"
      end
    end
    private_class_method :keep_uninlined_css_for

    # No `link_tags` value both keeps a `<link>` and inlines its stylesheet.
    def self.link_tags_for(keep_link_tags, link_tags)
      if keep_link_tags.nil?
        link_tags || "inline"
      elsif keep_link_tags
        if link_tags.nil?
          raise ArgumentError, "`keep_link_tags=true` needs `link_tags`: \"inline\" inlines the stylesheet and removes the `<link>`, \"keep\" keeps the `<link>` without inlining it"
        end
        raise ArgumentError, "`keep_link_tags=true` conflicts with `link_tags=\"#{link_tags}\"`; remove `keep_link_tags`" unless link_tags == "keep"
        link_tags
      else
        raise ArgumentError, "`keep_link_tags=false` conflicts with `link_tags=\"keep\"`; remove `keep_link_tags`" if link_tags == "keep"
        link_tags || "inline"
      end
    end
    private_class_method :link_tags_for

    # Emails that share a layout share options, so their stylesheets are parsed
    # once instead of per email.
    INLINERS_LIMIT = 16
    private_constant :INLINERS_LIMIT
    @inliners = {}
    @inliners_lock = Mutex.new

    # Least recently used inliners are dropped first.
    def self.inliner_for(options)
      @inliners_lock.synchronize do
        inliner = @inliners.delete(options) || CSSInline::CSSInliner.new(**options)
        @inliners[options] = inliner
        @inliners.shift if @inliners.size > INLINERS_LIMIT
        inliner
      end
    end
    private_class_method :inliner_for

    # The root URL that `*_url` helpers build from the same options. A
    # protocol-relative one is skipped: css_inline needs a scheme.
    def self.base_url_for(url_options)
      url_options = url_options.to_h.symbolize_keys
      return if url_options[:host].blank?

      base_url = ActionDispatch::Http::URL.full_url_for(url_options.except(:params, :anchor).merge(path: "/"))
      base_url unless base_url.start_with?("//")
    end
    private_class_method :base_url_for
  end
end

require "css_inline/rails/version"
require "css_inline/rails/css_loaders"
require "css_inline/rails/css_helper"
require "css_inline/rails/hook"
require "css_inline/rails/mailer_url_options"
require "css_inline/rails/railtie" if defined?(::Rails::Railtie)
