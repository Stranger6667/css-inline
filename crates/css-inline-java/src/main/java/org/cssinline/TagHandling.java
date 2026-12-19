package org.cssinline;

/** What happens to "style" or "link" tags and the CSS they bring. */
public enum TagHandling {
	/** Do not inline their CSS and keep the tags as written. */
	KEEP,
	/** Do not inline their CSS and remove the tags. */
	REMOVE,
	/** Inline their CSS and remove the tags. */
	INLINE
}
