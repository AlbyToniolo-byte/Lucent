// Search bar quick commands: « timer 10m », « ricorda 18:00 chiamare Marco », « > ipconfig ».
// Pure parsing (self-check: scripts in the PR); the search widget turns the result into a row.

export type QuickCommand =
  | { kind: "timer"; ms: number }
  | { kind: "remind"; at: number; text: string }
  | { kind: "run"; command: string };

const TIMER_WORDS = ["timer", "minuteur", "temporizador", "zeitgeber", "zamanlayıcı"];
const REMIND_WORDS = ["remind", "reminder", "ricorda", "ricordami", "promemoria", "rappel", "rappelle", "recordar", "recuérdame", "erinnere", "erinnerung", "herinner", "lembrar", "lembra", "hatırlat"];
const MAX_MS = 7 * 24 * 3600_000;

/** « 10 », « 10m », « 90s », « 1h30 », « 1h 30m », « 1:30 » (h:mm) -> ms; null if it is not a duration. */
export function parseDuration(text: string): number | null {
  const s = text.trim().toLowerCase().replace(/\s+/g, "");
  if (!s) return null;
  if (/^\d+$/.test(s)) return Number(s) * 60_000; // bare number: minutes
  const colon = /^(\d+):(\d{2})$/.exec(s);
  if (colon) return (Number(colon[1]) * 60 + Number(colon[2])) * 60_000;
  // « 1h30 »: a number after hours without a unit is minutes.
  const m = /^(?:(\d+)h)?(?:(\d+)(?:min|m))?(?:(\d+)s)?$/.exec(/^\d+h\d+$/.test(s) ? `${s}m` : s);
  if (!m || (!m[1] && !m[2] && !m[3])) return null;
  return (Number(m[1] ?? 0) * 3600 + Number(m[2] ?? 0) * 60 + Number(m[3] ?? 0)) * 1000;
}

/** « 18:00 », « 18.30 », « 9 » (o'clock) -> next such time after `now`; or a duration (« 20m ») from now. */
function parseWhen(token: string, now: Date): number | null {
  const clock = /^(\d{1,2})(?:[:.](\d{2}))?$/.exec(token);
  if (clock && token.length <= 5 && (token.includes(":") || token.includes(".") || Number(clock[1]) <= 23)) {
    const h = Number(clock[1]);
    const min = Number(clock[2] ?? 0);
    if (h > 23 || min > 59) return null;
    const at = new Date(now);
    at.setHours(h, min, 0, 0);
    if (at.getTime() <= now.getTime()) at.setDate(at.getDate() + 1);
    return at.getTime();
  }
  const d = /[hms]/i.test(token) ? parseDuration(token) : null;
  return d ? now.getTime() + d : null;
}

export function parseQuickCommand(query: string, now = new Date()): QuickCommand | null {
  const q = query.trim();
  if (q.startsWith(">")) {
    const command = q.slice(1).trim();
    return command ? { kind: "run", command } : null;
  }
  const [first, ...rest] = q.split(/\s+/);
  const word = (first ?? "").toLowerCase();
  if (TIMER_WORDS.includes(word)) {
    const ms = parseDuration(rest.join(" "));
    return ms && ms <= MAX_MS ? { kind: "timer", ms } : null;
  }
  if (REMIND_WORDS.includes(word) && rest.length >= 2) {
    const at = parseWhen(rest[0], now);
    const text = rest.slice(1).join(" ").trim();
    return at && text && at - now.getTime() <= MAX_MS ? { kind: "remind", at, text } : null;
  }
  return null;
}

/** « 1 h 30 min » style label for a duration. */
export function formatDuration(ms: number): string {
  const total = Math.round(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h ? `${h} h` : "", m ? `${m} min` : "", s ? `${s} s` : ""].filter(Boolean).join(" ") || "0 s";
}
