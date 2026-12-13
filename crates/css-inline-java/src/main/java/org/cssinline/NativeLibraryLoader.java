package org.cssinline;

import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.nio.file.attribute.UserPrincipal;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HexFormat;
import java.util.Set;

class NativeLibraryLoader {
	private static final String LIBRARY_NAME = "css_inline_java";
	private static final String LIBRARY_PATH_PROPERTY = "org.cssinline.library.path";
	private static boolean loaded = false;

	static synchronized void loadLibrary() {
		if (loaded)
			return;

		String libraryPath = System.getProperty(LIBRARY_PATH_PROPERTY);
		if (libraryPath != null) {
			System.load(libraryPath);
			loaded = true;
			return;
		}

		String platform = detectPlatform();
		String resourcePath = "/org/cssinline/native/" + platform + "/" + getLibraryFileName();

		try (InputStream is = NativeLibraryLoader.class.getResourceAsStream(resourcePath)) {
			if (is == null) {
				throw new UnsatisfiedLinkError("Native library not found: " + resourcePath
						+ ". Available platforms: linux-x86_64, linux-aarch64, darwin-x86_64, darwin-aarch64, win32-x86_64");
			}
			System.load(extract(is.readAllBytes()).toAbsolutePath().toString());
			loaded = true;
		} catch (IOException e) {
			throw new UnsatisfiedLinkError("Failed to load native library: " + e.getMessage());
		}
	}

	/** Writes the library once per content hash and reuses it in later JVM runs. */
	private static Path extract(byte[] library) throws IOException {
		String fileName = sha256(library).substring(0, 16) + "-" + getLibraryFileName();
		Path directory = cacheDirectory();
		if (directory == null) {
			directory = Files.createTempDirectory("css-inline-native");
			directory.toFile().deleteOnExit();
			Path file = Files.write(directory.resolve(fileName), library);
			file.toFile().deleteOnExit();
			return file;
		}
		Path target = directory.resolve(fileName);
		if (isComplete(target, library)) {
			return target;
		}
		Path temporary = Files.createTempFile(directory, fileName, ".tmp");
		try {
			Files.write(temporary, library);
			Files.move(temporary, target, StandardCopyOption.ATOMIC_MOVE);
		} catch (IOException e) {
			// Another JVM wrote the same file first; Windows also refuses to replace a loaded library
			if (!isComplete(target, library)) {
				throw e;
			}
		} finally {
			Files.deleteIfExists(temporary);
		}
		return target;
	}

	private static boolean isComplete(Path target, byte[] library) throws IOException {
		return Files.isRegularFile(target, LinkOption.NOFOLLOW_LINKS) && Files.size(target) == library.length;
	}

	/**
	 * A per-user directory under the temporary directory, or null if it is not safe to reuse: on a shared
	 * temporary directory another user could create it first and plant a library.
	 */
	private static Path cacheDirectory() throws IOException {
		String user = System.getProperty("user.name", "").replaceAll("[^A-Za-z0-9._-]", "_");
		Path directory = Paths.get(System.getProperty("java.io.tmpdir"), "css-inline-" + user);
		boolean posix = directory.getFileSystem().supportedFileAttributeViews().contains("posix");
		try {
			if (posix) {
				Files.createDirectory(directory,
						PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
			} else {
				Files.createDirectory(directory);
			}
		} catch (FileAlreadyExistsException e) {
			// Checked below
		}
		if (!Files.isDirectory(directory, LinkOption.NOFOLLOW_LINKS)) {
			return null;
		}
		if (posix) {
			UserPrincipal owner = Files.getOwner(directory, LinkOption.NOFOLLOW_LINKS);
			UserPrincipal current;
			try {
				current = directory.getFileSystem().getUserPrincipalLookupService()
						.lookupPrincipalByName(System.getProperty("user.name"));
			} catch (IOException e) {
				// Containers often run under a UID with no user entry
				return null;
			}
			Set<PosixFilePermission> permissions = Files.getPosixFilePermissions(directory, LinkOption.NOFOLLOW_LINKS);
			if (!owner.equals(current) || permissions.contains(PosixFilePermission.GROUP_WRITE)
					|| permissions.contains(PosixFilePermission.OTHERS_WRITE)) {
				return null;
			}
		}
		return directory;
	}

	private static String sha256(byte[] bytes) {
		try {
			return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
		} catch (NoSuchAlgorithmException e) {
			throw new IllegalStateException(e);
		}
	}

	private static String detectPlatform() {
		String os = System.getProperty("os.name").toLowerCase();
		String arch = System.getProperty("os.arch").toLowerCase();

		String osName;
		if (os.contains("windows")) {
			osName = "win32";
		} else if (os.contains("mac") || os.contains("darwin")) {
			osName = "darwin";
		} else if (os.contains("linux")) {
			osName = "linux";
		} else {
			throw new UnsatisfiedLinkError("Unsupported OS: " + os);
		}

		String archName;
		if (arch.contains("amd64") || arch.contains("x86_64")) {
			archName = "x86_64";
		} else if (arch.contains("aarch64") || arch.contains("arm64")) {
			archName = "aarch64";
		} else {
			throw new UnsatisfiedLinkError("Unsupported architecture: " + arch);
		}

		return osName + "-" + archName;
	}

	private static String getLibraryFileName() {
		String os = System.getProperty("os.name").toLowerCase();
		if (os.contains("windows")) {
			return LIBRARY_NAME + ".dll";
		} else if (os.contains("mac") || os.contains("darwin")) {
			return "lib" + LIBRARY_NAME + ".dylib";
		} else {
			return "lib" + LIBRARY_NAME + ".so";
		}
	}
}
