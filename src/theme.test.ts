import { describe, expect, it } from "vitest";
import appCss from "./app.css?raw";
import css from "./theme.css?raw";

type Tokens = Record<string, string>;

/** The custom properties declared in the first block that `selector` opens. */
function tokens(selector: string): Tokens {
  const start = css.indexOf(`${selector} {`);
  expect(start, selector).toBeGreaterThanOrEqual(0);
  const body = css.slice(start + selector.length + 2, css.indexOf("}", start));
  const found: Tokens = {};
  for (const [, name = "", value = ""] of body.matchAll(/--([\w-]+):\s*([^;]+);/g)) {
    found[name] = value.trim();
  }
  return found;
}

/** WCAG 2 relative luminance of a #rgb or #rrggbb color. */
function luminance(hex: string): number {
  const digits = hex.slice(1);
  const full = digits.length === 3 ? [...digits].map((digit) => digit + digit).join("") : digits;
  const linear = (at: number) => {
    const channel = parseInt(full.slice(at, at + 2), 16) / 255;
    return channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(0) + 0.7152 * linear(2) + 0.0722 * linear(4);
}

/** The WCAG contrast ratio of two of a theme's tokens. */
function contrast(theme: Tokens, one: string, other: string): number {
  const color = (token: string) => {
    const value = theme[token];
    expect(value, token).toMatch(/^#[0-9a-f]{3}([0-9a-f]{3})?$/i);
    return luminance(value ?? "");
  };
  const [first, second] = [color(one), color(other)];
  return (Math.max(first, second) + 0.05) / (Math.min(first, second) + 0.05);
}

/** The light theme, and the dark one as the cascade gives it: light's tokens with dark's on top. */
function themes(): [string, Tokens][] {
  const light = tokens(":root");
  return [
    ["light", light],
    ["dark", { ...light, ...tokens(':root[data-theme="dark"]') }],
  ];
}

describe("theme contrast (S53)", () => {
  it("s53_the_dark_theme_is_the_same_from_the_setting_and_from_windows", () => {
    // Theme → Dark, and Theme → System with Windows dark: the same colors, so one check covers
    // both.
    expect(tokens(':root:not([data-theme="light"])')).toEqual(tokens(':root[data-theme="dark"]'));
  });

  for (const name of ["light", "dark"]) {
    // Read inside each test, so a missing block fails a named test rather than the whole file.
    const theme = () => new Map(themes()).get(name) ?? {};
    it(`s53_text_reads_at_4_5_to_1_in_${name}`, () => {
      // text-muted covers descriptions and the hint in an empty box (::placeholder) too.
      const pairs: [string, string][] = [
        ...["text", "text-muted", "accent-text"].flatMap((text) =>
          ["bg", "surface", "surface-hover", "notice-bg"].map((ground): [string, string] => [
            text,
            ground,
          ]),
        ),
        ["on-accent", "accent"],
        ["on-accent", "accent-hover"],
      ];
      for (const [text, ground] of pairs) {
        const ratio = contrast(theme(), text, ground);
        expect(ratio, `${text} on ${ground}: ${ratio.toFixed(2)}`).toBeGreaterThanOrEqual(4.5);
      }
    });

    it(`s53_controls_and_the_focus_ring_stand_out_at_3_to_1_in_${name}`, () => {
      // A control's edge, the focus ring, a switch's outline and knob (text-muted), and the
      // chosen tab's line and an accent button's edge (accent-text), against what's around them,
      // a notice's Dismiss button on the notice included.
      for (const mark of ["control-border", "focus", "text-muted", "accent-text"]) {
        for (const ground of ["bg", "surface", "surface-hover", "notice-bg"]) {
          const ratio = contrast(theme(), mark, ground);
          expect(ratio, `${mark} on ${ground}: ${ratio.toFixed(2)}`).toBeGreaterThanOrEqual(3);
        }
      }
    });
  }
});

describe("the hint in an empty box (S53, S54)", () => {
  // The rule outside any media query, and the one a contrast theme adds.
  const hint = /^::placeholder \{\s*color: ([^;]+);/m;
  const contrastHint =
    /^@media \(forced-colors: active\) \{\s*::placeholder \{\s*color: ([^;]+);\s*\}\s*\}/m;

  it("s53_a_hint_takes_the_muted_text_color_in_light_and_dark", () => {
    // text-muted is the color the 4.5:1 check above holds to.
    expect(appCss.match(hint)?.[1]).toBe("var(--text-muted)");
  });

  it("s54_a_hint_takes_the_themes_grey_text_in_a_contrast_theme", () => {
    // There text-muted is CanvasText, the color of typed text; GrayText is how Windows shows a
    // hint. The contrast rule comes later, so it wins over the one above.
    const found = contrastHint.exec(appCss);
    expect(found?.[1]).toBe("GrayText");
    expect(found?.index).toBeGreaterThan(appCss.search(hint));
  });
});

describe("the window's background (S54)", () => {
  it("s54_an_ordinary_full_window_box_paints_the_background", () => {
    // Body's background alone was left stale when Windows left a contrast theme. This pins the
    // workaround; whether it repaints is checked by hand (S54 in the checklist).
    expect(appCss).toMatch(/^#app \{\s*background: var\(--bg\);/m);
  });
});
