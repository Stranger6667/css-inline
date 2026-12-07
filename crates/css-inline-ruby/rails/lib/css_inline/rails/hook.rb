# frozen_string_literal: true

module CSSInline
  module Rails
    class Hook
      SKIP_HEADER = :skip_css_inline
      FALSEY = ["", "false", "0"].freeze

      attr_reader :message

      class << self
        # The ActionMailer interceptor interface: `delivering_email` for
        # `register_interceptor`, `previewing_email` for the preview variant.
        def delivering_email(message)
          new(message).perform
          message
        end

        alias_method :previewing_email, :delivering_email
        # premailer-rails' name, for apps that run the hook by hand.
        alias_method :perform, :delivering_email
      end

      def initialize(message)
        @message = message
      end

      def perform
        skip_inlining = skip?
        message.header[SKIP_HEADER] = nil
        return if skip_inlining

        inline_html_part if html_part
      end

      private

      # `Mail::Header#[]=` only deletes on `nil`, so `skip_css_inline: false`
      # still creates the field, with an empty value.
      #
      # Set twice, Mail returns an Array. The first is the action's own
      # `headers[]=`: ActionMailer appends mailer defaults after it.
      def skip?
        field = message.header[SKIP_HEADER]
        field = field.first if field.is_a?(Array)
        return false if field.nil?

        !FALSEY.include?(field.value.to_s.strip.downcase)
      end

      # Not `content_type.include?`: `multipart/related; type="text/html"`
      # contains "text/html" without being it, and `decoded` raises on it.
      def pure_html_message?
        message.mime_type == "text/html"
      end

      def html_part
        return @html_part if defined?(@html_part)

        @html_part = pure_html_message? ? message : message.html_part
      end

      # A part Mail already encoded keeps its transfer encoding through
      # `body=`, which would label the new plain HTML as, say, base64.
      #
      # With no declared charset Mail decodes to bytes; those are read as UTF-8,
      # and a body that is not valid UTF-8 is left as it is.
      def inline_html_part
        html = html_part.decoded
        html = html.dup.force_encoding(Encoding::UTF_8) if html.encoding == Encoding::BINARY
        return unless html.valid_encoding?

        html = CSSInline::Rails.inline(html, url_options: message.instance_variable_get(:@css_inline_url_options))
        html_part.content_transfer_encoding = nil
        html_part.body = html
        html_part.content_type = "text/html; charset=#{html.encoding}"
      end
    end
  end
end
