package org.cssinline;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Objects;

/** Configuration options for CSS inlining. */
public final class CssInlineConfig {
	/** Remove trailing semicolons and spaces between properties and values. */
	private final boolean minifyCss;

	/** Used for loading external stylesheets via relative URLs. */
	private final String baseUrl;

	/** Additional CSS to inline. */
	private final String extraCss;

	/** External stylesheet cache size. */
	private final int cacheSize;

	/** Pre-allocate capacity for HTML nodes during parsing. */
	private final int preallocateNodeCapacity;

	/** Add HTML attributes that repeat inlined CSS for email clients that ignore it. */
	private final boolean cssToAttributes;

	/** Substitute var() references with the values of the custom properties they refer to and drop the --* declarations. */
	private final boolean resolveCssVariables;

	/** Inline rules from @media blocks that apply to this media type. */
	private final String mediaType;
	/** Keep class attributes in the output. */
	private final boolean keepClasses;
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

	private CssInlineConfig(boolean minifyCss, String baseUrl, String extraCss, int cacheSize,
			int preallocateNodeCapacity, boolean cssToAttributes, boolean resolveCssVariables, String mediaType,
			boolean keepClasses, boolean keepIds, boolean keepImportant, String rewriteUrlsAgainst,
			String[] templateSyntax, String[] templateDelimiters, String styleTags, String linkTags,
			String keepUninlinedCss) {
		this.minifyCss = minifyCss;
		this.baseUrl = baseUrl;
		this.extraCss = extraCss;
		this.cacheSize = cacheSize;
		this.preallocateNodeCapacity = preallocateNodeCapacity;
		this.cssToAttributes = cssToAttributes;
		this.resolveCssVariables = resolveCssVariables;
		this.mediaType = mediaType;
		this.keepClasses = keepClasses;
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
		return "CssInlineConfig{minifyCss=" + minifyCss
				+ ", baseUrl=" + baseUrl
				+ ", extraCss=" + extraCss
				+ ", cacheSize=" + cacheSize
				+ ", preallocateNodeCapacity=" + preallocateNodeCapacity
				+ ", cssToAttributes=" + cssToAttributes
				+ ", resolveCssVariables=" + resolveCssVariables
				+ ", mediaType=" + mediaType
				+ ", keepClasses=" + keepClasses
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
		private boolean minifyCss = false;
		private String baseUrl = null;
		private String extraCss = null;
		private int cacheSize = 0;
		private int preallocateNodeCapacity = 32;
		private boolean cssToAttributes = false;
		private boolean resolveCssVariables = false;
		private String mediaType = null;
		private boolean keepClasses = true;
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
		 * What happens to "link" tags and their CSS. Default: {@link TagHandling#KEEP}. Use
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
		 * tags and extraCss keep it in a new "style" tag at the end of "head". Default:
		 * {@link KeepUninlinedCss#AT_RULES}.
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
		 * Used for loading external stylesheets via relative URLs with {@link #setLinkTags} set to
		 * {@link TagHandling#INLINE}. Without link tags, inlining throws {@link IllegalArgumentException}.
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
			return new CssInlineConfig(minifyCss, baseUrl, extraCss, cacheSize, preallocateNodeCapacity, cssToAttributes,
					resolveCssVariables, mediaType, keepClasses, keepIds, keepImportant, rewriteUrlsAgainst,
					templateSyntax.toArray(new String[0]), templateDelimiters.toArray(new String[0]), styleTags, linkTags,
					keepUninlinedCss);
		}
	}
}
