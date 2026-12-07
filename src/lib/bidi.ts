/**
 * Text in its own direction, whatever surrounds it (S50): `Arabic (101)` or an English error in an
 * Arabic sentence keeps its brackets and full stop where they belong, and an Arabic word in an
 * English one keeps its place. The marks (first strong isolate, pop directional isolate) aren't
 * shown or read aloud.
 */
export const isolate = (text: string): string => `⁨${text}⁩`;
