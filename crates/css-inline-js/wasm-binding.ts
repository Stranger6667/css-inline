import init, {
  CssInliner,
  InitInput,
  InlineOptions,
  inline as __inline,
  inlineAsync as __inlineAsync,
  inlineFragment as __inlineFragment,
  inlineFragmentAsync as __inlineFragmentAsync,
  inlineMany as __inlineMany,
  inlineManyFragments as __inlineManyFragments,
  version as __version,
} from "./wasm/dist";

export { CssInliner };

let initialized = false;

/**
 * Initialize Wasm module
 * @param module_or_path WebAssembly Module or .wasm url
 *
 */
export const initWasm = async (
  module_or_path: Promise<InitInput> | InitInput,
): Promise<void> => {
  if (initialized) {
    throw new Error(
      "Already initialized. The `initWasm()` function can be used only once.",
    );
  }
  await init({ module_or_path: await module_or_path });
  initialized = true;
};

export function inline(html: string, options?: InlineOptions): string {
  return __inline(html, options);
}

export function inlineFragment(
  html: string,
  css: string,
  options?: InlineOptions,
): string {
  return __inlineFragment(html, css, options);
}

export function inlineAsync(
  html: string,
  options?: InlineOptions,
): Promise<string> {
  return __inlineAsync(html, options);
}

export function inlineFragmentAsync(
  html: string,
  css: string,
  options?: InlineOptions,
): Promise<string> {
  return __inlineFragmentAsync(html, css, options);
}

export function inlineMany(htmls: string[], options?: InlineOptions): string[] {
  return __inlineMany(htmls, options);
}

export function inlineManyFragments(
  htmls: string[],
  css: string,
  options?: InlineOptions,
): string[] {
  return __inlineManyFragments(htmls, css, options);
}
/** Value of `code` on errors thrown when inlining fails. */
export type ErrorCode =
  | "MissingStylesheet"
  | "Io"
  | "Network"
  | "UnsupportedFragmentOption"
  | "ConflictingOptions"
  | "InvalidUrl";

export function version(): string {
  return __version();
}
