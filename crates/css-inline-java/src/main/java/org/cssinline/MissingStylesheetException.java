package org.cssinline;

/**
 * Thrown when a stylesheet file does not exist.
 */
public class MissingStylesheetException extends CssInlineException {

	/**
	 * Creates a new exception with the specified error message.
	 *
	 * @param message
	 *            the error message describing what went wrong
	 */
	public MissingStylesheetException(String message) {
		super(message);
	}
}
