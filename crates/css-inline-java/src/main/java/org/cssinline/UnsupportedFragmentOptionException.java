package org.cssinline;

/**
 * Thrown when an option is not supported for fragment inlining.
 */
public class UnsupportedFragmentOptionException extends CssInlineException {

	/**
	 * Creates a new exception with the specified error message.
	 *
	 * @param message
	 *            the error message describing what went wrong
	 */
	public UnsupportedFragmentOptionException(String message) {
		super(message);
	}
}
