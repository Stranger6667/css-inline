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
  CssInlinerOptions options = css_inliner_default_options();
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED) == 0);
}

static void test_output_size_too_small(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions options = css_inliner_default_options();
  char output[1];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_IO_ERROR);
}

static void test_output_size_zero(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions options = css_inliner_default_options();
  char output[1] = {'X'};
  assert(css_inline_to(&options, html, output, 0) == CSS_RESULT_IO_ERROR);
  assert(output[0] == 'X');
  assert(css_inline_fragment_to(&options, "", "", output, 0) ==
         CSS_RESULT_IO_ERROR);
  assert(output[0] == 'X');
}

static void test_missing_stylesheet(void) {
  CssInlinerOptions options = css_inliner_default_options();
  char html[] =
      "<html><head><link href=\"tests/missing.css\" rel=\"stylesheet\" "
      "type=\"text/css\"></head><body><h1>Big Text</h1></body>";
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_MISSING_STYLESHEET);
}

static void test_invalid_base_url(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions options = css_inliner_default_options();
  options.base_url = "foo";
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_INVALID_URL);
}

static void test_rewrite_urls_against(void) {
  char html[] = "<html><head></head><body><a href=\"page.html\"><img "
                "src=\"/logo.png\"></a></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.rewrite_urls_against = "https://example.com/mail/";
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><a "
                        "href=\"https://example.com/mail/page.html\"><img "
                        "src=\"https://example.com/logo.png\"></a></body></html>") ==
         0);
}

static void test_invalid_rewrite_urls_against(void) {
  char html[MAX_SIZE];
  assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));
  CssInlinerOptions options = css_inliner_default_options();
  options.rewrite_urls_against = "mail/";
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_INVALID_URL);
  options.rewrite_urls_against = "mailto:user@example.com";
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_INVALID_URL);
}

static void test_file_scheme(void) {
  char html[] = "<html><head><link href=\"external.css\" rel=\"stylesheet\" "
                "type=\"text/css\"></head><body><h1>Big Text</h1></body>";
  CssInlinerOptions options = css_inliner_default_options();
  options.base_url = "file://tests/";
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) ==
         CSS_RESULT_OK);
}

static void test_cache_valid(void) {
    char html[MAX_SIZE];
    assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));

    StylesheetCache cache = css_inliner_stylesheet_cache(8);
    CssInlinerOptions options = css_inliner_default_options();
    options.cache = &cache;

    char first_output[MAX_SIZE];
    char second_output[MAX_SIZE];

    assert(css_inline_to(&options, html, first_output, sizeof(first_output)) == CSS_RESULT_OK);
    assert(strcmp(first_output, SAMPLE_INLINED) == 0);
}

static void test_cache_invalid(void) {
    char html[MAX_SIZE];
    assert(make_html(html, SAMPLE_STYLE, SAMPLE_BODY));

    StylesheetCache cache = css_inliner_stylesheet_cache(0);
    CssInlinerOptions options = css_inliner_default_options();
    options.cache = &cache;

    char first_output[MAX_SIZE];
    char second_output[MAX_SIZE];

    assert(css_inline_to(&options, html, first_output, sizeof(first_output)) == CSS_RESULT_INVALID_CACHE_SIZE);
}

static void test_inline_fragment(void) {
  CssInlinerOptions options = css_inliner_default_options();
  char output[MAX_SIZE];
  assert(css_inline_fragment_to(&options, SAMPLE_FRAGMENT, SAMPLE_FRAGMENT_STYLE, output, sizeof(output)) ==
         CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED_FRAGMENT) == 0);
}

static void test_inline_fragment_keep_at_rules(void) {
  CssInlinerOptions options = css_inliner_default_options();
  options.keep_at_rules = true;
  char output[MAX_SIZE];
  assert(css_inline_fragment_to(&options, SAMPLE_FRAGMENT, SAMPLE_FRAGMENT_STYLE, output, sizeof(output)) ==
         CSS_RESULT_UNSUPPORTED_FRAGMENT_OPTION);
}

static void test_remove_inlined_selectors(void) {
  char html[] = "<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.remove_inlined_selectors = true;
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head><style>h2 { color: red; }</style></head><body><h1 style=\"color: blue;\">Test</h1></body></html>") == 0);
}

static void test_keep_classes(void) {
  char html[] = "<html><head><style>.a { color: blue; }</style></head><body><h1 class=\"a\">Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.keep_classes = false;
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>") == 0);
}

static void test_keep_ids(void) {
  char html[] = "<html><head><style>#a { color: blue; }</style></head><body><h1 id=\"a\">Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.keep_ids = false;
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: blue;\">Test</h1></body></html>") == 0);
}

static void test_resolve_css_variables(void) {
  char html[] = "<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  char output[MAX_SIZE];
  // Off by default: `var()` and the custom property stay in the output
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html style=\"--c: red;\"><head></head><body><h1 style=\"color: var(--c);\">Test</h1></body></html>") == 0);
  options.resolve_css_variables = true;
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: red;\">Test</h1></body></html>") == 0);
  assert(strstr(output, "var(") == NULL);
  assert(strstr(output, "--c") == NULL);
}

static void test_media_type(void) {
  char html[] = "<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.media_type = "print";
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head></head><body><h1 style=\"color: red;\">Test</h1></body></html>") == 0);
}

static void test_remove_unused_at_rules(void) {
  char html[] = "<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.keep_at_rules = true;
  options.remove_unused_at_rules = true;
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, "<html><head><style>@media print { h1 { color: blue; } } </style></head><body><h1>Test</h1></body></html>") == 0);
}

static void test_inliner_reuse_with_extra_css(void) {
  char extra_css[] = "h1 { color: blue; }";
  CssInlinerOptions options = css_inliner_default_options();
  options.extra_css = extra_css;
  CssInliner *inliner = NULL;
  assert(css_inliner_new(&options, &inliner) == CSS_RESULT_OK);
  assert(inliner != NULL);
  // The handle owns its copy of `extra_css`
  memset(extra_css, 0, sizeof(extra_css));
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
  CssInlinerOptions options = css_inliner_default_options();
  CssInliner *inliner = NULL;
  assert(css_inliner_new(&options, &inliner) == CSS_RESULT_OK);
  char output[MAX_SIZE];
  assert(css_inliner_inline_fragment_to(inliner, SAMPLE_FRAGMENT,
                                        SAMPLE_FRAGMENT_STYLE, output,
                                        sizeof(output)) == CSS_RESULT_OK);
  assert(strcmp(output, SAMPLE_INLINED_FRAGMENT) == 0);
  css_inliner_free(inliner);
}

static void test_inliner_invalid_options(void) {
  CssInliner *inliner = (CssInliner *)&inliner;
  assert(css_inliner_new(NULL, &inliner) == CSS_RESULT_NULL_OPTIONS);
  assert(inliner == NULL);
  CssInlinerOptions options = css_inliner_default_options();
  assert(css_inliner_new(&options, NULL) == CSS_RESULT_NULL_OPTIONS);
  options.base_url = "foo";
  inliner = (CssInliner *)&inliner;
  assert(css_inliner_new(&options, &inliner) == CSS_RESULT_INVALID_URL);
  assert(inliner == NULL);
  options = css_inliner_default_options();
  StylesheetCache cache = css_inliner_stylesheet_cache(0);
  options.cache = &cache;
  inliner = (CssInliner *)&inliner;
  assert(css_inliner_new(&options, &inliner) ==
         CSS_RESULT_INVALID_CACHE_SIZE);
  assert(inliner == NULL);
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
  StylesheetCache cache = css_inliner_stylesheet_cache(8);
  CssInlinerOptions options = css_inliner_default_options();
  options.cache = &cache;
  char output[MAX_SIZE];

  // Each `css_inline_to` call starts with an empty cache
  for (int i = 0; i < 2; i++) {
    assert(css_inline_to(&options, html, output, sizeof(output)) ==
           CSS_RESULT_OK);
    assert(strcmp(output, expected) == 0);
  }
  assert(atomic_load(&stylesheet_requests) == 2);

  CssInliner *inliner = NULL;
  assert(css_inliner_new(&options, &inliner) == CSS_RESULT_OK);
  for (int i = 0; i < 2; i++) {
    assert(css_inliner_inline_to(inliner, html, output, sizeof(output)) ==
           CSS_RESULT_OK);
    assert(strcmp(output, expected) == 0);
  }
  assert(atomic_load(&stylesheet_requests) == 3);
  css_inliner_free(inliner);
}
#endif

static void test_offline(void) {
  char html[] = "<html><head><link href=\"http://127.0.0.1:1234/external.css\" rel=\"stylesheet\"></head><body><h1>Test</h1></body></html>";
  CssInlinerOptions options = css_inliner_default_options();
  options.offline = true;
  char output[MAX_SIZE];
  assert(css_inline_to(&options, html, output, sizeof(output)) == CSS_RESULT_STYLESHEET_NOT_CACHED);
}

int main(void) {
  test_default_options();
  test_output_size_too_small();
  test_output_size_zero();
  test_missing_stylesheet();
  test_invalid_base_url();
  test_rewrite_urls_against();
  test_invalid_rewrite_urls_against();
  test_file_scheme();
  test_cache_valid();
  test_cache_invalid();
  test_inline_fragment();
  test_inline_fragment_keep_at_rules();
  test_remove_inlined_selectors();
  test_keep_classes();
  test_keep_ids();
  test_resolve_css_variables();
  test_media_type();
  test_remove_unused_at_rules();
  test_inliner_reuse_with_extra_css();
  test_inliner_fragment();
  test_inliner_invalid_options();
  test_inliner_free_null();
#ifndef _WIN32
  test_inliner_keeps_stylesheet_cache();
#endif
  test_offline();
  return 0;
}
