package org.cssinline;

/**
 * Thrown when a remote stylesheet cannot be loaded.
 */
public class NetworkException extends CssInlineException {

	/**
	 * Creates a new exception with the specified error message.
	 *
	 * @param message
	 *            the error message describing what went wrong
	 */
	public NetworkException(String message) {
		super(message);
	}
}
