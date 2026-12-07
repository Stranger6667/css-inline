package org.cssinline;

/** Template syntaxes whose code is kept as written. */
public enum TemplateSyntax {
	/** Handlebars and Mustache: {{ }}, {{{ }}} and {{!-- --}}. */
	HANDLEBARS,
	/** Jinja, Django, Nunjucks, Twig and Liquid: {{ }}, {% %} and {# #}. */
	JINJA,
	/** ERB and EJS: &lt;% %&gt;. */
	ERB,
	/** PHP: &lt;?php ?&gt; and &lt;?= ?&gt;. */
	PHP,
	/** Blade: {{ }}, {!! !!} and {{-- --}}. */
	BLADE,
	/** FreeMarker: &lt;#...&gt;, &lt;/#...&gt;, &lt;@...&gt;, &lt;/@...&gt; and ${ }. */
	FREEMARKER
}
