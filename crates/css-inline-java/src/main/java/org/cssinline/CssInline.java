package org.cssinline;

import java.util.List;
import java.util.Objects;

/**
 * Main entry point for CSS inlining.
 *
 * Inlines CSS styles from &lt;style&gt; and &lt;link&gt; tags directly into
 * HTML element style attributes. Useful for preparing HTML emails or embedding
 * HTML content where external stylesheets are not supported.
 */
public class CssInline {
	static {
		NativeLibraryLoader.loadLibrary();
	}

	/**
	 * Private constructor to prevent instantiation of utility class.
	 */
	private CssInline() {}

	private static native String nativeInline(String html, CssInlineConfig cfg);
	private static native String nativeInlineFragment(String html, String css, CssInlineConfig cfg);
	private static native String[] nativeInlineMany(String[] htmls, CssInlineConfig cfg);
	private static native String[] nativeInlineManyFragments(String[] htmls, String css, CssInlineConfig cfg);

	/**
	 * Inlines CSS styles into HTML elements using the specified configuration.
	 *
	 * @param html
	 *            the HTML document to process
	 * @param cfg
	 *            the configuration object specifying inlining behavior
	 * @return the HTML document with CSS styles inlined
	 * @throws CssInlineException
	 *             if an error occurs during processing
	 * @throws IllegalArgumentException
	 *             if the configuration sets a cache size
	 */
	public static String inline(String html, CssInlineConfig cfg) {
		Objects.requireNonNull(html, "html");
		checkConfig(cfg);
		return nativeInline(html, cfg);
	}

	/**
	 * Inlines CSS styles into HTML elements using default configuration.
	 *
	 * @param html
	 *            the HTML document to process
	 * @return the HTML document with CSS styles inlined
	 * @throws CssInlineException
	 *             if an error occurs during processing
	 */
	public static String inline(String html) {
		return inline(html, new CssInlineConfig.Builder().build());
	}

	/**
	 * Inlines the provided CSS into an HTML fragment using the specified configuration.
	 *
	 * <p>Unlike {@link #inline(String, CssInlineConfig)}, this method works with HTML fragments
	 * (elements without &lt;html&gt;, &lt;head&gt;, or &lt;body&gt; tags) and applies the
	 * provided CSS directly without parsing &lt;style&gt; or &lt;link&gt; tags.
	 *
	 * @param fragment the HTML fragment to process
	 * @param css the CSS rules to inline
	 * @param cfg the configuration object specifying inlining behavior
	 * @return the HTML fragment with CSS styles inlined
	 * @throws CssInlineException if an error occurs during processing
	 * @throws IllegalArgumentException if the configuration sets a cache size
	 */
	public static String inlineFragment(String fragment, String css, CssInlineConfig cfg) {
		Objects.requireNonNull(fragment, "fragment");
		Objects.requireNonNull(css, "css");
		checkConfig(cfg);
		return nativeInlineFragment(fragment, css, cfg);
	}

	/**
	 * Inlines the provided CSS into an HTML fragment using default configuration.
	 *
	 * <p>Unlike {@link #inline(String)}, this method works with HTML fragments
	 * (elements without &lt;html&gt;, &lt;head&gt;, or &lt;body&gt; tags) and applies the
	 * provided CSS directly without parsing &lt;style&gt; or &lt;link&gt; tags.
	 *
	 * @param fragment the HTML fragment to process
	 * @param css the CSS rules to inline
	 * @return the HTML fragment with CSS styles inlined
	 * @throws CssInlineException if an error occurs during processing
	 */
	public static String inlineFragment(String fragment, String css) {
		return inlineFragment(fragment, css, new CssInlineConfig.Builder().build());
	}

	/**
	 * Inlines CSS styles into many HTML documents in parallel using the specified configuration.
	 *
	 * @param htmls the HTML documents to process
	 * @param cfg the configuration object specifying inlining behavior
	 * @return the HTML documents with CSS styles inlined, in input order
	 * @throws CssInlineException if an error occurs while processing any document
	 * @throws IllegalArgumentException if the configuration sets a cache size
	 */
	public static List<String> inlineMany(List<String> htmls, CssInlineConfig cfg) {
		String[] input = toArray(htmls, "htmls");
		checkConfig(cfg);
		return List.of(nativeInlineMany(input, cfg));
	}

	/**
	 * Inlines CSS styles into many HTML documents in parallel using default configuration.
	 *
	 * @param htmls the HTML documents to process
	 * @return the HTML documents with CSS styles inlined, in input order
	 * @throws CssInlineException if an error occurs while processing any document
	 */
	public static List<String> inlineMany(List<String> htmls) {
		return inlineMany(htmls, new CssInlineConfig.Builder().build());
	}

	/**
	 * Inlines one stylesheet into many HTML fragments in parallel using the specified configuration.
	 *
	 * @param fragments the HTML fragments to process
	 * @param css the CSS rules to inline into every fragment
	 * @param cfg the configuration object specifying inlining behavior
	 * @return the HTML fragments with CSS styles inlined, in input order
	 * @throws CssInlineException if an error occurs while processing any fragment
	 * @throws IllegalArgumentException if the configuration sets a cache size
	 */
	public static List<String> inlineManyFragments(List<String> fragments, String css, CssInlineConfig cfg) {
		String[] input = toArray(fragments, "fragments");
		Objects.requireNonNull(css, "css");
		checkConfig(cfg);
		return List.of(nativeInlineManyFragments(input, css, cfg));
	}

	/**
	 * Inlines one stylesheet into many HTML fragments in parallel using default configuration.
	 *
	 * @param fragments the HTML fragments to process
	 * @param css the CSS rules to inline into every fragment
	 * @return the HTML fragments with CSS styles inlined, in input order
	 * @throws CssInlineException if an error occurs while processing any fragment
	 */
	public static List<String> inlineManyFragments(List<String> fragments, String css) {
		return inlineManyFragments(fragments, css, new CssInlineConfig.Builder().build());
	}

	static String[] toArray(List<String> strings, String name) {
		String[] array = Objects.requireNonNull(strings, name).toArray(new String[0]);
		for (int index = 0; index < array.length; index++) {
			if (array[index] == null) {
				throw new NullPointerException(name + " contains null at index " + index);
			}
		}
		return array;
	}

	private static void checkConfig(CssInlineConfig cfg) {
		Objects.requireNonNull(cfg, "cfg");
		// Each static call builds a new inliner, so a cache would never be reused
		if (cfg.cacheSize() > 0) {
			throw new IllegalArgumentException("cacheSize is only supported by CssInliner");
		}
	}
}
