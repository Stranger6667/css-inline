# frozen_string_literal: true

module CSSInline
  module Rails
    # Keeps the mailer's `url_options` on the message for `Hook`, which only
    # sees the message.
    module MailerURLOptions
      extend ActiveSupport::Concern

      included do
        after_action do
          message.instance_variable_set(:@css_inline_url_options, url_options) if respond_to?(:url_options)
        end
      end
    end
  end
end
