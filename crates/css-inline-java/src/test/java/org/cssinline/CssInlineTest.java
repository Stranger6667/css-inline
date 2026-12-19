package org.cssinline;

import static org.junit.jupiter.api.Assertions.*;

import com.sun.net.httpserver.HttpServer;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.Arguments;
import org.junit.jupiter.params.provider.MethodSource;

class CssInlineTest {

	private static final CssInlineConfig LOAD_LINKS = new CssInlineConfig.Builder().setLinkTags(TagHandling.INLINE)
			.build();

	@Test
	void inlinesSimpleStyleTag() {
		String html = "<html><head><style>h1 { color: blue; }</style></head><body><h1>Hello</h1></body></html>";

		String out = CssInline.inline(html);

		assertTrue(out.contains("style=\"color: blue;\""), "Output should inline styles for h1, got: " + out);
	}

	@Test
	void extraCssAddsBackground() {
		String html = "<html><head></head><body><h1>Hello</h1></body></html>";

		CssInlineConfig cfg = new CssInlineConfig.Builder().setExtraCss("h1 { color: blue; }").build();

		String out = CssInline.inline(html, cfg);

		assertTrue(out.contains("style=\"color: blue;\""), "Output should inline styles for h1, got: " + out);
	}

	@Test
	void validBaseUrlParses() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setLinkTags(TagHandling.INLINE)
				.setBaseUrl("https://example.com/styles/").build();

		String in = "<p>No styles</p>";
		String out = CssInline.inline(in, cfg);
		assertNotNull(out);
		assertTrue(out.contains("<p>No styles</p>"));
	}

	@Test
	void invalidBaseUrlThrows() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setBaseUrl("not a url").build();

		InvalidUrlException ex = assertThrows(InvalidUrlException.class, () -> CssInline.inline("<p>Hi</p>", cfg));
		assertEquals("baseUrl: relative URL without a base: not a url", ex.getMessage());
	}

	@Test
	void missingStylesheetThrows() {
		MissingStylesheetException ex = assertThrows(MissingStylesheetException.class, () -> CssInline.inline(
				"<html><head><link href=\"src/test/missing.css\" rel=\"stylesheet\"></head><body></body></html>",
				LOAD_LINKS));
		assertEquals("Missing stylesheet file: src/test/missing.css", ex.getMessage());
	}

	@Test
	void unreadableStylesheetThrows() {
		assertThrows(IoException.class, () -> CssInline
				.inline("<html><head><link href=\"src/test\" rel=\"stylesheet\"></head><body></body></html>", LOAD_LINKS));
	}

	@Test
	void networkErrorThrows() {
		NetworkException ex = assertThrows(NetworkException.class, () -> CssInline
				.inline("<html><head><link href=\"http:\" rel=\"stylesheet\"></head><body></body></html>", LOAD_LINKS));
		assertEquals("builder error: http:", ex.getMessage());
	}

	@Test
	void negativeCacheSizeThrows() {
		IllegalArgumentException ex = assertThrows(IllegalArgumentException.class,
				() -> new CssInlineConfig.Builder().setCacheSize(-1));
		assertEquals("Cache size must be non-negative, got: -1", ex.getMessage());
	}

	@Test
	void preallocateCapacityAcceptsZeroAndRejectsNegative() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setPreallocateNodeCapacity(0).build();
		assertEquals("<html><head></head><body><p>Hi</p></body></html>", CssInline.inline("<p>Hi</p>", cfg));

		IllegalArgumentException ex = assertThrows(IllegalArgumentException.class,
				() -> new CssInlineConfig.Builder().setPreallocateNodeCapacity(-5));
		assertEquals("Preallocate node capacity must be non-negative, got: -5", ex.getMessage());
	}

	@Test
	void configIsClosedAndPrintsItsOptions() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setStyleTags(TagHandling.KEEP)
				.setBaseUrl("https://example.com/").build();

		String text = cfg.toString();
		assertTrue(text.contains("styleTags=keep"), text);
		assertTrue(text.contains("baseUrl=https://example.com/"), text);
		assertTrue(Modifier.isFinal(CssInlineConfig.class.getModifiers()));
		assertTrue(Modifier.isFinal(CssInlineConfig.Builder.class.getModifiers()));
		for (Field field : CssInlineConfig.class.getDeclaredFields()) {
			assertTrue(Modifier.isPrivate(field.getModifiers()), field.getName());
		}
	}

	@Test
	void validConfigurationBuilds() {
		assertDoesNotThrow(() -> {
			CssInlineConfig cfg = new CssInlineConfig.Builder().setCacheSize(0).setCacheSize(100)
					.setPreallocateNodeCapacity(1).build();
		});
	}

  @Test
  void inlineFragmentBasic() {
    String fragment = """
            <main>
            <h1>Hello</h1>
            <section>
            <p>who am i</p>
            </section>
            </main>""";

    String css = """
            p {
                color: red;
            }

            h1 {
                color: blue;
            }
            """;

    String result = CssInline.inlineFragment(fragment, css);

    assertTrue(result.contains("h1 style=\"color: blue;\""), "Should inline h1 color");
    assertTrue(result.contains("p style=\"color: red;\""), "Should inline p color");
    assertFalse(result.contains("<html>"), "Should not add html wrapper");
    assertFalse(result.contains("<head>"), "Should not add head wrapper");
  }

  @Test
  void inlineFragmentWithConfig() {
      String fragment = "<div><h1>Test</h1></div>";
      String css = "h1 { color: blue; font-size: 16px; }";

      CssInlineConfig config = new CssInlineConfig.Builder()
          .setExtraCss("div { margin: 10px; }")
          .build();

      String result = CssInline.inlineFragment(fragment, css, config);

      assertTrue(result.contains("h1 style=\"color: blue;font-size: 16px;\""),
          "Should inline h1 styles");
      assertTrue(result.contains("div style=\"margin: 10px;\""),
          "Should apply extra CSS");
  }

  @Test
  void inlineFragmentEmpty() {
      String result = CssInline.inlineFragment("", "");

      assertEquals("", result, "Empty fragment and CSS should return empty string");
  }

  @Test
  void removeClasses() {
      String html = "<html><head><style>.a { color: blue; }</style></head><body><h1 class=\"a\">Test</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setKeepClasses(false).build();

      String out = CssInline.inline(html, cfg);

      assertEquals("<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>", out);
  }

  @Test
  void removeIds() {
      String html = "<html><head><style>#a { color: blue; }</style></head><body><h1 id=\"a\">Test</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setKeepIds(false).build();

      String out = CssInline.inline(html, cfg);

      assertEquals("<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>", out);
  }

  @Test
  void removeImportant() {
      String html = "<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setKeepImportant(false).build();

      String out = CssInline.inline(html, cfg);

      assertEquals("<html><head></head><body><h1 style=\"color: blue;\">T</h1></body></html>", out);
  }

  @Test
  void cssToAttributes() {
      String html = "<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head><body><table><tr><td>a</td></tr></table></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setCssToAttributes(true).build();

      String out = CssInline.inline(html, cfg);

      assertEquals("<html><head></head><body><table align=\"center\" style=\"margin: 0 auto;\"><tbody><tr><td bgcolor=\"#ff0000\" style=\"background-color: #ff0000;\">a</td></tr></tbody></table></body></html>", out);
  }

  @Test
  void rewriteUrlsAgainst() {
      String html = "<html><head></head><body><a href=\"page.html\"><img src=\"/logo.png\"></a></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setRewriteUrlsAgainst("https://example.com/mail/").build();

      String out = CssInline.inline(html, cfg);

      assertEquals("<html><head></head><body><a href=\"https://example.com/mail/page.html\"><img src=\"https://example.com/logo.png\"></a></body></html>", out);
  }

  @Test
  void invalidRewriteUrlsAgainstThrows() {
      CssInlineConfig cfg = new CssInlineConfig.Builder().setRewriteUrlsAgainst("mail/").build();

      InvalidUrlException ex = assertThrows(InvalidUrlException.class, () -> CssInline.inline("<p>Hi</p>", cfg));
      assertEquals("rewriteUrlsAgainst: relative URL without a base: mail/", ex.getMessage());
  }

  @Test
  void keepsCssVariablesByDefault() {
      String html = "<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>";

      String out = CssInline.inline(html);

      assertEquals("<html style=\"--c: red;\"><head></head><body><h1 style=\"color: var(--c);\">Test</h1></body></html>", out);
  }

  @Test
  void mediaType() {
      String html = "<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setMediaType("print")
              .setKeepUninlinedCss(KeepUninlinedCss.NONE).build();

      assertEquals("<html><head></head><body><h1 style=\"color: red;\">Test</h1></body></html>", CssInline.inline(html, cfg));
  }

  private static final String TAG_HANDLING_STYLE = "<style>h1 { color: blue; } h1:hover { color: red; }</style>";
  private static final String TAG_HANDLING_LINK = "<link rel=\"stylesheet\" href=\"missing.css\">";
  private static final String INLINED_H1 = "<h1 style=\"color: blue;\">T</h1>";

  static Stream<Arguments> styleTagsCases() {
      return Stream.of(
              Arguments.of(TagHandling.KEEP, TAG_HANDLING_STYLE, "<h1>T</h1>"),
              Arguments.of(TagHandling.REMOVE, "", "<h1>T</h1>"),
              Arguments.of(TagHandling.INLINE, "", INLINED_H1));
  }

  @ParameterizedTest
  @MethodSource("styleTagsCases")
  void styleTags(TagHandling handling, String head, String body) {
      String html = "<html><head>" + TAG_HANDLING_STYLE + "</head><body><h1>T</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setStyleTags(handling).build();

      assertEquals("<html><head>" + head + "</head><body>" + body + "</body></html>", CssInline.inline(html, cfg));
  }

  @Test
  void defaults() {
      String html = "<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style>"
              + TAG_HANDLING_LINK + "</head><body><h1>T</h1></body></html>";
      String expected = "<html><head><style>@media (max-width: 600px) { h1 { color: red; } }</style>"
              + TAG_HANDLING_LINK + "</head><body>" + INLINED_H1 + "</body></html>";

      assertEquals(expected, CssInline.inline(html));
      try (CssInliner inliner = new CssInliner()) {
          assertEquals(expected, inliner.inline(html));
      }
  }

  private static String unusedLoadingOptions(String subject, boolean plural) {
      return subject + (plural ? " are" : " is") + " used only with `link_tags=\"inline\"`: set `link_tags=\"inline\"` or remove "
              + (plural ? "them" : "it");
  }

  private static CssInlineConfig.Builder withoutInlinedLinkTags(TagHandling handling) {
      CssInlineConfig.Builder builder = new CssInlineConfig.Builder();
      return handling == null ? builder : builder.setLinkTags(handling);
  }

  static Stream<TagHandling> linkTagsWithoutLoading() {
      return Stream.of(null, TagHandling.KEEP, TagHandling.REMOVE);
  }

  @ParameterizedTest
  @MethodSource("linkTagsWithoutLoading")
  void unusedBaseUrlThrows(TagHandling handling) {
      CssInlineConfig cfg = withoutInlinedLinkTags(handling).setBaseUrl("https://example.com/").build();
      String html = "<html><head>" + TAG_HANDLING_LINK + "</head><body><h1>T</h1></body></html>";
      String message = unusedLoadingOptions("`base_url`", false);

      IllegalArgumentException ex = assertThrows(IllegalArgumentException.class, () -> CssInline.inline(html, cfg));
      assertEquals(message, ex.getMessage());
      ex = assertThrows(IllegalArgumentException.class, () -> CssInline.inlineFragment(html, "", cfg));
      assertEquals(message, ex.getMessage());
      ex = assertThrows(IllegalArgumentException.class, () -> CssInline.inlineMany(List.of(html), cfg));
      assertEquals(message, ex.getMessage());
      try (CssInliner inliner = new CssInliner(cfg)) {
          ex = assertThrows(IllegalArgumentException.class, () -> inliner.inline(html));
          assertEquals(message, ex.getMessage());
      }
  }

  @ParameterizedTest
  @MethodSource("linkTagsWithoutLoading")
  void unusedCacheSizeThrows(TagHandling handling) {
      CssInlineConfig cfg = withoutInlinedLinkTags(handling).setCacheSize(5).build();

      try (CssInliner inliner = new CssInliner(cfg)) {
          IllegalArgumentException ex = assertThrows(IllegalArgumentException.class, () -> inliner.inline("<h1>T</h1>"));
          assertEquals(unusedLoadingOptions("`cache`", false), ex.getMessage());
      }
  }

  @Test
  void unusedBaseUrlAndCacheSizeThrow() {
      CssInlineConfig cfg = new CssInlineConfig.Builder().setBaseUrl("https://example.com/").setCacheSize(5).build();

      try (CssInliner inliner = new CssInliner(cfg)) {
          IllegalArgumentException ex = assertThrows(IllegalArgumentException.class, () -> inliner.inline("<h1>T</h1>"));
          assertEquals(unusedLoadingOptions("`base_url` and `cache`", true), ex.getMessage());
      }
  }

  @Test
  void loadingOptionsWithInlinedLinkTags() {
      CssInlineConfig cfg = new CssInlineConfig.Builder().setBaseUrl("https://example.com/").setCacheSize(5)
              .setLinkTags(TagHandling.INLINE).build();

      try (CssInliner inliner = new CssInliner(cfg)) {
          assertEquals("<html><head></head><body><h1>T</h1></body></html>", inliner.inline("<h1>T</h1>"));
      }
  }

  static Stream<Arguments> linkTagsCases() {
      return Stream.of(Arguments.of(TagHandling.KEEP, TAG_HANDLING_LINK), Arguments.of(TagHandling.REMOVE, ""));
  }

  @ParameterizedTest
  @MethodSource("linkTagsCases")
  void linkTags(TagHandling handling, String head) {
      String html = "<html><head>" + TAG_HANDLING_LINK + "</head><body><h1>T</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setLinkTags(handling).build();

      assertEquals("<html><head>" + head + "</head><body><h1>T</h1></body></html>", CssInline.inline(html, cfg));
  }

  private static final String KEEP_UNINLINED_CSS_STYLE = "<style>h1 { color: blue; } h1:hover { color: red; } .unused { color: red; } "
          + "@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>";

  static Stream<Arguments> keepUninlinedCssCases() {
      return Stream.of(
              Arguments.of(KeepUninlinedCss.NONE, ""),
              Arguments.of(KeepUninlinedCss.AT_RULES,
                      "<style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>"),
              Arguments.of(KeepUninlinedCss.USED_AT_RULES, "<style>@media (max-width: 600px) { h1 { color: red; } }</style>"),
              Arguments.of(KeepUninlinedCss.ALL, "<style>h1:hover { color: red; }\n.unused { color: red; }\n"
                      + "@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>"),
              Arguments.of(KeepUninlinedCss.USED,
                      "<style>h1:hover { color: red; }\n@media (max-width: 600px) { h1 { color: red; } }</style>"));
  }

  @ParameterizedTest
  @MethodSource("keepUninlinedCssCases")
  void keepUninlinedCss(KeepUninlinedCss kept, String head) {
      String html = "<html><head>" + KEEP_UNINLINED_CSS_STYLE + "</head><body><h1>T</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setKeepUninlinedCss(kept).build();

      assertEquals("<html><head>" + head + "</head><body>" + INLINED_H1 + "</body></html>", CssInline.inline(html, cfg));
  }

  @Test
  void templateSyntax() {
      String html = "<html><head><style>td { color: red; }</style></head><body><table>{% for x in xs %}<tr><td>[[ x ]]</td></tr>{% endfor %}</table></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder()
              .setTemplateSyntax(TemplateSyntax.JINJA)
              .addTemplateDelimiters("[[", "]]")
              .build();

      assertEquals("<html><head></head><body><table>{% for x in xs %}<tbody><tr><td style=\"color: red;\">[[ x ]]</td></tr>{% endfor %}</tbody></table></body></html>", CssInline.inline(html, cfg));
  }

  @Test
  void resolveCssVariables() {
      String html = "<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>";

      CssInlineConfig cfg = new CssInlineConfig.Builder().setResolveCssVariables(true).build();

      String out = CssInline.inline(html, cfg);

      assertEquals("<html><head></head><body><h1 style=\"color: red;\">Test</h1></body></html>", out);
      assertFalse(out.contains("var("));
      assertFalse(out.contains("--c"));
  }

	@Test
	void inlinerReusesConfigAcrossCalls() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setExtraCss("h1 { color: blue; }").build();
		try (CssInliner inliner = new CssInliner(cfg)) {
			String html = "<html><head></head><body><h1>Hello</h1></body></html>";
			String expected = "<html><head></head><body><h1 style=\"color: blue;\">Hello</h1></body></html>";
			assertEquals(expected, inliner.inline(html));
			assertEquals(expected, inliner.inline(html));
			assertEquals("<h1 style=\"color: blue;margin: 0;\">Hello</h1>",
					inliner.inlineFragment("<h1>Hello</h1>", "h1 { margin: 0; }"));
		}
	}

	@Test
	void inlinesManyDocuments() {
		List<String> out = CssInline.inlineMany(List.of(
				"<html><head><style>h1 { color: red; }</style></head><body><h1>A</h1></body></html>",
				"<html><head><style>p { margin: 0; }</style></head><body><p>B</p></body></html>"));

		assertEquals(List.of("<html><head></head><body><h1 style=\"color: red;\">A</h1></body></html>",
				"<html><head></head><body><p style=\"margin: 0;\">B</p></body></html>"), out);
	}

	@Test
	void inlinesManyFragmentsWithOneStylesheet() {
		List<String> out = CssInline.inlineManyFragments(List.of("<h1>A</h1>", "<p>B</p>"),
				"h1 { color: red; } p { margin: 0; }");

		assertEquals(List.of("<h1 style=\"color: red;\">A</h1>", "<p style=\"margin: 0;\">B</p>"), out);
	}

	@Test
	void inlinerInlinesManyDocumentsAndFragments() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setExtraCss("h1 { color: blue; }").build();
		try (CssInliner inliner = new CssInliner(cfg)) {
			assertEquals(List.of("<html><head></head><body><h1 style=\"color: blue;\">A</h1></body></html>",
					"<html><head></head><body><h1 style=\"color: blue;\">B</h1></body></html>"),
					inliner.inlineMany(List.of("<html><head></head><body><h1>A</h1></body></html>",
							"<html><head></head><body><h1>B</h1></body></html>")));
			assertEquals(List.of("<h1 style=\"color: blue;\">A</h1>", "<p style=\"margin: 0;\">B</p>"),
					inliner.inlineManyFragments(List.of("<h1>A</h1>", "<p>B</p>"), "p { margin: 0; }"));
		}
	}

	@Test
	void inlinerWithInvalidConfigThrows() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setBaseUrl("not a url").build();
		InvalidUrlException ex = assertThrows(InvalidUrlException.class, () -> new CssInliner(cfg));
		assertEquals("baseUrl: relative URL without a base: not a url", ex.getMessage());
	}

	@Test
	void nullArgumentsThrowNullPointerException() {
		NullPointerException ex = assertThrows(NullPointerException.class, () -> CssInline.inline(null));
		assertEquals("html", ex.getMessage());
		assertThrows(NullPointerException.class, () -> CssInline.inline("<p>Hi</p>", null));
		assertThrows(NullPointerException.class, () -> CssInline.inlineFragment("<p>Hi</p>", null));
		ex = assertThrows(NullPointerException.class,
				() -> CssInline.inlineMany(Arrays.asList("<p>Hi</p>", null)));
		assertEquals("htmls contains null at index 1", ex.getMessage());
		assertThrows(NullPointerException.class, () -> new CssInliner(null));
		try (CssInliner inliner = new CssInliner()) {
			assertThrows(NullPointerException.class, () -> inliner.inline(null));
			assertThrows(NullPointerException.class, () -> inliner.inlineManyFragments(List.of("<p>Hi</p>"), null));
			ex = assertThrows(NullPointerException.class,
					() -> inliner.inlineManyFragments(Arrays.asList(null, "<p>Hi</p>"), "p { margin: 0; }"));
			assertEquals("fragments contains null at index 0", ex.getMessage());
		}
	}

	@Test
	void staticMethodsRejectCacheSize() {
		CssInlineConfig cfg = new CssInlineConfig.Builder().setCacheSize(5).build();
		IllegalArgumentException ex = assertThrows(IllegalArgumentException.class,
				() -> CssInline.inline("<p>Hi</p>", cfg));
		assertEquals("cacheSize is only supported by CssInliner", ex.getMessage());
		assertThrows(IllegalArgumentException.class, () -> CssInline.inlineFragment("<p>Hi</p>", "p {}", cfg));
		assertThrows(IllegalArgumentException.class, () -> CssInline.inlineMany(List.of("<p>Hi</p>"), cfg));
		assertThrows(IllegalArgumentException.class,
				() -> CssInline.inlineManyFragments(List.of("<p>Hi</p>"), "p {}", cfg));
	}

	@Test
	void closedInlinerThrows() {
		CssInliner inliner = new CssInliner();
		inliner.close();
		inliner.close();
		assertThrows(IllegalStateException.class, () -> inliner.inline("<h1>Hello</h1>"));
	}

	@Test
	void inlinerFetchesCachedStylesheetOnce() throws Exception {
		AtomicInteger requests = new AtomicInteger();
		HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
		server.createContext("/style.css", exchange -> {
			requests.incrementAndGet();
			byte[] body = "h1 { color: blue; }".getBytes(StandardCharsets.UTF_8);
			exchange.sendResponseHeaders(200, body.length);
			exchange.getResponseBody().write(body);
			exchange.close();
		});
		server.start();
		CssInlineConfig cfg = new CssInlineConfig.Builder().setLinkTags(TagHandling.INLINE).setCacheSize(5).build();
		try (CssInliner inliner = new CssInliner(cfg)) {
			String html = "<html><head><link href=\"http://127.0.0.1:" + server.getAddress().getPort()
					+ "/style.css\" rel=\"stylesheet\"></head><body><h1>Hello</h1></body></html>";
			String expected = "<html><head></head><body><h1 style=\"color: blue;\">Hello</h1></body></html>";
			assertEquals(expected, inliner.inline(html));
			assertEquals(expected, inliner.inline(html));
			assertEquals(1, requests.get());
		} finally {
			server.stop(0);
		}
	}
}
