package org.cssinline;

/**
 * Thrown when a stylesheet file cannot be read.
 */
public class IoException extends CssInlineException {

	/**
	 * Creates a new exception with the specified error message.
	 *
	 * @param message
	 *            the error message describing what went wrong
	 */
	public IoException(String message) {
		super(message);
	}
}
