/**
 * The tab to move to after a key press in the tab strip, or null for other keys. Arrow keys
 * follow the reading direction, so in Arabic the right arrow moves to the previous tab.
 */
export function nextTabIndex(
  current: number,
  key: string,
  count: number,
  rtl: boolean,
): number | null {
  const step = (delta: number) => (current + delta + count) % count;
  switch (key) {
    case "Home":
      return 0;
    case "End":
      return count - 1;
    case "ArrowRight":
      return step(rtl ? -1 : 1);
    case "ArrowLeft":
      return step(rtl ? 1 : -1);
    default:
      return null;
  }
}
