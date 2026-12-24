import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Theme } from "./theme";

type Appearance = "light" | "dark";

/**
 * The title bar is overlaid on the web content, so the native window buttons and panels
 * must follow the app theme instead of the system appearance.
 */
export async function syncWindowTheme(
  theme: Theme,
  available: () => boolean = isTauri,
  apply: (appearance: Appearance) => Promise<void> = (appearance) => getCurrentWindow().setTheme(appearance),
): Promise<void> {
  if (!available()) return;
  try {
    await apply(theme === "monochrome" ? "dark" : "light");
  } catch (error) {
    console.warn("Window appearance sync failed", error);
  }
}
