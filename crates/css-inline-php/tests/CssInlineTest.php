<?php

declare(strict_types=1);

use CssInline\CssInliner;
use CssInline\StylesheetCache;
use PHPUnit\Framework\TestCase;

class CssInlineTest extends TestCase
{
    public function testExtensionName(): void
    {
        $this->assertTrue(extension_loaded('css_inline'));
    }

    public function testVersion(): void
    {
        $this->assertMatchesRegularExpression('/^\d+\.\d+\.\d+$/', \CssInline\VERSION);
    }

    public function testBasicInline(): void
    {
        $html = '<style>h1 { color: blue; }</style><h1>Hello</h1>';
        $result = CssInline\inline($html);
        $this->assertStringContainsString('style="color: blue;"', $result);
        $this->assertStringNotContainsString('<style>', $result);
    }

    public function testInlineFragment(): void
    {
        $html = '<h1>Hello</h1>';
        $css = 'h1 { color: red; }';
        $result = CssInline\inlineFragment(html: $html, css: $css);
        $this->assertStringContainsString('style="color: red;"', $result);
    }

    public function testInlineMany(): void
    {
        $html1 = '<style>h1 { color: blue; }</style><h1>Hello</h1>';
        $html2 = '<style>p { color: red; }</style><p>World</p>';
        $results = CssInline\inlineMany([$html1, $html2]);

        $this->assertCount(2, $results);
        $this->assertStringContainsString('style="color: blue;"', $results[0]);
        $this->assertStringContainsString('style="color: red;"', $results[1]);
    }

    public function testInlineManyFragments(): void
    {
        $html1 = '<h1>Hello</h1>';
        $html2 = '<h1>World</h1>';
        $css = 'h1 { color: green; }';
        $results = CssInline\inlineManyFragments([$html1, $html2], $css);

        $this->assertCount(2, $results);
        $this->assertStringContainsString('style="color: green;"', $results[0]);
        $this->assertStringContainsString('style="color: green;"', $results[1]);
    }

    public function testCssInlinerWithExtraCss(): void
    {
        $inliner = new CssInliner(
            extraCss: 'p { color: green; }'
        );

        $html = '<p>Test</p>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('style="color: green;"', $result);
    }

    public function testCssInlinerWithDisabledInlining(): void
    {
        $inliner = new CssInliner(
            inlineStyleTags: false,
            keepStyleTags: true,
        );

        $html = '<style>h1 { color: blue; }</style><h1>Test</h1>';
        $result = $inliner->inline($html);

        $this->assertStringNotContainsString('style="color: blue;"', $result);
        $this->assertStringContainsString('<style>', $result);
    }

    public function testCssInlinerWithBaseUrl(): void
    {
        $inliner = new CssInliner(
            baseUrl: 'https://example.com/'
        );

        $html = '<p>Test</p>';
        $result = $inliner->inline($html);

        $this->assertIsString($result);
    }

    public function testCssInlinerInlineFragment(): void
    {
        $inliner = new CssInliner();
        $html = '<h1>Hello</h1>';
        $css = 'h1 { color: purple; }';
        $result = $inliner->inlineFragment($html, $css);

        $this->assertStringContainsString('style="color: purple;"', $result);
    }

    public function testInlineFragmentKeepAtRules(): void
    {
        $inliner = new CssInliner(keepAtRules: true);

        $this->expectException(\CssInline\UnsupportedFragmentOptionError::class);
        $this->expectExceptionMessage('`keep_at_rules` is not supported for fragment inlining');

        $inliner->inlineFragment('<h1>Hello</h1>', 'h1 { color: purple; }');
    }

    public function testCssInlinerInlineMany(): void
    {
        $inliner = new CssInliner();
        $html1 = '<style>h1 { color: blue; }</style><h1>Hello</h1>';
        $html2 = '<style>p { color: red; }</style><p>World</p>';
        $results = $inliner->inlineMany([$html1, $html2]);

        $this->assertCount(2, $results);
        $this->assertStringContainsString('style="color: blue;"', $results[0]);
        $this->assertStringContainsString('style="color: red;"', $results[1]);
    }

    public function testCssInlinerInlineManyFragments(): void
    {
        $inliner = new CssInliner();
        $html1 = '<h1>Hello</h1>';
        $html2 = '<h1>World</h1>';
        $css = 'h1 { color: orange; }';
        $results = $inliner->inlineManyFragments([$html1, $html2], $css);

        $this->assertCount(2, $results);
        $this->assertStringContainsString('style="color: orange;"', $results[0]);
        $this->assertStringContainsString('style="color: orange;"', $results[1]);
    }

    public static function inlineManyKeysProvider(): array
    {
        $css = 'h1 { color: red; }';
        $calls = [
            'inlineMany' => static fn(array $htmls) => CssInline\inlineMany(
                array_map(static fn(string $html) => "<style>{$css}</style>{$html}", $htmls)
            ),
            'inlineManyFragments' => static fn(array $htmls) => CssInline\inlineManyFragments($htmls, $css),
            'CssInliner::inlineMany' => static fn(array $htmls) => (new CssInliner())->inlineMany(
                array_map(static fn(string $html) => "<style>{$css}</style>{$html}", $htmls)
            ),
            'CssInliner::inlineManyFragments' => static fn(array $htmls) => (new CssInliner())->inlineManyFragments($htmls, $css),
        ];
        $inputs = [
            'string keys' => ['second' => '<h1>Two</h1>', 'first' => '<h1>One</h1>'],
            'integer keys' => [5 => '<h1>One</h1>', 2 => '<h1>Two</h1>'],
            'list' => ['<h1>One</h1>', '<h1>Two</h1>'],
        ];
        $cases = [];
        foreach ($calls as $callName => $call) {
            foreach ($inputs as $inputName => $input) {
                $cases["{$callName} with {$inputName}"] = [$call, $input];
            }
        }
        return $cases;
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('inlineManyKeysProvider')]
    public function testInlineManyKeepsKeys(callable $call, array $htmls): void
    {
        $results = $call($htmls);

        $this->assertSame(array_keys($htmls), array_keys($results));
        foreach ($htmls as $key => $html) {
            $this->assertStringContainsString(str_replace('<h1>', '<h1 style="color: red;">', $html), $results[$key]);
        }
    }

    public function testMultipleStylesInline(): void
    {
        $html = <<<HTML
            <style>
                h1 { color: blue; font-size: 20px; }
                p { margin: 10px; }
            </style>
            <h1>Title</h1>
            <p>Paragraph</p>
            HTML;

        $result = CssInline\inline($html);

        $this->assertStringContainsString('color: blue', $result);
        $this->assertStringContainsString('font-size: 20px', $result);
        $this->assertStringContainsString('margin: 10px', $result);
    }

    public function testPreserveExistingInlineStyles(): void
    {
        $html = '<style>h1 { color: blue; }</style><h1 style="font-size: 24px;">Hello</h1>';
        $result = CssInline\inline($html);

        $this->assertStringContainsString('color: blue', $result);
        $this->assertStringContainsString('font-size: 24px', $result);
    }

    public function testKeepAtRules(): void
    {
        $inliner = new CssInliner(
            keepAtRules: true,
        );

        $html = '<style>h1 { color: blue; } @media (max-width: 600px) { h1 { font-size: 18px; } }</style><h1>Test</h1>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('style="color: blue;"', $result);
        $this->assertStringContainsString('@media', $result);
    }

    public function testMinifyCss(): void
    {
        $inliner = new CssInliner(
            minifyCss: true,
        );

        $html = '<style>h1 { color: blue; font-weight: bold; }</style><h1>Test</h1>';
        $result = $inliner->inline($html);

        // Minified CSS should not have trailing semicolon or extra spaces
        $this->assertStringContainsString('style="color:blue;font-weight:bold"', $result);
    }

    public function testStylesheetCache(): void
    {
        $cache = new StylesheetCache(size: 10);
        $inliner = new CssInliner(
            cache: $cache,
        );

        $html = '<p>Test</p>';
        $result = $inliner->inline($html);

        $this->assertIsString($result);
    }

    public function testKeepLinkTags(): void
    {
        $inliner = new CssInliner(
            keepLinkTags: true,
            loadRemoteStylesheets: false,
        );

        $html = '<link rel="stylesheet" href="style.css"><p>Test</p>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('<link', $result);
    }

    public function testDataCssInlineIgnore(): void
    {
        $html = '<style>h1 { color: blue; }</style><h1 data-css-inline="ignore">Hello</h1>';
        $result = CssInline\inline($html);

        $this->assertStringNotContainsString('style="color: blue;"', $result);
        $this->assertStringContainsString('data-css-inline="ignore"', $result);
    }

    public function testDataCssInlineKeep(): void
    {
        $inliner = new CssInliner(
            keepStyleTags: false,
        );

        $html = '<style data-css-inline="keep">h1 { color: blue; }</style><h1>Hello</h1>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('<style', $result);
        $this->assertStringContainsString('style="color: blue;"', $result);
    }

    public function testInvalidBaseUrl(): void
    {
        $this->expectException(\CssInline\InvalidUrlError::class);

        new CssInliner(
            baseUrl: 'not-a-valid-url'
        );
    }

    public function testRewriteUrlsAgainst(): void
    {
        $inliner = new CssInliner(
            rewriteUrlsAgainst: 'https://example.com/mail/',
        );

        $html = '<html><head></head><body><a href="page.html"><img src="/logo.png"></a></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head></head><body><a href="https://example.com/mail/page.html"><img src="https://example.com/logo.png"></a></body></html>',
            $result
        );
    }

    public function testInvalidRewriteUrlsAgainst(): void
    {
        $this->expectException(\CssInline\InvalidUrlError::class);

        new CssInliner(
            rewriteUrlsAgainst: 'mail/'
        );
    }

    public function testMissingStylesheet(): void
    {
        $this->expectException(\CssInline\MissingStylesheetError::class);
        $this->expectExceptionMessage('Missing stylesheet file: tests/missing.css');

        \CssInline\inline('<html><head><link href="tests/missing.css" rel="stylesheet"></head><body></body></html>');
    }

    public function testUnreadableStylesheet(): void
    {
        $this->expectException(\CssInline\IoError::class);

        \CssInline\inline('<html><head><link href="tests" rel="stylesheet"></head><body></body></html>');
    }

    public function testNetworkError(): void
    {
        $this->expectException(\CssInline\NetworkError::class);
        $this->expectExceptionMessage('builder error: http:');

        \CssInline\inline('<html><head><link href="http:" rel="stylesheet"></head><body></body></html>');
    }

    public static function errorClassProvider(): array
    {
        return [
            ['CssInline\MissingStylesheetError'],
            ['CssInline\IoError'],
            ['CssInline\NetworkError'],
            ['CssInline\UnsupportedFragmentOptionError'],
            ['CssInline\InvalidUrlError'],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('errorClassProvider')]
    public function testErrorsAreInlineErrors(string $class): void
    {
        $this->assertTrue(is_subclass_of($class, \CssInline\InlineError::class));
    }

    public function testClassesAreFinal(): void
    {
        $this->assertTrue((new \ReflectionClass(CssInliner::class))->isFinal());
        $this->assertTrue((new \ReflectionClass(StylesheetCache::class))->isFinal());
        $this->assertFalse((new \ReflectionClass(\CssInline\InlineError::class))->isFinal());
    }

    public function testInvalidCacheSize(): void
    {
        $this->expectException(\ValueError::class);
        $this->expectExceptionMessage('Cache size must be an integer greater than zero');

        new StylesheetCache(size: 0);
    }

    public function testNegativePreallocateNodeCapacity(): void
    {
        $this->expectException(\ValueError::class);
        $this->expectExceptionMessage('preallocateNodeCapacity must be a non-negative integer');

        new CssInliner(
            preallocateNodeCapacity: -1
        );
    }

    public function testPreallocateNodeCapacity(): void
    {
        $inliner = new CssInliner(
            preallocateNodeCapacity: 100
        );

        $html = '<style>h1 { color: blue; }</style><h1>Hello</h1>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('style="color: blue;"', $result);
    }

    public function testLoadRemoteStylesheetsDisabled(): void
    {
        $inliner = new CssInliner(
            loadRemoteStylesheets: false,
        );

        // When remote stylesheets are disabled, link tags should be ignored
        $html = '<link rel="stylesheet" href="https://example.com/style.css"><p>Test</p>';
        $result = $inliner->inline($html);

        $this->assertIsString($result);
    }

    public function testApplyWidthAttributes(): void
    {
        $inliner = new CssInliner(
            applyWidthAttributes: true,
        );

        $html = '<html><head><style>td { width: 100px; }</style></head><body><table><tr><td>Test</td></tr></table></body></html>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('width="100"', $result);
    }

    public function testApplyHeightAttributes(): void
    {
        $inliner = new CssInliner(
            applyHeightAttributes: true,
        );

        $html = '<html><head><style>td { height: 50px; }</style></head><body><table><tr><td>Test</td></tr></table></body></html>';
        $result = $inliner->inline($html);

        $this->assertStringContainsString('height="50"', $result);
    }

    public function testCssToAttributes(): void
    {
        $inliner = new CssInliner(
            cssToAttributes: true,
        );

        $html = '<html><head><style>table { margin: 0 auto } td { background-color: #ff0000 }</style></head><body><table><tr><td>a</td></tr></table></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head></head><body><table align="center" style="margin: 0 auto;"><tbody><tr><td bgcolor="#ff0000" style="background-color: #ff0000;">a</td></tr></tbody></table></body></html>',
            $result
        );
    }

    public function testMediaType(): void
    {
        $inliner = new CssInliner(
            mediaType: 'print',
        );

        $html = '<html><head><style>@media print { h1 { color: red } } @media screen { h1 { color: blue } }</style></head><body><h1>Test</h1></body></html>';

        $this->assertEquals(
            '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
            $inliner->inline($html)
        );
    }

    public function testTemplateSyntax(): void
    {
        $inliner = new CssInliner(
            templateSyntax: ['jinja'],
            templateDelimiters: [['[[', ']]']],
        );

        $html = '<html><head><style>td { color: red; }</style></head><body><table>{% for x in xs %}<tr><td>[[ x ]]</td></tr>{% endfor %}</table></body></html>';

        $this->assertEquals(
            '<html><head></head><body><table>{% for x in xs %}<tbody><tr><td style="color: red;">[[ x ]]</td></tr>{% endfor %}</tbody></table></body></html>',
            $inliner->inline($html)
        );
    }

    public function testUnknownTemplateSyntax(): void
    {
        $this->expectException(\ValueError::class);
        $this->expectExceptionMessage('unknown template syntax `django`, expected one of: handlebars, jinja, erb, php, blade, freemarker');

        new CssInliner(templateSyntax: ['django']);
    }

    private const TAG_HANDLING_STYLE = '<style>h1 { color: blue; } h1:hover { color: red; }</style>';
    private const TAG_HANDLING_LINK = '<link rel="stylesheet" href="missing.css">';

    public static function styleTagsProvider(): array
    {
        $inlined = '<h1 style="color: blue;">T</h1>';
        return [
            'keep' => ['keep', self::TAG_HANDLING_STYLE, '<h1>T</h1>'],
            'remove' => ['remove', '', '<h1>T</h1>'],
            'inline' => ['inline', '', $inlined],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('styleTagsProvider')]
    public function testStyleTags(string $value, string $head, string $body): void
    {
        $inliner = new CssInliner(styleTags: $value);

        $html = '<html><head>' . self::TAG_HANDLING_STYLE . '</head><body><h1>T</h1></body></html>';

        $this->assertEquals("<html><head>$head</head><body>$body</body></html>", $inliner->inline($html));
    }

    public static function linkTagsProvider(): array
    {
        return [
            'keep' => ['keep', self::TAG_HANDLING_LINK],
            'remove' => ['remove', ''],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('linkTagsProvider')]
    public function testLinkTags(string $value, string $head): void
    {
        $inliner = new CssInliner(linkTags: $value);

        $html = '<html><head>' . self::TAG_HANDLING_LINK . '</head><body><h1>T</h1></body></html>';

        $this->assertEquals("<html><head>$head</head><body><h1>T</h1></body></html>", $inliner->inline($html));
    }

    public static function tagHandlingOptionProvider(): array
    {
        return [
            'styleTags' => ['styleTags'],
            'linkTags' => ['linkTags'],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('tagHandlingOptionProvider')]
    public function testUnknownTagHandling(string $option): void
    {
        $this->expectException(\ValueError::class);
        $this->expectExceptionMessage('unknown tag handling `drop`, expected one of: keep, remove, inline');

        new CssInliner(...[$option => 'drop']);
    }

    private const KEEP_UNINLINED_CSS_STYLE = '<style>h1 { color: blue; } h1:hover { color: red; } .unused { color: red; } '
        . '@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>';

    public static function keepUninlinedCssProvider(): array
    {
        return [
            'none' => ['none', ''],
            'at_rules' => ['at_rules', '<style>@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>'],
            'used_at_rules' => ['used_at_rules', '<style>@media (max-width: 600px) { h1 { color: red; } }</style>'],
            'all' => [
                'all',
                "<style>h1:hover { color: red; }\n.unused { color: red; }\n"
                    . '@media (max-width: 600px) { h1 { color: red; } .unused { color: red; } }</style>',
            ],
            'used' => ['used', "<style>h1:hover { color: red; }\n@media (max-width: 600px) { h1 { color: red; } }</style>"],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('keepUninlinedCssProvider')]
    public function testKeepUninlinedCss(string $value, string $head): void
    {
        $inliner = new CssInliner(keepUninlinedCss: $value);

        $html = '<html><head>' . self::KEEP_UNINLINED_CSS_STYLE . '</head><body><h1>T</h1></body></html>';

        $this->assertEquals(
            "<html><head>$head</head><body><h1 style=\"color: blue;\">T</h1></body></html>",
            $inliner->inline($html)
        );
    }

    public function testUnknownKeepUninlinedCss(): void
    {
        $this->expectException(\ValueError::class);
        $this->expectExceptionMessage('unknown keep_uninlined_css value `some`, expected one of: none, at_rules, used_at_rules, all, used');

        new CssInliner(keepUninlinedCss: 'some');
    }

    private const KEEP_AT_RULES_HTML = '<html><head><style>h1 { color: blue; } @media (max-width: 600px) { h1 { color: red; } }</style></head><body><h1>T</h1></body></html>';

    public function testKeepAtRulesWithoutNewOptions(): void
    {
        $inliner = new CssInliner(keepAtRules: true);

        $this->assertEquals(
            '<html><head><style>@media (max-width: 600px) { h1 { color: red; } } </style></head><body><h1 style="color: blue;">T</h1></body></html>',
            $inliner->inline(self::KEEP_AT_RULES_HTML)
        );
    }

    public function testKeepAtRulesWithNewOptions(): void
    {
        $inliner = new CssInliner(keepAtRules: true, styleTags: 'inline');

        $this->assertEquals(
            (new CssInliner(keepUninlinedCss: 'at_rules'))->inline(self::KEEP_AT_RULES_HTML),
            $inliner->inline(self::KEEP_AT_RULES_HTML)
        );
    }

    public static function conflictingOptionsProvider(): array
    {
        return [
            [['keepAtRules' => false, 'keepUninlinedCss' => 'at_rules'], '`keep_at_rules=false` conflicts with `keep_uninlined_css="at_rules"`; remove `keep_at_rules`'],
            [['keepLinkTags' => true, 'styleTags' => 'inline'], '`keep_link_tags=true` without `load_remote_stylesheets=false` needs `link_tags`: "inline" loads the stylesheet and removes the `<link>`, "keep" keeps the `<link>` without loading it'],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('conflictingOptionsProvider')]
    public function testConflictingOptions(array $options, string $message): void
    {
        $inliner = new CssInliner(...$options);

        $this->expectException(\ValueError::class);
        $this->expectExceptionMessage($message);

        $inliner->inline(self::KEEP_AT_RULES_HTML);
    }

    public function testResolveCssVariablesDefault(): void
    {
        $inliner = new CssInliner();

        $html = '<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html style="--c: red;"><head></head><body><h1 style="color: var(--c);">Test</h1></body></html>',
            $result
        );
    }

    public function testResolveCssVariables(): void
    {
        $inliner = new CssInliner(
            resolveCssVariables: true,
        );

        $html = '<html><head><style>:root{--c:red} h1{color:var(--c)}</style></head><body><h1>Test</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head></head><body><h1 style="color: red;">Test</h1></body></html>',
            $result
        );
        $this->assertStringNotContainsString('var(', $result);
        $this->assertStringNotContainsString('--c', $result);
    }

    public function testRemoveClasses(): void
    {
        $inliner = new CssInliner(
            keepClasses: false,
        );

        $html = '<html><head><style>.a { color: blue; }</style></head><body><h1 class="a">Test</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
            $result
        );
    }

    public function testRemoveIds(): void
    {
        $inliner = new CssInliner(
            keepIds: false,
        );

        $html = '<html><head><style>#a { color: blue; }</style></head><body><h1 id="a">Test</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head></head><body><h1 style="color: blue;">Test</h1></body></html>',
            $result
        );
    }

    public function testRemoveImportant(): void
    {
        $inliner = new CssInliner(
            keepImportant: false,
        );

        $html = '<html><head><style>h1 { color: blue !important; }</style></head><body><h1>T</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head></head><body><h1 style="color: blue;">T</h1></body></html>',
            $result
        );
    }

    public function testRemoveUnusedAtRules(): void
    {
        $inliner = new CssInliner(
            keepAtRules: true,
            removeUnusedAtRules: true,
        );

        $html = '<html><head><style>@media print { h1 { color: blue; } h2 { color: red; } }</style></head><body><h1>Test</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head><style>@media print { h1 { color: blue; } } </style></head><body><h1>Test</h1></body></html>',
            $result
        );
    }

    public function testRemoveInlinedSelectors(): void
    {
        $inliner = new CssInliner(
            removeInlinedSelectors: true,
        );

        $html = '<html><head><style>h1 { color: blue; } h2 { color: red; }</style></head><body><h1>Test</h1></body></html>';
        $result = $inliner->inline($html);

        $this->assertEquals(
            '<html><head><style>h2 { color: red; }</style></head><body><h1 style="color: blue;">Test</h1></body></html>',
            $result
        );
    }
}
