// Unicode isolates: text in its own direction, whatever surrounds it, as <bdi> does in markup.
// The marks aren't shown or read aloud. Written as code points, so no invisible character sits in
// the source.
const FIRST_STRONG_ISOLATE = String.fromCodePoint(0x2068);
const LEFT_TO_RIGHT_ISOLATE = String.fromCodePoint(0x2066);
const POP_DIRECTIONAL_ISOLATE = String.fromCodePoint(0x2069);

/**
 * Text in the direction of its first letter (S50): `Arabic (101)` or an English error in an Arabic
 * sentence keeps its brackets and full stop where they belong, and an Arabic word in an English one
 * keeps its place.
 */
export const isolate = (text: string): string =>
  FIRST_STRONG_ISOLATE + text + POP_DIRECTIONAL_ISOLATE;

/** Text kept left to right, as keys are: "Ctrl+Alt+مسافة" in key order inside an Arabic sentence. */
export const isolateLtr = (text: string): string =>
  LEFT_TO_RIGHT_ISOLATE + text + POP_DIRECTIONAL_ISOLATE;
