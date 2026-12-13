package org.cssinline;

import java.lang.ref.Cleaner;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.locks.ReentrantReadWriteLock;

/**
 * Reusable CSS inliner.
 *
 * <p>Keeps its configuration, parsed {@code extraCss} and stylesheet cache across calls.
 * Instances are thread-safe. Close it to free native memory; an unclosed instance is freed
 * once it becomes unreachable.
 */
public final class CssInliner implements AutoCloseable {
	static {
		NativeLibraryLoader.loadLibrary();
	}

	private static final Cleaner CLEANER = Cleaner.create();

	private final NativeHandle handle;
	private final Cleaner.Cleanable cleanable;

	private static native long nativeNew(CssInlineConfig cfg);
	private static native String nativeInline(long handle, String html);
	private static native String nativeInlineFragment(long handle, String html, String css);
	private static native String[] nativeInlineMany(long handle, String[] htmls);
	private static native String[] nativeInlineManyFragments(long handle, String[] htmls, String css);
	private static native void nativeFree(long handle);

	/** Owns the native inliner; inlining holds the read lock, freeing takes the write lock. */
	private static final class NativeHandle implements Runnable {
		private final ReentrantReadWriteLock lock = new ReentrantReadWriteLock();
		private long pointer;

		NativeHandle(long pointer) {
			this.pointer = pointer;
		}

		@Override
		public void run() {
			lock.writeLock().lock();
			try {
				if (pointer != 0) {
					nativeFree(pointer);
					pointer = 0;
				}
			} finally {
				lock.writeLock().unlock();
			}
		}
	}

	/**
	 * Creates an inliner with the specified configuration.
	 *
	 * @param cfg
	 *            the configuration object specifying inlining behavior
	 * @throws CssInlineException
	 *             if the configuration is invalid
	 */
	public CssInliner(CssInlineConfig cfg) {
		this.handle = new NativeHandle(nativeNew(Objects.requireNonNull(cfg, "cfg")));
		this.cleanable = CLEANER.register(this, handle);
	}

	/**
	 * Creates an inliner with default configuration.
	 */
	public CssInliner() {
		this(new CssInlineConfig.Builder().build());
	}

	/**
	 * Inlines CSS styles into HTML elements.
	 *
	 * @param html
	 *            the HTML document to process
	 * @return the HTML document with CSS styles inlined
	 * @throws CssInlineException
	 *             if an error occurs during processing
	 * @throws IllegalStateException
	 *             if the inliner is closed
	 */
	public String inline(String html) {
		Objects.requireNonNull(html, "html");
		handle.lock.readLock().lock();
		try {
			return nativeInline(pointer(), html);
		} finally {
			handle.lock.readLock().unlock();
		}
	}

	/**
	 * Inlines the provided CSS into an HTML fragment.
	 *
	 * @param fragment
	 *            the HTML fragment to process
	 * @param css
	 *            the CSS rules to inline
	 * @return the HTML fragment with CSS styles inlined
	 * @throws CssInlineException
	 *             if an error occurs during processing
	 * @throws IllegalStateException
	 *             if the inliner is closed
	 */
	public String inlineFragment(String fragment, String css) {
		Objects.requireNonNull(fragment, "fragment");
		Objects.requireNonNull(css, "css");
		handle.lock.readLock().lock();
		try {
			return nativeInlineFragment(pointer(), fragment, css);
		} finally {
			handle.lock.readLock().unlock();
		}
	}

	/**
	 * Inlines CSS styles into many HTML documents in parallel.
	 *
	 * @param htmls
	 *            the HTML documents to process
	 * @return the HTML documents with CSS styles inlined, in input order
	 * @throws CssInlineException
	 *             if an error occurs while processing any document
	 * @throws IllegalStateException
	 *             if the inliner is closed
	 */
	public List<String> inlineMany(List<String> htmls) {
		String[] input = CssInline.toArray(htmls, "htmls");
		handle.lock.readLock().lock();
		try {
			return List.of(nativeInlineMany(pointer(), input));
		} finally {
			handle.lock.readLock().unlock();
		}
	}

	/**
	 * Inlines one stylesheet into many HTML fragments in parallel.
	 *
	 * @param fragments
	 *            the HTML fragments to process
	 * @param css
	 *            the CSS rules to inline into every fragment
	 * @return the HTML fragments with CSS styles inlined, in input order
	 * @throws CssInlineException
	 *             if an error occurs while processing any fragment
	 * @throws IllegalStateException
	 *             if the inliner is closed
	 */
	public List<String> inlineManyFragments(List<String> fragments, String css) {
		String[] input = CssInline.toArray(fragments, "fragments");
		Objects.requireNonNull(css, "css");
		handle.lock.readLock().lock();
		try {
			return List.of(nativeInlineManyFragments(pointer(), input, css));
		} finally {
			handle.lock.readLock().unlock();
		}
	}

	/**
	 * Frees native memory. Later inlining calls throw {@link IllegalStateException}.
	 */
	@Override
	public void close() {
		cleanable.clean();
	}

	private long pointer() {
		if (handle.pointer == 0) {
			throw new IllegalStateException("CssInliner is closed");
		}
		return handle.pointer;
	}
}
