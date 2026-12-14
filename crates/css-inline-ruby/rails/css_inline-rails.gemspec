# frozen_string_literal: true

require_relative "lib/css_inline/rails/version"

Gem::Specification.new do |spec|
  spec.name = "css_inline-rails"
  spec.version = CSSInline::Rails::VERSION
  spec.summary = "Fast CSS inliner for Rails emails"
  spec.description = <<~DESC
    Hooks `css_inline` into ActionMailer so that stylesheets linked from your
    mailer views are inlined into "style" attributes on delivery.
  DESC
  # `git ls-files`, so a new file under lib/ ships without editing this list.
  spec.files = `git ls-files -z -- lib LICENSE README.md CHANGELOG.md`.split("\x0")
  spec.require_paths = ["lib"]
  spec.authors = ["Dmitry Dygalo"]
  spec.email = ["dmitry@dygalo.dev"]
  spec.homepage = "https://github.com/Stranger6667/css-inline"
  spec.license = "MIT"
  spec.metadata = {
    "bug_tracker_uri" => "https://github.com/Stranger6667/css-inline/issues",
    "changelog_uri" => "https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby/rails/CHANGELOG.md",
    "source_code_uri" => "https://github.com/Stranger6667/css-inline/tree/master/crates/css-inline-ruby/rails",
    "funding_uri" => "https://github.com/sponsors/Stranger6667/",
    "rubygems_mfa_required" => "true"
  }

  spec.required_ruby_version = ">= 3.2.0"

  spec.add_dependency "actionmailer", ">= 7.1"
  # Released in lockstep: a 0.x minor bump may break the API, from 1.0 only a major bump does.
  major, minor = CSSInline::Rails::VERSION.split(".")
  spec.add_dependency "css_inline", (major == "0") ? "~> 0.#{minor}.0" : "~> #{major}.#{minor}"
  # Used read-only, to find `link` hrefs. Already present in any Rails app via
  # actionview -> rails-html-sanitizer -> loofah.
  spec.add_dependency "nokogiri", ">= 1.13"
end
