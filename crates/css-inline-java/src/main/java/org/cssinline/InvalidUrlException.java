package org.cssinline;

/**
 * Thrown when {@code baseUrl} or {@code rewriteUrlsAgainst} is not a valid URL.
 */
public class InvalidUrlException extends CssInlineException {

	/**
	 * Creates a new exception with the specified error message.
	 *
	 * @param message
	 *            the error message describing what went wrong
	 */
	public InvalidUrlException(String message) {
		super(message);
	}
}
