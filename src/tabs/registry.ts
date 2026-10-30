// The tabs, in display order. Adding a tab is one entry here plus its strings in the locales.
// Icons are pixelarticons (MIT, 24×24), inlined at build time and drawn in currentColor.
import arrowsHorizontal from "pixelarticons/svg/arrows-horizontal.svg?raw";
import bookOpen from "pixelarticons/svg/book-open.svg?raw";
import home from "pixelarticons/svg/home.svg?raw";
import keyboard from "pixelarticons/svg/keyboard.svg?raw";
import sliders from "pixelarticons/svg/sliders.svg?raw";
import type { Component } from "svelte";
import General from "./General.svelte";
import Home from "./Home.svelte";
import Keyboard from "./Keyboard.svelte";
import Placeholder from "./Placeholder.svelte";
import Words from "./Words.svelte";

export interface TabDefinition {
  id: string;
  labelKey: string;
  icon: string;
  component: Component;
}

export const tabs: TabDefinition[] = [
  { id: "home", labelKey: "tabs.home", icon: home, component: Home },
  { id: "keyboard", labelKey: "tabs.keyboard", icon: keyboard, component: Keyboard },
  { id: "convert", labelKey: "tabs.convert", icon: arrowsHorizontal, component: Placeholder },
  { id: "words", labelKey: "tabs.words", icon: bookOpen, component: Words },
  { id: "general", labelKey: "tabs.general", icon: sliders, component: General },
];
