# 1. Tauri 2 with a Rust core and a Svelte UI

- Status: accepted
- Date: 2026-10-29

## Context

Miftah runs in the background all day on every colleague's PC. The requirements that drive the
stack are a tiny idle footprint (NFR-1), instant response (NFR-2), a minimal Windows 11-style
interface in English and Arabic with full right-to-left mirroring (FR-10), dark and high-contrast
themes (FR-11), and modern delivery with signed auto-updates (FR-12). Python with PyInstaller was
the first choice; it starts slowly, extracts to a temp folder on every launch and makes a native
Windows 11 look hard.

Options considered: Python + PySide6, C# .NET + WinUI 3, and Tauri 2.

## Decision

Use **Tauri 2**: a Rust process for the always-on work (hotkey, selection, typing, keyboard hook)
and a Svelte 5 + TypeScript UI that is loaded only while the window is open.

## Consequences

- The background process is native Rust; WebView2 runs only while the window is open, which keeps
  idle memory low.
- Right-to-left, dark mode and Windows contrast themes come from standard CSS (`dir="rtl"`,
  logical properties, `prefers-color-scheme`, `forced-colors`).
- Tauri provides the per-user NSIS installer, tray, single-instance and a signed updater.
- Two languages to maintain (Rust and TypeScript). The split is clean: logic in Rust, presentation
  in Svelte.
- WebView2 keeps its own small profile folder while the app is installed; this can't be avoided.
