package org.cssinline;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Objects;

/** Configuration options for CSS inlining. */
public final class CssInlineConfig {
	/** Whether to inline CSS from "style" tags, or null when not set. */
	private final Boolean inlineStyleTags;

	/** Keep "style" tags after inlining, or null when not set. */
	private final Boolean keepStyleTags;

	/** Keep "link" tags after inlining, or null when not set. */
	private final Boolean keepLinkTags;

	/** Keep "at-rules" after inlining, or null when not set. */
	private final Boolean keepAtRules;

	/** Remove trailing semicolons and spaces between properties and values. */
	private final boolean minifyCss;

	/** Whether remote stylesheets should be loaded or not, or null when not set. */
	private final Boolean loadRemoteStylesheets;

	/** Used for loading external stylesheets via relative URLs. */
	private final String baseUrl;

	/** Additional CSS to inline. */
	private final String extraCss;

	/** External stylesheet cache size. */
	private final int cacheSize;

	/** Pre-allocate capacity for HTML nodes during parsing. */
	private final int preallocateNodeCapacity;

	/** Remove selectors that were successfully inlined from inline style blocks, or null when not set. */
	private final Boolean removeInlinedSelectors;

	/** Add HTML attributes that repeat inlined CSS for email clients that ignore it. */
	private final boolean cssToAttributes;

	/** Apply width HTML attributes from CSS width properties on supported elements. */
	private final boolean applyWidthAttributes;

	/** Apply height HTML attributes from CSS height properties on supported elements. */
	private final boolean applyHeightAttributes;

	/** Substitute var() references with the values of the custom properties they refer to and drop the --* declarations. */
	private final boolean resolveCssVariables;

	/** Inline rules from @media blocks that apply to this media type. */
	private final String mediaType;
	/** Keep class attributes in the output. */
	private final boolean keepClasses;
	/** Remove rules that match no element from the conditional at-rules (@media, @supports, ...) kept in the output, or null when not set. */
	private final Boolean removeUnusedAtRules;
	/** Keep id attributes in the output. */
	private final boolean keepIds;
	/** Keep !important in declarations inlined from stylesheets. */
	private final boolean keepImportant;
	/** Rewrite relative URLs to absolute ones against this base. */
	private final String rewriteUrlsAgainst;
	/** Lowercase names of the template syntaxes whose code is kept as written. */
	private final String[] templateSyntax;
	/** Start and end delimiters of template code kept as written, one pair after another. */
	private final String[] templateDelimiters;
	/** Lowercase name of what happens to "style" tags, or null for the default. */
	private final String styleTags;
	/** Lowercase name of what happens to "link" tags, or null for the default. */
	private final String linkTags;
	/** Lowercase name of which CSS that was not inlined stays in the output, or null for the default. */
	private final String keepUninlinedCss;

	private CssInlineConfig(Boolean inlineStyleTags, Boolean keepStyleTags, Boolean keepLinkTags,
			Boolean keepAtRules, boolean minifyCss, Boolean loadRemoteStylesheets, String baseUrl, String extraCss,
			int cacheSize, int preallocateNodeCapacity, Boolean removeInlinedSelectors,
			boolean cssToAttributes, boolean applyWidthAttributes, boolean applyHeightAttributes,
			boolean resolveCssVariables,
			String mediaType, boolean keepClasses, Boolean removeUnusedAtRules, boolean keepIds, boolean keepImportant,
			String rewriteUrlsAgainst, String[] templateSyntax, String[] templateDelimiters, String styleTags,
			String linkTags, String keepUninlinedCss) {
		this.inlineStyleTags = inlineStyleTags;
		this.keepStyleTags = keepStyleTags;
		this.keepLinkTags = keepLinkTags;
		this.keepAtRules = keepAtRules;
		this.minifyCss = minifyCss;
		this.loadRemoteStylesheets = loadRemoteStylesheets;
		this.baseUrl = baseUrl;
		this.extraCss = extraCss;
		this.cacheSize = cacheSize;
		this.preallocateNodeCapacity = preallocateNodeCapacity;
		this.removeInlinedSelectors = removeInlinedSelectors;
		this.cssToAttributes = cssToAttributes;
		this.applyWidthAttributes = applyWidthAttributes;
		this.applyHeightAttributes = applyHeightAttributes;
		this.resolveCssVariables = resolveCssVariables;
		this.mediaType = mediaType;
		this.keepClasses = keepClasses;
		this.removeUnusedAtRules = removeUnusedAtRules;
		this.keepIds = keepIds;
		this.keepImportant = keepImportant;
		this.rewriteUrlsAgainst = rewriteUrlsAgainst;
		this.templateSyntax = templateSyntax;
		this.templateDelimiters = templateDelimiters;
		this.styleTags = styleTags;
		this.linkTags = linkTags;
		this.keepUninlinedCss = keepUninlinedCss;
	}

	int cacheSize() {
		return cacheSize;
	}

	@Override
	public String toString() {
		return "CssInlineConfig{inlineStyleTags=" + inlineStyleTags
				+ ", keepStyleTags=" + keepStyleTags
				+ ", keepLinkTags=" + keepLinkTags
				+ ", keepAtRules=" + keepAtRules
				+ ", minifyCss=" + minifyCss
				+ ", loadRemoteStylesheets=" + loadRemoteStylesheets
				+ ", baseUrl=" + baseUrl
				+ ", extraCss=" + extraCss
				+ ", cacheSize=" + cacheSize
				+ ", preallocateNodeCapacity=" + preallocateNodeCapacity
				+ ", removeInlinedSelectors=" + removeInlinedSelectors
				+ ", cssToAttributes=" + cssToAttributes
				+ ", applyWidthAttributes=" + applyWidthAttributes
				+ ", applyHeightAttributes=" + applyHeightAttributes
				+ ", resolveCssVariables=" + resolveCssVariables
				+ ", mediaType=" + mediaType
				+ ", keepClasses=" + keepClasses
				+ ", removeUnusedAtRules=" + removeUnusedAtRules
				+ ", keepIds=" + keepIds
				+ ", keepImportant=" + keepImportant
				+ ", rewriteUrlsAgainst=" + rewriteUrlsAgainst
				+ ", templateSyntax=" + Arrays.toString(templateSyntax)
				+ ", templateDelimiters=" + Arrays.toString(templateDelimiters)
				+ ", styleTags=" + styleTags
				+ ", linkTags=" + linkTags
				+ ", keepUninlinedCss=" + keepUninlinedCss + "}";
	}

	/**
	 * Builder for creating {@link CssInlineConfig} instances.
	 */
	public static final class Builder {
		private Boolean inlineStyleTags = null;
		private Boolean keepStyleTags = null;
		private Boolean keepLinkTags = null;
		private Boolean keepAtRules = null;
		private boolean minifyCss = false;
		private Boolean loadRemoteStylesheets = null;
		private String baseUrl = null;
		private String extraCss = null;
		private int cacheSize = 0;
		private int preallocateNodeCapacity = 32;
		private Boolean removeInlinedSelectors = null;
		private boolean cssToAttributes = false;
		private boolean applyWidthAttributes = false;
		private boolean applyHeightAttributes = false;
		private boolean resolveCssVariables = false;
		private String mediaType = null;
		private boolean keepClasses = true;
		private Boolean removeUnusedAtRules = null;
		private boolean keepIds = true;
		private boolean keepImportant = true;
		private String rewriteUrlsAgainst = null;
		private final List<String> templateSyntax = new ArrayList<>();
		private final List<String> templateDelimiters = new ArrayList<>();
		private String styleTags = null;
		private String linkTags = null;
		private String keepUninlinedCss = null;

		/**
		 * Creates a new builder with default configuration values.
		 */
		public Builder() {
			// Default constructor for builder
		}

		/**
		 * What happens to "style" tags and their CSS. Default: {@link TagHandling#INLINE}.
		 *
		 * @param handling what happens to the tags
		 * @return this builder instance for method chaining
		 * @throws NullPointerException if {@code handling} is null
		 */
		public Builder setStyleTags(TagHandling handling) {
			this.styleTags = Objects.requireNonNull(handling, "handling").name().toLowerCase(Locale.ROOT);
			return this;
		}

		/**
		 * What happens to "link" tags and their CSS. Default: {@link TagHandling#INLINE}. Use
		 * {@link TagHandling#KEEP} or {@link TagHandling#REMOVE} for untrusted HTML: {@link TagHandling#INLINE}
		 * loads stylesheets over the network or from local files.
		 *
		 * @param handling what happens to the tags
		 * @return this builder instance for method chaining
		 * @throws NullPointerException if {@code handling} is null
		 */
		public Builder setLinkTags(TagHandling handling) {
			this.linkTags = Objects.requireNonNull(handling, "handling").name().toLowerCase(Locale.ROOT);
			return this;
		}

		/**
		 * Which CSS that was not inlined stays in the output. Inlined "style" tags keep it in place; inlined "link"
		 * tags and extraCss keep it in a new "style" tag at the end of "head". Default: {@link KeepUninlinedCss#NONE}.
		 *
		 * @param kept which CSS stays
		 * @return this builder instance for method chaining
		 * @throws NullPointerException if {@code kept} is null
		 */
		public Builder setKeepUninlinedCss(KeepUninlinedCss kept) {
			this.keepUninlinedCss = Objects.requireNonNull(kept, "kept").name().toLowerCase(Locale.ROOT);
			return this;
		}

		/**
		 * Whether to inline CSS from "style" tags.
		 * Sometimes HTML may include boilerplate styles that are not applicable
		 * in every scenario and it is useful to ignore them and use extraCss instead.
		 *
		 * @param b true to inline CSS from style tags, false to ignore them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setStyleTags(TagHandling)}: {@link TagHandling#INLINE} for true, {@link TagHandling#REMOVE} or {@link TagHandling#KEEP} for false; set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setInlineStyleTags(boolean b) {
			this.inlineStyleTags = b;
			return this;
		}

		/**
		 * Keep "style" tags after inlining.
		 *
		 * @param b true to preserve style tags, false to remove them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setStyleTags(TagHandling)} with {@link TagHandling#KEEP} without inlining, or {@link #setKeepUninlinedCss(KeepUninlinedCss)} with {@link KeepUninlinedCss#ALL} with it ({@link KeepUninlinedCss#USED} with {@link #setRemoveUnusedAtRules(boolean)}); set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setKeepStyleTags(boolean b) {
			this.keepStyleTags = b;
			return this;
		}

		/**
		 * Keep "link" tags after inlining.
		 *
		 * @param b true to preserve link tags, false to remove them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setLinkTags(TagHandling)}: {@link TagHandling#KEEP} keeps the tag without loading the stylesheet, {@link TagHandling#INLINE} loads it and removes the tag; set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setKeepLinkTags(boolean b) {
			this.keepLinkTags = b;
			return this;
		}

		/**
		 * Keep "at-rules" after inlining.
		 *
		 * @param b true to preserve at-rules, false to remove them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setKeepUninlinedCss(KeepUninlinedCss)} with {@link KeepUninlinedCss#AT_RULES} ({@link KeepUninlinedCss#USED_AT_RULES} with {@link #setRemoveUnusedAtRules(boolean)}); set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setKeepAtRules(boolean b) {
			this.keepAtRules = b;
			return this;
		}

		/**
		 * Remove trailing semicolons and spaces between properties and values.
		 *
		 * @param b true to remove, false to keep them
		 * @return this builder instance for method chaining
		 */
		public Builder setMinifyCss(boolean b) {
			this.minifyCss = b;
			return this;
		}

		/**
		 * Whether remote stylesheets should be loaded or not.
		 *
		 * @param b true to load external stylesheets, false to ignore them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setLinkTags(TagHandling)}: {@link TagHandling#INLINE} for true, {@link TagHandling#REMOVE} or {@link TagHandling#KEEP} for false; set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setLoadRemoteStylesheets(boolean b) {
			this.loadRemoteStylesheets = b;
			return this;
		}

		/**
		 * Used for loading external stylesheets via relative URLs.
		 *
		 * @param url the base URL as a string, or null to use no base URL
		 * @return this builder instance for method chaining
		 */
		public Builder setBaseUrl(String url) {
			this.baseUrl = url;
			return this;
		}

		/**
		 * Additional CSS to inline.
		 *
		 * @param css additional CSS rules as a string, or null for no extra CSS
		 * @return this builder instance for method chaining
		 */
		public Builder setExtraCss(String css) {
			this.extraCss = css;
			return this;
		}

		/**
		 * External stylesheet cache size. Only {@link CssInliner} supports a cache; the static
		 * {@link CssInline} methods reject a configuration with a positive size.
		 *
		 * @param size
		 *            cache size, must be non-negative
		 * @return this builder instance for method chaining
		 * @throws IllegalArgumentException
		 *             if size is negative
		 */
		public Builder setCacheSize(int size) {
			if (size < 0) {
				throw new IllegalArgumentException("Cache size must be non-negative, got: " + size);
			}
			this.cacheSize = size;
			return this;
		}

		/**
		 * Pre-allocate capacity for HTML nodes during parsing. Can improve performance
		 * when you have an estimate of the number of nodes in your HTML document.
		 *
		 * @param cap
		 *            initial node capacity, must be non-negative
		 * @return this builder instance for method chaining
		 * @throws IllegalArgumentException
		 *             if cap is negative
		 */
		public Builder setPreallocateNodeCapacity(int cap) {
			if (cap < 0) {
				throw new IllegalArgumentException("Preallocate node capacity must be non-negative, got: " + cap);
			}
			this.preallocateNodeCapacity = cap;
			return this;
		}

		/**
		 * Remove selectors that were successfully inlined from inline style blocks.
		 *
		 * @param b true to remove inlined selectors, false to keep them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setKeepUninlinedCss(KeepUninlinedCss)} with {@link KeepUninlinedCss#ALL} ({@link KeepUninlinedCss#USED} with {@link #setRemoveUnusedAtRules(boolean)}); set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setRemoveInlinedSelectors(boolean b) {
			this.removeInlinedSelectors = b;
			return this;
		}

		/**
		 * Add HTML attributes that repeat inlined CSS, such as bgcolor and align, for email clients that
		 * ignore it.
		 *
		 * @param b true to add the attributes, false to skip them
		 * @return this builder instance for method chaining
		 */
		public Builder setCssToAttributes(boolean b) {
			this.cssToAttributes = b;
			return this;
		}

		/**
		 * Apply width HTML attributes from CSS width properties on supported elements.
		 * This is useful for email compatibility with clients like Outlook that ignore CSS width.
		 * Supported elements: table, td, th, img.
		 *
		 * @param b true to apply width attributes, false to skip them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setCssToAttributes(boolean)}
		 */
		@Deprecated
		public Builder setApplyWidthAttributes(boolean b) {
			this.applyWidthAttributes = b;
			return this;
		}

		/**
		 * Apply height HTML attributes from CSS height properties on supported elements.
		 * This is useful for email compatibility with clients like Outlook that ignore CSS height.
		 * Supported elements: table, td, th, img.
		 *
		 * @param b true to apply height attributes, false to skip them
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setCssToAttributes(boolean)}
		 */
		@Deprecated
		public Builder setApplyHeightAttributes(boolean b) {
			this.applyHeightAttributes = b;
			return this;
		}

		/**
		 * Substitute var() references with the values of the custom properties they refer to
		 * and drop the --* declarations from the inlined styles.
		 * Email clients do not support custom properties; this makes the output work without them.
		 *
		 * @param b true to resolve CSS variables, false to keep them as is
		 * @return this builder instance for method chaining
		 */
		public Builder setResolveCssVariables(boolean b) {
			this.resolveCssVariables = b;
			return this;
		}

		/**
		 * Inline rules from @media blocks that apply to the given media type, e.g. "print".
		 * Queries with media features, such as (min-width: 600px), never apply.
		 *
		 * @param mediaType media type, or null to leave @media rules out of inlining
		 * @return this builder instance for method chaining
		 */
		public Builder setMediaType(String mediaType) {
			this.mediaType = mediaType;
			return this;
		}

		/**
		 * Keep class attributes in the output.
		 *
		 * @param b true to keep class attributes, false to remove them
		 * @return this builder instance for method chaining
		 */
		public Builder setKeepClasses(boolean b) {
			this.keepClasses = b;
			return this;
		}

		/**
		 * Remove rules that match no element from the conditional at-rules (@media, @supports, ...) kept in the output.
		 *
		 * @param b true to remove unused rules, false to keep the at-rules as is
		 * @return this builder instance for method chaining
		 * @deprecated Use {@link #setKeepUninlinedCss(KeepUninlinedCss)} with {@link KeepUninlinedCss#USED_AT_RULES} or {@link KeepUninlinedCss#USED}; set both {@link #setLinkTags(TagHandling)} and {@link #setKeepUninlinedCss(KeepUninlinedCss)}, their defaults change in 1.0
		 */
		@Deprecated
		public Builder setRemoveUnusedAtRules(boolean b) {
			this.removeUnusedAtRules = b;
			return this;
		}

		/**
		 * Keep id attributes in the output.
		 *
		 * @param b true to keep id attributes, false to remove them
		 * @return this builder instance for method chaining
		 */
		public Builder setKeepIds(boolean b) {
			this.keepIds = b;
			return this;
		}

		/**
		 * Keep !important in declarations inlined from stylesheets. !important written in a style attribute
		 * and in kept style blocks stays either way.
		 *
		 * @param b true to keep !important, false to remove it
		 * @return this builder instance for method chaining
		 */
		public Builder setKeepImportant(boolean b) {
			this.keepImportant = b;
			return this;
		}

		/**
		 * Rewrite relative URLs in href, src, srcset, poster and background attributes and in CSS url()
		 * values to absolute URLs against this base.
		 *
		 * @param url the base URL as a string, or null to keep URLs as written
		 * @return this builder instance for method chaining
		 */
		public Builder setRewriteUrlsAgainst(String url) {
			this.rewriteUrlsAgainst = url;
			return this;
		}

		/**
		 * Keep template code in these syntaxes as written, for HTML that a template engine renders after inlining.
		 *
		 * @param syntaxes template syntaxes; replaces the ones set before
		 * @return this builder instance for method chaining
		 */
		public Builder setTemplateSyntax(TemplateSyntax... syntaxes) {
			this.templateSyntax.clear();
			for (TemplateSyntax syntax : syntaxes) {
				this.templateSyntax.add(syntax.name().toLowerCase(Locale.ROOT));
			}
			return this;
		}

		/**
		 * Keep template code from {@code start} to the nearest {@code end} as written, e.g. "{" and "}" for Smarty.
		 * Can be called multiple times.
		 *
		 * @param start delimiter that opens template code
		 * @param end delimiter that closes template code
		 * @return this builder instance for method chaining
		 * @throws NullPointerException if a delimiter is null
		 */
		public Builder addTemplateDelimiters(String start, String end) {
			this.templateDelimiters.add(Objects.requireNonNull(start, "start"));
			this.templateDelimiters.add(Objects.requireNonNull(end, "end"));
			return this;
		}

		/**
		 * Creates a new {@link CssInlineConfig} instance with the current builder settings.
		 *
		 * @return a new immutable configuration instance
		 */
		public CssInlineConfig build() {
			return new CssInlineConfig(inlineStyleTags, keepStyleTags, keepLinkTags, keepAtRules, minifyCss, loadRemoteStylesheets, baseUrl,
					extraCss, cacheSize, preallocateNodeCapacity, removeInlinedSelectors, cssToAttributes, applyWidthAttributes, applyHeightAttributes,
					resolveCssVariables, mediaType, keepClasses, removeUnusedAtRules, keepIds, keepImportant, rewriteUrlsAgainst,
					templateSyntax.toArray(new String[0]), templateDelimiters.toArray(new String[0]), styleTags, linkTags,
					keepUninlinedCss);
		}
	}
}
