/** Klavye kısayolları: eylem -> varsayılan tuş. Kullanıcı ayarları bunları ezer. */
export const DEFAULT_KEYS = {
  next: "j",
  prev: "k",
  nextUnread: "n",
  toggleRead: "m",
  star: "s",
  openLink: "v",
  fullText: "f",
  label: "l",
  copyLink: "c",
  readAll: "Shift+A",
  refresh: "r",
  search: "/",
  addFeed: "a",
  unreadOnly: "u",
  play: "p",
  layoutPanels: "1",
  layoutCards: "2",
  layoutFocus: "3",
  settings: ",",
  help: "?",
} as const;

export type Action = keyof typeof DEFAULT_KEYS;

/** Olayı "Shift+A", "Mod+K", "?" gibi yazar. Mod: macOS'ta Cmd, diğerlerinde Ctrl. */
export function eventKey(e: Pick<KeyboardEvent, "key" | "shiftKey" | "ctrlKey" | "metaKey" | "altKey">): string | null {
  if (["Shift", "Control", "Alt", "Meta", "Dead", "Process", "Unidentified"].includes(e.key)) return null;
  const letter = e.key.length === 1 && e.key.toLocaleLowerCase() !== e.key.toLocaleUpperCase();
  const parts: string[] = [];
  if (e.ctrlKey || e.metaKey) parts.push("Mod");
  if (e.altKey) parts.push("Alt");
  // "?" gibi işaretlerde Shift zaten karakterin parçasıdır.
  if (e.shiftKey && (letter || e.key.length > 1)) parts.push("Shift");
  const key = e.key === " " ? "Space" : letter ? (e.shiftKey ? e.key.toLocaleUpperCase("en") : e.key.toLocaleLowerCase("en")) : e.key;
  parts.push(key);
  return parts.join("+");
}

export function keyMap(custom: Record<string, string>): Map<string, Action> {
  const m = new Map<string, Action>();
  for (const [action, def] of Object.entries(DEFAULT_KEYS) as [Action, string][]) {
    const k = custom[action] ?? def;
    if (k) m.set(k, action);
  }
  return m;
}

/** Aynı tuşa bağlı başka eylemi bulur. */
export function conflict(custom: Record<string, string>, action: Action, key: string): Action | null {
  for (const [a, def] of Object.entries(DEFAULT_KEYS) as [Action, string][]) {
    if (a !== action && (custom[a] ?? def) === key) return a;
  }
  return null;
}

export function isTyping(t: EventTarget | null): boolean {
  if (!(t instanceof HTMLElement)) return false;
  return t.isContentEditable || (t instanceof HTMLInputElement && !["checkbox", "radio", "range", "button"].includes(t.type)) || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement;
}

export function showKey(k: string, mac: boolean): string {
  return k.replace("Mod+", mac ? "⌘" : "Ctrl+").replace("Shift+", mac ? "⇧" : "Shift+").replace("Alt+", mac ? "⌥" : "Alt+");
}
