package org.cssinline;

/**
 * Which CSS that was not inlined stays in the output. A rule matches no element when its selector, without dynamic
 * pseudo-classes and pseudo-elements such as :hover, selects nothing in the document.
 */
public enum KeepUninlinedCss {
	/** Nothing. */
	NONE,
	/** At-rules, such as @media or @font-face, as written. */
	AT_RULES,
	/** At-rules without the rules inside them that match no element. */
	USED_AT_RULES,
	/** At-rules and every rule that was not inlined, such as a:hover or rules that match no element. */
	ALL,
	/** At-rules and every rule that was not inlined, without rules that match no element. */
	USED
}
