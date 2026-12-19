#include "css_inline.h"
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#ifndef _WIN32
#include <arpa/inet.h>
#include <netinet/in.h>
#include <pthread.h>
#include <stdatomic.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

#define MAX_SIZE 2048
#define SAMPLE_STYLE                                                           \
  "h1, h2 { color:red; } strong { text-decoration:none } p { font-size:2px } " \
  "p.footer { font-size: 1px}"
#define SAMPLE_BODY                                                            \
  "<h1>Big Text</h1><p><strong>Yes!</strong></p><p class=\"footer\">Foot "     \
  "notes</p>"
#define SAMPLE_INLINED                                                         \
  "<html><head></head><body><h1 style=\"color: red;\">Big Text</h1><p "        \
  "style=\"font-size: 2px;\"><strong style=\"text-decoration: "                \
  "none;\">Yes!</strong></p><p class=\"footer\" style=\"font-size: "           \
  "1px;\">Foot notes</p></body></html>"
#define SAMPLE_FRAGMENT                                                        \
  "<main>"                                                                     \
  "<h1>Hello</h1>"                                                             \
  "<section>"                                                                  \
  "<p>who am i</p>"                                                            \
  "</section>"                                                                 \
  "</main>"
#define SAMPLE_FRAGMENT_STYLE                                                  \
  "p { color: red; } h1 { color: blue; }"
#define SAMPLE_INLINED_FRAGMENT                                                \
  "<main><h1 style=\"color: blue;\">Hello</h1><section><p style=\"color: red;\">who am i</p></section></main>"

/**
 * @brief Makes a html-like string in @p html given a @p style and a @p body.
 * @param html where to store the result.
 * @param style the style to be used.
 * @param body the body to be used.
 * @return true if MAX_SIZE is enough to fit the generated html, or else, false
 */
static bool make_html(char *html, const char *style, const char *body) {
  int res =
      // sprintf is very dangerous so I am using the safe snprintf instead
      snprintf(html, MAX_SIZE,
               "<html><head><style>%s</style></head><body>%s</body></html>",
               style, body);
  if (res >= 0 && res < MAX_SIZE) {
    return true;
  }
  return false;
}

static void test_default_options(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions *options = css_inliner_options_new();
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED) == 0);
  css_inliner_options_free(options);
}

static void test_every_option_settable(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions *options = css_inliner_options_new();
  // Default values, so the output matches the default one
  assert(css_inliner_options_set_inline_style_tags(options, true) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_style_tags(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_link_tags(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_at_rules(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_load_remote_stylesheets(options, true) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_cache(options, 8) == CSS_RESULT_OK);
  assert(css_inliner_options_set_base_url(options, NULL) == CSS_RESULT_OK);
  assert(css_inliner_options_set_extra_css(options, NULL) == CSS_RESULT_OK);
  assert(css_inliner_options_set_preallocate_node_capacity(options, 64) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_minify_css(options, false) == CSS_RESULT_OK);
  assert(css_inliner_options_set_remove_inlined_selectors(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_css_to_attributes(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_apply_width_attributes(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_apply_height_attributes(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_resolve_css_variables(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_media_type(options, NULL) == CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_classes(options, true) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_remove_unused_at_rules(options, false) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_ids(options, true) == CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_important(options, true) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_rewrite_urls_against(options, NULL) ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_style_tags(options, "inline") ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_link_tags(options, "inline") ==
         CSS_RESULT_OK);
  CssInliner *inliner = NULL;
  assert(css_inliner_new(options, &inliner) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inliner_inline_to(inliner, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED) == 0);
  css_inliner_free(inliner);
  css_inliner_options_free(options);
}

static void test_setters_null_options(void) {
  assert(css_inliner_options_set_keep_ids(NULL, false) ==
         CSS_RESULT_NULL_OPTIONS);
  assert(css_inliner_options_set_keep_important(NULL, false) ==
         CSS_RESULT_NULL_OPTIONS);
  assert(css_inliner_options_set_preallocate_node_capacity(NULL, 8) ==
         CSS_RESULT_NULL_OPTIONS);
  assert(css_inliner_options_set_cache(NULL, 8) == CSS_RESULT_NULL_OPTIONS);
  assert(css_inliner_options_set_extra_css(NULL, "h1 { color: red; }") ==
         CSS_RESULT_NULL_OPTIONS);
}

static void test_options_free_null(void) { css_inliner_options_free(NULL); }

static void test_null_options(void) {
  char output[MAX_SIZE];
  assert(css_inline_to(NULL, "<h1>Test</h1>", output, sizeof(output)) ==
         CSS_RESULT_NULL_OPTIONS);
  assert(css_inline_fragment_to(NULL, "<h1>Test</h1>", "", output,
                                sizeof(output)) == CSS_RESULT_NULL_OPTIONS);
}

static void test_output_size_too_small(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions *options = css_inliner_options_new();
  char output[1];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_IO_ERROR);
  css_inliner_options_free(options);
}

static void test_output_size_zero(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions *options = css_inliner_options_new();
  char output[1] = {'X'};
  assert(css_inline_to(options, html, output, 0) == CSS_RESULT_IO_ERROR);
  assert(output[0] == 'X');
  assert(css_inline_fragment_to(options, "", "", output, 0) ==
         CSS_RESULT_IO_ERROR);
  assert(output[0] == 'X');
  css_inliner_options_free(options);
}

static void test_missing_stylesheet(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  char html[] =
      "<html><head><link href=\"tests/missing.css\" rel=\"stylesheet\" "
      "type=\"text/css\"></head><body><h1>Big Text</h1></body>";
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_MISSING_STYLESHEET);
  css_inliner_options_free(options);
}

static void test_invalid_base_url(void) {
  char html[] = "<html><head><link href=\"external.css\" rel=\"stylesheet\" "
                "type=\"text/css\"></head><body><h1>Big Text</h1></body>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_base_url(options, "file://tests/") ==
         CSS_RESULT_OK);
  assert(css_inliner_options_set_base_url(options, "foo") ==
         CSS_RESULT_INVALID_URL);
  assert(css_inliner_options_set_base_url(options, "\xff") ==
         CSS_RESULT_INVALID_URL);
  // A rejected value keeps the previous one
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  css_inliner_options_free(options);
}

static void test_rewrite_urls_against(void) {
  char html[] = "<html><head></head><body><a href=\"page.html\"><img "
                "src=\"/logo.png\"></a></body></html>";
  char base[] = "https://example.com/mail/";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_rewrite_urls_against(options, base) ==
         CSS_RESULT_OK);
  memset(base, 0, sizeof(base));
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><a "
                        "href=\"https://example.com/mail/page.html\"><img "
                        "src=\"https://example.com/logo.png\"></a></body></html>") ==
         0);
  css_inliner_options_free(options);
}

static void test_invalid_rewrite_urls_against(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_rewrite_urls_against(options, "mail/") ==
         CSS_RESULT_INVALID_URL);
  assert(css_inliner_options_set_rewrite_urls_against(
             options, "mailto:user@example.com") == CSS_RESULT_INVALID_URL);
  css_inliner_options_free(options);
}

static void test_file_scheme(void) {
  char html[] = "<html><head><link href=\"external.css\" rel=\"stylesheet\" "
                "type=\"text/css\"></head><body><h1>Big Text</h1></body>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_base_url(options, "file://tests/") ==
         CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  css_inliner_options_free(options);
}

static void test_cache_one_shot(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_cache(options, 8) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_CACHE_REQUIRES_INLINER);
  assert(css_inline_fragment_to(options, SAMPLE_FRAGMENT,
                                SAMPLE_FRAGMENT_STYLE, output,
                                sizeof(output)) ==
         CSS_RESULT_CACHE_REQUIRES_INLINER);
  css_inliner_options_free(options);
}

static void test_cache_invalid(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_cache(options, 0) ==
         CSS_RESULT_INVALID_CACHE_SIZE);
  css_inliner_options_free(options);
}

static void test_invalid_utf8_strings(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_extra_css(options, "\xff") ==
         CSS_RESULT_INVALID_EXTRA_CSS);
  assert(css_inliner_options_set_media_type(options, "\xff") ==
         CSS_RESULT_INVALID_MEDIA_TYPE);
  css_inliner_options_free(options);
}

static void test_extra_css_cleared_with_null(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  char output[MAX_SIZE];
  assert(css_inliner_options_set_extra_css(options, "h1 { color: blue; }") ==
         CSS_RESULT_OK);
  assert(css_inline_to(options, "<h1>Test</h1>", output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: "
                        "blue;\">Test</h1></body></html>") == 0);
  assert(css_inliner_options_set_extra_css(options, NULL) == CSS_RESULT_OK);
  assert(css_inline_to(options, "<h1>Test</h1>", output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1>Test</h1></body></html>") ==
         0);
  css_inliner_options_free(options);
}

static void test_preallocate_node_capacity(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_preallocate_node_capacity(options, 1024) ==
         CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED) == 0);
  css_inliner_options_free(options);
}

static void test_inline_fragment(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  char output[MAX_SIZE];
  assert(css_inline_fragment_to(options, SAMPLE_FRAGMENT, SAMPLE_FRAGMENT_STYLE, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED_FRAGMENT) == 0);
  css_inliner_options_free(options);
}

static void test_inline_fragment_keep_at_rules(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_at_rules(options, true) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_fragment_to(options, SAMPLE_FRAGMENT, SAMPLE_FRAGMENT_STYLE, output, sizeof(output)) ==
         CSS_RESULT_UNSUPPORTED_FRAGMENT_OPTION);
  css_inliner_options_free(options);
}

static void test_remove_inlined_selectors(void) {
  char html[] = "<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_remove_inlined_selectors(options, true) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head><style>h2 { color: red; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_keep_classes(void) {
  char html[] = "<html><head><style>.a { color: blue; }</style></head><body><h1 class=\"a\">Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_classes(options, false) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_keep_ids(void) {
  char html[] = "<html><head><style>#a { color: blue; }</style></head><body><h1 id=\"a\">Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_ids(options, false) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_keep_important(void) {
  char html[] = "<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_important(options, false) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: blue;\">T</h1></body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_css_to_attributes(void) {
  char html[] = "<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head><body><table><tr><td>a</td></tr></table></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_css_to_attributes(options, true) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><table align=\"center\" style=\"margin: 0 auto;\"><tbody><tr><td bgcolor=\"#ff0000\" style=\"background-color: #ff0000;\">a</td></tr></tbody></table></body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_resolve_css_variables(void) {
  char html[] = "<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  char output[MAX_SIZE];
  // Off by default: `var()` and the custom property stay in the output
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html style=\"--c: red;\"><head></head><body><h1 style=\"color: var(--c);\">Test</h1></body></html>") == 0);
  assert(css_inliner_options_set_resolve_css_variables(options, true) == CSS_RESULT_OK);
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: red;\">Test</h1></body></html>") == 0);
  assert(strstr(output, "var(") == NULL);
  assert(strstr(output, "--c") == NULL);
  css_inliner_options_free(options);
}

static void test_media_type(void) {
  char html[] = "<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_media_type(options, "print") == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: red;\">Test</h1></body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_template_syntax(void) {
  char html[] = "<html><head><style>td { color: red; }</style></head><body><table>{% for x in xs %}<tr><td>[[ x ]]</td></tr>{% endfor %}</table></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_add_template_syntax(options, "jinja") == CSS_RESULT_OK);
  assert(css_inliner_options_add_template_delimiters(options, "[[", "]]") == CSS_RESULT_OK);
  assert(css_inliner_options_add_template_syntax(options, "django") == CSS_RESULT_INVALID_TEMPLATE_SYNTAX);
  assert(css_inliner_options_add_template_delimiters(options, NULL, "]]") == CSS_RESULT_INVALID_TEMPLATE_SYNTAX);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><table>{% for x in xs %}<tbody><tr><td style=\"color: red;\">[[ x ]]</td></tr>{% endfor %}</tbody></table></body></html>") == 0);
  css_inliner_options_free(options);
}

#define TAG_HANDLING_STYLE "<style>h1 { color: blue; } h1:hover { color: red; }</style>"
#define TAG_HANDLING_LINK "<link rel=\"stylesheet\" href=\"missing.css\">"
#define INLINED_H1 "<h1 style=\"color: blue;\">T</h1>"

static void assert_style_tags(const char *value, const char *expected) {
  char html[] = "<html><head>" TAG_HANDLING_STYLE "</head><body><h1>T</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_style_tags(options, value) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, expected) == 0);
  css_inliner_options_free(options);
}

static void test_style_tags(void) {
  assert_style_tags("keep", "<html><head>" TAG_HANDLING_STYLE "</head><body><h1>T</h1></body></html>");
  assert_style_tags("remove", "<html><head></head><body><h1>T</h1></body></html>");
  assert_style_tags("inline", "<html><head></head><body>" INLINED_H1 "</body></html>");
}

static void assert_link_tags(const char *value, const char *expected) {
  char html[] = "<html><head>" TAG_HANDLING_LINK "</head><body><h1>T</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_link_tags(options, value) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, expected) == 0);
  css_inliner_options_free(options);
}

static void test_link_tags(void) {
  assert_link_tags("keep", "<html><head>" TAG_HANDLING_LINK "</head><body><h1>T</h1></body></html>");
  assert_link_tags("remove", "<html><head></head><body><h1>T</h1></body></html>");
}

static void test_invalid_tag_handling(void) {
  char html[] = "<html><head>" TAG_HANDLING_STYLE "</head><body><h1>T</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_style_tags(options, "keep") == CSS_RESULT_OK);
  assert(css_inliner_options_set_style_tags(options, "drop") == CSS_RESULT_INVALID_TAG_HANDLING);
  assert(css_inliner_options_set_style_tags(options, "inline_keep") == CSS_RESULT_INVALID_TAG_HANDLING);
  assert(css_inliner_options_set_link_tags(options, "drop") == CSS_RESULT_INVALID_TAG_HANDLING);
  assert(css_inliner_options_set_style_tags(NULL, "keep") == CSS_RESULT_NULL_OPTIONS);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, html) == 0);
  assert(css_inliner_options_set_style_tags(options, NULL) == CSS_RESULT_OK);
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body>" INLINED_H1 "</body></html>") == 0);
  css_inliner_options_free(options);
}

#define KEEP_UNINLINED_CSS_HTML                                                \
  "<html><head><style>h1 { color: blue; } h1:hover { color: red; } "           \
  ".unused { color: red; } @media (max-width: 600px) { h1 { color: red; } "   \
  ".unused { color: red; } }</style></head><body><h1>T</h1></body></html>"

static void assert_keep_uninlined_css(const char *value, const char *head) {
  char html[] = KEEP_UNINLINED_CSS_HTML;
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_uninlined_css(options, value) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  char expected[MAX_SIZE];
  snprintf(expected, sizeof(expected), "<html><head>%s</head><body>" INLINED_H1 "</body></html>", head);
  assert(strcmp(output, expected) == 0);
  css_inliner_options_free(options);
}

static void test_keep_uninlined_css(void) {
  assert_keep_uninlined_css("none", "");
  assert_keep_uninlined_css("at_rules", "<style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>");
  assert_keep_uninlined_css("used_at_rules", "<style>@media (max-width: 600px) { h1 { color: red; } }</style>");
  assert_keep_uninlined_css("all", "<style>h1:hover { color: red; }\n.unused { color: red; }\n@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>");
  assert_keep_uninlined_css("used", "<style>h1:hover { color: red; }\n@media (max-width: 600px) { h1 { color: red; } }</style>");
}

static void test_invalid_keep_uninlined_css(void) {
  char html[] = KEEP_UNINLINED_CSS_HTML;
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_uninlined_css(options, "all") == CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_uninlined_css(options, "some") == CSS_RESULT_INVALID_KEEP_UNINLINED_CSS);
  assert(css_inliner_options_set_keep_uninlined_css(NULL, "all") == CSS_RESULT_NULL_OPTIONS);
  assert(css_inliner_options_set_keep_uninlined_css(options, NULL) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body>" INLINED_H1 "</body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_remove_unused_at_rules(void) {
  char html[] = "<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_at_rules(options, true) == CSS_RESULT_OK);
  assert(css_inliner_options_set_remove_unused_at_rules(options, true) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head><style>@media print { h1 { color: blue; } } </style></head><body><h1>Test</h1></body></html>") == 0);
  css_inliner_options_free(options);
}

#define KEEP_AT_RULES_HTML                                                     \
  "<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { "  \
  "color: red; } }</style></head><body><h1>T</h1></body></html>"

static void test_keep_at_rules_without_new_options(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_at_rules(options, true) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, KEEP_AT_RULES_HTML, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head><style>@media (max-width: 600px) { h1 { color: red; } } </style></head><body>" INLINED_H1 "</body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_keep_at_rules_with_new_options(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_at_rules(options, true) == CSS_RESULT_OK);
  assert(css_inliner_options_set_style_tags(options, "inline") == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, KEEP_AT_RULES_HTML, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head><style>@media (max-width: 600px) { h1 { color: red; } }</style></head><body>" INLINED_H1 "</body></html>") == 0);
  css_inliner_options_free(options);
}

static void test_conflicting_options(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_at_rules(options, false) == CSS_RESULT_OK);
  assert(css_inliner_options_set_keep_uninlined_css(options, "at_rules") == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inline_to(options, KEEP_AT_RULES_HTML, output, sizeof(output)) == CSS_RESULT_CONFLICTING_OPTIONS);
  css_inliner_options_free(options);
  options = css_inliner_options_new();
  assert(css_inliner_options_set_keep_link_tags(options, true) == CSS_RESULT_OK);
  assert(css_inliner_options_set_style_tags(options, "inline") == CSS_RESULT_OK);
  assert(css_inline_to(options, KEEP_AT_RULES_HTML, output, sizeof(output)) == CSS_RESULT_CONFLICTING_OPTIONS);
  css_inliner_options_free(options);
}

static void test_inliner_reuse_with_extra_css(void) {
  char extra_css[] = "h1 { color: blue; }";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_extra_css(options, extra_css) ==
         CSS_RESULT_OK);
  // The options own their copy of `extra_css`
  memset(extra_css, 0, sizeof(extra_css));
  CssInliner *inliner = NULL;
  assert(css_inliner_new(options, &inliner) == CSS_RESULT_OK);
  assert(inliner != NULL);
  // The handle does not borrow from the options
  css_inliner_options_free(options);
  char output[MAX_SIZE];
  for (int i = 0; i < 2; i++) {
    assert(css_inliner_inline_to(inliner, "<h1>Test</h1>", output,
                                 sizeof(output)) == CSS_RESULT_OK);
    assert(strcmp(output, "<html><head></head><body><h1 style=\"color: "
                          "blue;\">Test</h1></body></html>") == 0);
  }
  css_inliner_free(inliner);
}

static void test_inliner_fragment(void) {
  CssInlinerOptions *options = css_inliner_options_new();
  CssInliner *inliner = NULL;
  assert(css_inliner_new(options, &inliner) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inliner_inline_fragment_to(inliner, SAMPLE_FRAGMENT,
                                        SAMPLE_FRAGMENT_STYLE, output,
                                        sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED_FRAGMENT) == 0);
  css_inliner_free(inliner);
  css_inliner_options_free(options);
}

static void test_inliner_invalid_options(void) {
  CssInliner *inliner = (CssInliner *)&inliner;
  assert(css_inliner_new(NULL, &inliner) == CSS_RESULT_NULL_OPTIONS);
  assert(inliner == NULL);
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_new(options, NULL) == CSS_RESULT_NULL_OPTIONS);
  css_inliner_options_free(options);
}

static void test_inliner_free_null(void) { css_inliner_free(NULL); }

#ifndef _WIN32
static atomic_int stylesheet_requests;

static void *serve_stylesheet(void *arg) {
  int listener = *(int *)arg;
  const char response[] = "HTTP/1.1 200 OK\r\n"
                          "Content-Type: text/css\r\n"
                          "Content-Length: 19\r\n"
                          "Connection: close\r\n\r\n"
                          "h1 { color: blue; }";
  for (;;) {
    int connection = accept(listener, NULL, NULL);
    if (connection < 0) {
      return NULL;
    }
    char request[1024];
    size_t received = 0;
    ssize_t count;
    while (received < sizeof(request) - 1 &&
           (count = recv(connection, request + received,
                         sizeof(request) - 1 - received, 0)) > 0) {
      received += (size_t)count;
      request[received] = '\0';
      if (strstr(request, "\r\n\r\n") != NULL) {
        break;
      }
    }
    atomic_fetch_add(&stylesheet_requests, 1);
    send(connection, response, sizeof(response) - 1, 0);
    close(connection);
  }
}

static void test_inliner_keeps_stylesheet_cache(void) {
  static int listener;
  listener = socket(AF_INET, SOCK_STREAM, 0);
  assert(listener >= 0);
  struct sockaddr_in address = {0};
  address.sin_family = AF_INET;
  address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  address.sin_port = 0;
  assert(bind(listener, (struct sockaddr *)&address, sizeof(address)) == 0);
  socklen_t address_size = sizeof(address);
  assert(getsockname(listener, (struct sockaddr *)&address, &address_size) ==
         0);
  assert(listen(listener, 8) == 0);
  pthread_t server;
  assert(pthread_create(&server, NULL, serve_stylesheet, &listener) == 0);
  pthread_detach(server);

  char html[MAX_SIZE];
  snprintf(html, sizeof(html),
           "<html><head><link href=\"http://127.0.0.1:%d/external.css\" "
           "rel=\"stylesheet\"></head><body><h1>Test</h1></body></html>",
           ntohs(address.sin_port));
  const char expected[] = "<html><head></head><body><h1 style=\"color: "
                          "blue;\">Test</h1></body></html>";
  CssInlinerOptions *options = css_inliner_options_new();
  assert(css_inliner_options_set_cache(options, 8) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  CssInliner *inliner = NULL;
  assert(css_inliner_new(options, &inliner) == CSS_RESULT_OK);
  for (int i = 0; i < 2; i++) {
    assert(css_inliner_inline_to(inliner, html, output, sizeof(output)) ==
           CSS_RESULT_OK);
    assert(strcmp(output, expected) == 0);
  }
  assert(atomic_load(&stylesheet_requests) == 1);
  css_inliner_free(inliner);
  css_inliner_options_free(options);
}
#endif

int main(void) {
  test_default_options();
  test_every_option_settable();
  test_setters_null_options();
  test_options_free_null();
  test_null_options();
  test_output_size_too_small();
  test_output_size_zero();
  test_missing_stylesheet();
  test_invalid_base_url();
  test_rewrite_urls_against();
  test_invalid_rewrite_urls_against();
  test_file_scheme();
  test_cache_one_shot();
  test_cache_invalid();
  test_invalid_utf8_strings();
  test_extra_css_cleared_with_null();
  test_preallocate_node_capacity();
  test_inline_fragment();
  test_inline_fragment_keep_at_rules();
  test_remove_inlined_selectors();
  test_keep_classes();
  test_keep_ids();
  test_keep_important();
  test_css_to_attributes();
  test_resolve_css_variables();
  test_media_type();
  test_template_syntax();
  test_style_tags();
  test_link_tags();
  test_invalid_tag_handling();
  test_keep_uninlined_css();
  test_invalid_keep_uninlined_css();
  test_remove_unused_at_rules();
  test_keep_at_rules_without_new_options();
  test_keep_at_rules_with_new_options();
  test_conflicting_options();
  test_inliner_reuse_with_extra_css();
  test_inliner_fragment();
  test_inliner_invalid_options();
  test_inliner_free_null();
#ifndef _WIN32
  test_inliner_keeps_stylesheet_cache();
#endif
  return 0;
}
