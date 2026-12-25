/** The browser and the system that a `User-Agent` header names. */

/**
 * The token of each browser, before those whose tokens it holds too, as Edge
 * holds Chrome's and Chrome Safari's: MDN, "User-Agent header" and "Browser
 * detection using the user agent string", and the source of Firefox for iOS.
 */
const BROWSERS: readonly (readonly [RegExp, string])[] = [
  [/Edg(?:A|iOS)?\//, "Edge"],
  [/OP[RT]\//, "Opera"],
  [/(?:Firefox|FxiOS)\//, "Firefox"],
  [/(?:Chrome|CriOS)\//, "Chrome"],
  [/Version\/.*Safari\//, "Safari"],
];

/** The token of each system, Android before Linux, which it names too. */
const SYSTEMS: readonly (readonly [RegExp, string])[] = [
  [/Windows NT/, "Windows"],
  [/Android/, "Android"],
  [/iPhone/, "iPhone"],
  [/iPad/, "iPad"],
  [/Macintosh/, "macOS"],
  [/CrOS/, "ChromeOS"],
  [/Linux/, "Linux"],
];

/** What `tokens` name in `header`, if anything. */
function named(
  header: string,
  tokens: readonly (readonly [RegExp, string])[],
): string | undefined {
  return tokens.find(([token]) => token.test(header))?.[1];
}

/** The browser and the system of `header`, as far as it names them. */
export function browserOf(header: string | null): {
  readonly browser: string | undefined;
  readonly system: string | undefined;
} {
  return {
    browser: named(header ?? "", BROWSERS),
    system: named(header ?? "", SYSTEMS),
  };
}
