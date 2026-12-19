<?php

declare(strict_types=1);

namespace CssInline;

/**
 * Library version.
 */
const VERSION = '0.29.1';

/**
 * Inline CSS from a style tag into matching elements.
 */
function inline(string $html): string {}

/**
 * Inline CSS into an HTML fragment.
 */
function inlineFragment(string $html, string $css): string {}

/**
 * Inline CSS from style tags into matching elements for multiple HTML documents.
 *
 * @template TKey of array-key
 * @param array<TKey, string> $htmls
 * @return array<TKey, string>
 */
function inlineMany(array $htmls): array {}

/**
 * Inline CSS into multiple HTML fragments.
 *
 * @template TKey of array-key
 * @param array<TKey, string> $htmls
 * @return array<TKey, string>
 */
function inlineManyFragments(array $htmls, string $css): array {}

/**
 * Exception thrown when CSS inlining fails.
 */
class InlineError extends \Exception {}

/**
 * A stylesheet file does not exist.
 */
class MissingStylesheetError extends InlineError {}

/**
 * A stylesheet file cannot be read.
 */
class IoError extends InlineError {}

/**
 * A remote stylesheet cannot be loaded.
 */
class NetworkError extends InlineError {}

/**
 * An option is not supported for fragment inlining.
 */
class UnsupportedFragmentOptionError extends InlineError {}

/**
 * `baseUrl` or `rewriteUrlsAgainst` is not a valid URL.
 */
class InvalidUrlError extends InlineError {}

/**
 * Cache for external stylesheets.
 */
final class StylesheetCache
{
    /**
     * @param int $size Maximum number of stylesheets to cache
     */
    public function __construct(int $size) {}
}

/**
 * High-performance CSS inliner.
 */
final class CssInliner
{
    /**
     * @param bool|null $inlineStyleTags @deprecated Use $styleTags: 'inline' for true, 'remove' or 'keep' for false; set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Whether to inline CSS from "style" tags
     * @param bool|null $keepStyleTags @deprecated Use $styleTags 'keep' without inlining, or $keepUninlinedCss 'all' with it ('used' with $removeUnusedAtRules); set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Keep "style" tags after inlining
     * @param bool|null $keepLinkTags @deprecated Use $linkTags: 'keep' keeps the tag without loading the stylesheet, 'inline' loads it and removes the tag; set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Keep "link" tags after inlining
     * @param bool|null $keepAtRules @deprecated Use $keepUninlinedCss 'at_rules' ('used_at_rules' with $removeUnusedAtRules); set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Keep "at-rules" (e.g., @media) after inlining
     * @param bool $minifyCss Remove trailing semicolons and spaces
     * @param bool|null $loadRemoteStylesheets @deprecated Use $linkTags: 'inline' for true, 'remove' or 'keep' for false; set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Whether to load remote stylesheets
     * @param string|null $baseUrl Base URL for resolving relative URLs
     * @param string|null $extraCss Additional CSS to inline
     * @param int $preallocateNodeCapacity Pre-allocate capacity for HTML nodes
     * @param StylesheetCache|null $cache Cache for external stylesheets
     * @param bool|null $removeInlinedSelectors @deprecated Use $keepUninlinedCss 'all' ('used' with $removeUnusedAtRules); set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Remove selectors that were successfully inlined from style blocks
     * @param bool $cssToAttributes Add HTML attributes that repeat inlined CSS, such as bgcolor and align, for email clients that ignore it
     * @param bool $applyWidthAttributes @deprecated Use $cssToAttributes. Add width HTML attributes from CSS width properties on supported elements
     * @param bool $applyHeightAttributes @deprecated Use $cssToAttributes. Add height HTML attributes from CSS height properties on supported elements
     * @param bool $resolveCssVariables Replace var() references with the values of the custom properties they refer to and drop the --* declarations
     * @param string|null $mediaType Inline rules from @media blocks that apply to this media type
     * @param bool $keepClasses Keep class attributes in the output
     * @param bool|null $removeUnusedAtRules @deprecated Use $keepUninlinedCss 'used_at_rules' or 'used'; set both $linkTags and $keepUninlinedCss, their defaults change in 1.0. Remove rules that match no element from the conditional at-rules (@media, @supports, ...) kept in the output
     * @param bool $keepIds Keep id attributes in the output
     * @param bool $keepImportant Keep !important in declarations inlined from stylesheets
     * @param string|null $rewriteUrlsAgainst Rewrite relative URLs to absolute ones against this base
     * @param list<string>|null $templateSyntax Keep template code in these syntaxes as written: handlebars, jinja, erb, php, blade or freemarker
     * @param list<array{string, string}>|null $templateDelimiters Keep template code between these start and end delimiters as written
     * @param 'keep'|'remove'|'inline'|null $styleTags What happens to style tags and their CSS: keep, remove or inline (default)
     * @param 'keep'|'remove'|'inline'|null $linkTags What happens to link tags and their CSS, with the same values as $styleTags
     * @param 'none'|'at_rules'|'used_at_rules'|'all'|'used'|null $keepUninlinedCss Which CSS that was not inlined stays in the output: none (default), at_rules, used_at_rules, all or used
     */
    public function __construct(
        ?bool $inlineStyleTags = null,
        ?bool $keepStyleTags = null,
        ?bool $keepLinkTags = null,
        ?bool $keepAtRules = null,
        bool $minifyCss = false,
        ?bool $loadRemoteStylesheets = null,
        ?string $baseUrl = null,
        ?string $extraCss = null,
        int $preallocateNodeCapacity = 32,
        ?StylesheetCache $cache = null,
        ?bool $removeInlinedSelectors = null,
        bool $cssToAttributes = false,
        bool $applyWidthAttributes = false,
        bool $applyHeightAttributes = false,
        bool $resolveCssVariables = false,
        ?string $mediaType = null,
        bool $keepClasses = true,
        ?bool $removeUnusedAtRules = null,
        bool $keepIds = true,
        bool $keepImportant = true,
        ?string $rewriteUrlsAgainst = null,
        ?array $templateSyntax = null,
        ?array $templateDelimiters = null,
        ?string $styleTags = null,
        ?string $linkTags = null,
        ?string $keepUninlinedCss = null,
    ) {}

    /**
     * Inline CSS from style tags into matching elements.
     */
    public function inline(string $html): string {}

    /**
     * Inline CSS into an HTML fragment.
     */
    public function inlineFragment(string $html, string $css): string {}

    /**
     * Inline CSS from style tags into matching elements for multiple HTML documents.
     *
     * @template TKey of array-key
     * @param array<TKey, string> $htmls
     * @return array<TKey, string>
     */
    public function inlineMany(array $htmls): array {}

    /**
     * Inline CSS into multiple HTML fragments.
     *
     * @template TKey of array-key
     * @param array<TKey, string> $htmls
     * @return array<TKey, string>
     */
    public function inlineManyFragments(array $htmls, string $css): array {}
}
