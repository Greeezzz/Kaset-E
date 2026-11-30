export interface KeyboardShortcut {
  readonly keys: readonly string[];
  readonly label: string;
  readonly note: string;
}

/** Hotkey desktop dari DESIGN.md §8, dipakai Act III dan HUD di simulator. */
export const KEYBOARD_SHORTCUTS: readonly KeyboardShortcut[] = [
  { keys: ["SPACE"], label: "TRANSPORT", note: "Play or pause the current track" },
  { keys: ["←", "→"], label: "SEEK", note: "Jump five seconds in either direction" },
  { keys: ["CTRL", "K"], label: "SEARCH", note: "Focus the instant search field" },
  { keys: ["CTRL", "Q"], label: "QUEUE", note: "Toggle the right queue panel" },
  { keys: ["CTRL", "F"], label: "LIRIK", note: "Open the lyrics view" },
  { keys: ["ESC"], label: "EXIT", note: "Close fullscreen and overlay states" },
];
