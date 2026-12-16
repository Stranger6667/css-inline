from collections.abc import Iterable

class StylesheetCache:
    def __init__(self, size: int = 8) -> None: ...

class CSSInliner:
    def __init__(
        self,
        *,
        inline_style_tags: bool = True,
        keep_style_tags: bool = False,
        keep_link_tags: bool = False,
        keep_at_rules: bool = False,
        minify_css: bool = False,
        base_url: str | None = None,
        load_remote_stylesheets: bool = True,
        cache: StylesheetCache | None = None,
        extra_css: str | None = None,
        preallocate_node_capacity: int | None = 32,
        remove_inlined_selectors: bool = False,
        css_to_attributes: bool = False,
        apply_width_attributes: bool = False,
        apply_height_attributes: bool = False,
        resolve_css_variables: bool = False,
        media_type: str | None = None,
        keep_classes: bool = True,
        remove_unused_at_rules: bool = False,
        keep_ids: bool = True,
        keep_important: bool = True,
        rewrite_urls_against: str | None = None,
        template_syntax: list[str] | None = None,
        template_delimiters: list[tuple[str, str]] | None = None,
    ) -> None: ...
    def inline(self, html: str) -> str: ...
    def inline_fragment(self, html: str, css: str) -> str: ...
    async def inline_async(self, html: str) -> str: ...
    async def inline_fragment_async(self, html: str, css: str) -> str: ...
    def inline_many(self, htmls: Iterable[str]) -> list[str]: ...
    def inline_many_fragments(self, htmls: Iterable[str], css: str) -> list[str]: ...

def inline(
    html: str,
    *,
    inline_style_tags: bool = True,
    keep_style_tags: bool = False,
    keep_link_tags: bool = False,
    keep_at_rules: bool = False,
    minify_css: bool = False,
    base_url: str | None = None,
    load_remote_stylesheets: bool = True,
    extra_css: str | None = None,
    preallocate_node_capacity: int | None = 32,
    remove_inlined_selectors: bool = False,
    css_to_attributes: bool = False,
    apply_width_attributes: bool = False,
    apply_height_attributes: bool = False,
    resolve_css_variables: bool = False,
    media_type: str | None = None,
    keep_classes: bool = True,
    remove_unused_at_rules: bool = False,
    keep_ids: bool = True,
    keep_important: bool = True,
    rewrite_urls_against: str | None = None,
    template_syntax: list[str] | None = None,
    template_delimiters: list[tuple[str, str]] | None = None,
) -> str: ...
def inline_fragment(
    html: str,
    css: str,
    *,
    inline_style_tags: bool = True,
    keep_style_tags: bool = False,
    keep_link_tags: bool = False,
    keep_at_rules: bool = False,
    minify_css: bool = False,
    base_url: str | None = None,
    load_remote_stylesheets: bool = True,
    extra_css: str | None = None,
    preallocate_node_capacity: int | None = 32,
    remove_inlined_selectors: bool = False,
    css_to_attributes: bool = False,
    apply_width_attributes: bool = False,
    apply_height_attributes: bool = False,
    resolve_css_variables: bool = False,
    media_type: str | None = None,
    keep_classes: bool = True,
    remove_unused_at_rules: bool = False,
    keep_ids: bool = True,
    keep_important: bool = True,
    rewrite_urls_against: str | None = None,
    template_syntax: list[str] | None = None,
    template_delimiters: list[tuple[str, str]] | None = None,
) -> str: ...
def inline_many(
    htmls: Iterable[str],
    *,
    inline_style_tags: bool = True,
    keep_style_tags: bool = False,
    keep_link_tags: bool = False,
    keep_at_rules: bool = False,
    minify_css: bool = False,
    base_url: str | None = None,
    load_remote_stylesheets: bool = True,
    extra_css: str | None = None,
    preallocate_node_capacity: int | None = 32,
    remove_inlined_selectors: bool = False,
    css_to_attributes: bool = False,
    apply_width_attributes: bool = False,
    apply_height_attributes: bool = False,
    resolve_css_variables: bool = False,
    media_type: str | None = None,
    keep_classes: bool = True,
    remove_unused_at_rules: bool = False,
    keep_ids: bool = True,
    keep_important: bool = True,
    rewrite_urls_against: str | None = None,
    template_syntax: list[str] | None = None,
    template_delimiters: list[tuple[str, str]] | None = None,
) -> list[str]: ...
def inline_many_fragments(
    htmls: Iterable[str],
    css: str,
    *,
    inline_style_tags: bool = True,
    keep_style_tags: bool = False,
    keep_link_tags: bool = False,
    keep_at_rules: bool = False,
    minify_css: bool = False,
    base_url: str | None = None,
    load_remote_stylesheets: bool = True,
    extra_css: str | None = None,
    preallocate_node_capacity: int | None = 32,
    remove_inlined_selectors: bool = False,
    css_to_attributes: bool = False,
    apply_width_attributes: bool = False,
    apply_height_attributes: bool = False,
    resolve_css_variables: bool = False,
    media_type: str | None = None,
    keep_classes: bool = True,
    remove_unused_at_rules: bool = False,
    keep_ids: bool = True,
    keep_important: bool = True,
    rewrite_urls_against: str | None = None,
    template_syntax: list[str] | None = None,
    template_delimiters: list[tuple[str, str]] | None = None,
) -> list[str]: ...

class InlineError(ValueError): ...
class MissingStylesheetError(InlineError): ...
class IoError(InlineError): ...
class NetworkError(InlineError): ...
class UnsupportedFragmentOptionError(InlineError): ...
class InvalidUrlError(InlineError): ...
