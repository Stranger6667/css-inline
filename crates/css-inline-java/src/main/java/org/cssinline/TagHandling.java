package org.cssinline;

/** What happens to "style" or "link" tags and the CSS they bring. */
public enum TagHandling {
	/** Do not inline their CSS and keep the tags as written. */
	KEEP,
	/** Do not inline their CSS and remove the tags. */
	REMOVE,
	/** Inline their CSS and remove the tags. */
	INLINE,
	/** Inline their CSS and keep the tags as written. */
	INLINE_KEEP,
	/**
	 * Inline their CSS and keep only the rules that cannot be inlined, such as :hover or @media. A "link" tag is
	 * replaced by a "style" tag with those rules.
	 */
	INLINE_KEEP_UNINLINED
}
