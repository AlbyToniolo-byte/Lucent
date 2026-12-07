// Unread counts read from window titles, the way web and Electron apps announce them:
// "(3) Discord | #general", "(12) WhatsApp", "Telegram (5)", "• Slack". Browsers are skipped: their
// title is the open tab's, not theirs. Ported from the awizzz/WinGlass fork.

const BROWSERS = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "zen"];

export type Unread = number | "dot" | null;

const norm = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

export function unreadFromTitle(title: string, appName: string): Unread {
  const t = title.trim();
  const lead = /^[([](\d{1,4})\+?[)\]]\s/.exec(t);
  if (lead) return Number(lead[1]);
  // "Telegram (5)": only when what precedes the count is the app's own name, not "report (2).docx".
  const trail = /^(.*\S)\s\((\d{1,4})\)$/.exec(t);
  if (trail && norm(trail[1]) === norm(appName)) return Number(trail[2]);
  if (/^[•●]\s/.test(t)) return "dot";
  return null;
}

export function unreadForApp(titles: string[], appName: string, exePath: string | null): Unread {
  const stem = (exePath ?? "").split(/[\\/]/).pop()?.toLowerCase().replace(/\.exe$/, "") ?? "";
  if (BROWSERS.includes(stem)) return null;
  let best: Unread = null;
  for (const title of titles) {
    const u = unreadFromTitle(title, appName);
    if (typeof u === "number") best = Math.max(typeof best === "number" ? best : 0, u);
    else if (u === "dot" && best === null) best = "dot";
  }
  return best === 0 ? null : best;
}
