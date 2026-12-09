// Devices on the desk: « Mouse Battery » (a wireless mouse's battery: Razer, Logitech, standard HID or Bluetooth, see
// win32/mouse_battery.rs) and « Ruban Tapo » (a Tapo L900 LED strip on the local network, see
// providers/tapo_strip.rs). Both replace the MouseBattery / TapoStrip tray tools.

import { BatteryCharging, Lightbulb, LightbulbOff, Mouse, Power } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Popover, WidgetCard } from "../components/ui";
import { getHub } from "../engine/DataHub";
import { useI18n, type TranslationKey } from "../i18n";
import { formatPercent } from "../lib/format";
import { errorMessage, ipc, subscribe } from "../lib/ipc";
import { usePreview } from "../lib/hooks";
import type { MouseBattery, StripAction, StripState, WidgetProps } from "../types/lucent";

// ---------------------------------------------------------------- Mouse battery

const MOUSE_EVERY_MS = 60_000;
const SAMPLE_MOUSE: MouseBattery = { name: "Razer DeathAdder V3 Pro", percent: 76, charging: false };

/** The tray tool's colours: charging, > 50 %, > 20 %, else low. */
function batteryColor(b: MouseBattery): string {
  if (b.charging) return "rgb(96, 205, 255)";
  if (b.percent > 50) return "rgb(108, 203, 95)";
  if (b.percent > 20) return "rgb(252, 225, 0)";
  return "rgb(255, 99, 71)";
}

export function MouseBatteryWidget({ span, preview: previewProp }: WidgetProps) {
  const { t } = useI18n();
  const preview = usePreview() || Boolean(previewProp);
  // undefined = first read pending, null = no wireless mouse answered.
  const [battery, setBattery] = useState<MouseBattery | null | undefined>(preview ? SAMPLE_MOUSE : undefined);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    if (preview || getHub().fullscreen) return;
    setBusy(true);
    ipc
      .mouseBattery()
      // An idle mouse sleeps and stops answering: keep the last reading until it wakes.
      .then((b) => setBattery((prev) => b ?? prev ?? null))
      .catch(() => setBattery((prev) => prev ?? null))
      .finally(() => setBusy(false));
  }, [preview]);

  useEffect(() => {
    load();
    const timer = window.setInterval(load, MOUSE_EVERY_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  const Icon = battery?.charging ? BatteryCharging : Mouse;
  const color = battery ? batteryColor(battery) : "var(--lb-muted)";
  const status = battery === undefined ? t("common.loading") : battery === null ? t("mouse.noAnswer") : battery.charging ? t("mouse.charging") : battery.name;

  return (
    <WidgetCard span={span} title={battery ? `${battery.name} · ${formatPercent(battery.percent)}` : t("widget.razer-mouse.name")} onClick={() => !busy && load()} fit="value">
      <div className={`flex min-w-0 items-center gap-2 ${span === "1x1" ? "" : "w-full"}`}>
        {span !== "1x1" && <Icon size={16} className="shrink-0" style={{ color }} />}
        <div className="min-w-0 leading-tight">
          <div className="truncate font-semibold tabular-nums" style={{ color }}>
            {battery ? formatPercent(battery.percent) : "—"}
          </div>
          {/* 1x1 is just the percentage; name and state stay in the tooltip. */}
          {span !== "1x1" && (
            <div className="truncate lb-muted" style={{ fontSize: "var(--lb-small)" }}>
              {status}
            </div>
          )}
        </div>
      </div>
    </WidgetCard>
  );
}

// ---------------------------------------------------------------- Tapo LED strip

const SAMPLE_STRIP: StripState = { name: "Strip LED", on: true, brightness: 60, hue: 230, saturation: 100, kelvin: 0 };

/** The TapoStrip panel's presets: 8 colours, warm white, cool white. */
const PRESETS: Array<{ key: TranslationKey; css: string; action: StripAction }> = [
  { key: "strip.preset.red", css: "#ff3b30", action: { kind: "color", hue: 0, saturation: 100 } },
  { key: "strip.preset.orange", css: "#ff9500", action: { kind: "color", hue: 30, saturation: 100 } },
  { key: "strip.preset.yellow", css: "#ffd60a", action: { kind: "color", hue: 55, saturation: 100 } },
  { key: "strip.preset.green", css: "#34c759", action: { kind: "color", hue: 120, saturation: 100 } },
  { key: "strip.preset.cyan", css: "#32d4f0", action: { kind: "color", hue: 185, saturation: 100 } },
  { key: "strip.preset.blue", css: "#0a64ff", action: { kind: "color", hue: 230, saturation: 100 } },
  { key: "strip.preset.purple", css: "#a050ff", action: { kind: "color", hue: 275, saturation: 100 } },
  { key: "strip.preset.pink", css: "#ff4fa0", action: { kind: "color", hue: 325, saturation: 90 } },
  { key: "strip.preset.warmWhite", css: "#ffc98a", action: { kind: "white", kelvin: 2700 } },
  { key: "strip.preset.coolWhite", css: "#eef4ff", action: { kind: "white", kelvin: 6500 } },
];

/** What the strip shows: white from warm (2500 K) to cool (6500 K), else the hue/saturation. */
function stripColor(s: StripState): string {
  if (!s.on) return "#5a5a5a";
  if (s.kelvin) {
    const k = Math.min(1, Math.max(0, (s.kelvin - 2500) / 4000));
    const mix = (a: number, b: number) => Math.round(a + (b - a) * k);
    return `rgb(${mix(255, 238)}, ${mix(194, 244)}, ${mix(122, 255)})`;
  }
  return `hsl(${s.hue} ${s.saturation}% 60%)`; // a touch lighter than the LEDs: readable on dark glass
}

/** Optimistic state; strip writes coalesced per kind (one in flight, newest value next). */
function useStrip(preview: boolean) {
  const [state, setState] = useState<StripState | null>(preview ? SAMPLE_STRIP : null);
  const [error, setError] = useState<string | null>(null);
  const queue = useRef(new Map<string, { busy: boolean; next: StripAction | null }>());

  const settle = useCallback((p: Promise<StripState>) => {
    p.then((s) => {
      // Ignore the answer while another write is queued: it would undo a newer drag position.
      if ([...queue.current.values()].every((q) => !q.busy && !q.next)) setState(s);
      setError(null);
    }).catch((e) => setError(errorMessage(e)));
  }, []);

  const refresh = useCallback(() => {
    if (!preview) settle(ipc.tapoStrip());
  }, [preview, settle]);

  const send = useCallback(
    (action: StripAction) => {
      setState((s) => (s ? applyLocally(s, action) : s));
      if (preview) return;
      const key = action.kind === "white" ? "color" : action.kind;
      const q = queue.current.get(key) ?? { busy: false, next: null };
      queue.current.set(key, q);
      if (q.busy) {
        q.next = action;
        return;
      }
      const run = (a: StripAction) => {
        q.busy = true;
        const p = ipc.tapoStrip(a).finally(() => {
          q.busy = false;
          if (q.next) {
            const n = q.next;
            q.next = null;
            run(n);
          }
        });
        settle(p);
      };
      run(action);
    },
    [preview, settle],
  );
  return { state, error, refresh, send };
}

function applyLocally(s: StripState, a: StripAction): StripState {
  switch (a.kind) {
    case "power":
      return { ...s, on: a.on };
    case "brightness":
      return { ...s, on: true, brightness: a.value };
    case "color":
      return { ...s, on: true, hue: a.hue, saturation: a.saturation, kelvin: 0 };
    case "white":
      return { ...s, on: true, kelvin: a.kelvin };
  }
}

export function TapoStripWidget({ span, preview: previewProp }: WidgetProps) {
  const { t } = useI18n();
  const preview = usePreview() || Boolean(previewProp);
  const { state, error, refresh, send } = useStrip(preview);
  const [open, setOpen] = useState(false);
  const card = useRef<HTMLDivElement | null>(null);
  const unconfigured = error === "unconfigured";

  useEffect(() => {
    refresh();
    // The strip also changes from the Tapo app, Alexa or a hotkey: re-read now and then.
    const timer = window.setInterval(() => !getHub().fullscreen && refresh(), 60_000);
    return () => window.clearInterval(timer);
  }, [refresh]);
  useEffect(() => {
    if (open) refresh();
  }, [open, refresh]);
  // Account or IP just saved in Settings: re-read now, not at the next minute.
  useEffect(() => (preview ? undefined : subscribe("secrets:changed", refresh)), [preview, refresh]);

  const onTile = () => {
    if (preview) return;
    if (unconfigured) void ipc.openWindow("settings", "accounts");
    else setOpen((o) => !o);
  };
  const color = state ? stripColor(state) : "var(--lb-muted)";
  const Icon = state?.on ? Lightbulb : LightbulbOff;
  const subtitle = unconfigured ? t("common.setup") : error ? t("strip.unreachable") : !state ? t("common.loading") : state.on ? formatPercent(state.brightness) : t("strip.off");

  return (
    <>
      <WidgetCard span={span} cardRef={card} title={error && !unconfigured ? error : state?.name ?? t("widget.tapo-strip.name")} onClick={onTile}>
        <div className="flex w-full min-w-0 items-center gap-2">
          <Icon size={18} className="shrink-0" style={{ color: state?.on ? color : "var(--lb-muted)" }} />
          <div className="min-w-0 flex-1 leading-tight">
            <div className="truncate font-semibold" style={{ fontSize: span === "1x1" ? "var(--lb-small)" : undefined }}>
              {state?.name ?? t("widget.tapo-strip.name")}
            </div>
            <div className="truncate tabular-nums lb-muted" style={{ fontSize: "var(--lb-small)", color: error && !unconfigured ? "var(--lb-red)" : undefined }}>
              {subtitle}
            </div>
          </div>
          {span !== "1x1" && state && (
            <button
              type="button"
              className="lb-icon-btn h-7 w-7 shrink-0"
              aria-label={state.on ? t("strip.turnOff") : t("strip.turnOn")}
              onClick={(e) => {
                e.stopPropagation();
                send({ kind: "power", on: !state.on });
              }}
            >
              <Power size={14} style={{ color: state.on ? color : undefined }} />
            </button>
          )}
        </div>
      </WidgetCard>
      <Popover anchor={card} open={open && !preview && !unconfigured} onClose={() => setOpen(false)} width={300}>
        <div className="flex flex-col gap-3">
          <div className="flex items-center gap-2">
            <span className="h-3 w-3 shrink-0 rounded-full" style={{ background: color, boxShadow: state?.on ? `0 0 10px ${color}` : undefined }} />
            <span className="min-w-0 flex-1 truncate font-semibold">{state?.name ?? t("widget.tapo-strip.name")}</span>
            <button
              type="button"
              className="lb-icon-btn h-8 w-8 shrink-0"
              disabled={!state}
              aria-label={state?.on ? t("strip.turnOff") : t("strip.turnOn")}
              onClick={() => state && send({ kind: "power", on: !state.on })}
            >
              <Power size={16} style={{ color: state?.on ? color : undefined }} />
            </button>
          </div>
          <div className="grid grid-cols-5 gap-2">
            {PRESETS.map((p) => {
              const a = p.action;
              const active =
                !!state && (a.kind === "white" ? state.kelvin === a.kelvin : a.kind === "color" && state.kelvin === 0 && state.hue === a.hue && state.saturation === a.saturation);
              return (
                <button
                  key={p.key}
                  type="button"
                  className="h-8 rounded-[8px] border-none"
                  title={t(p.key)}
                  aria-label={t(p.key)}
                  aria-pressed={active}
                  onClick={() => send(a)}
                  style={{ background: p.css, outline: active ? "2px solid var(--lb-text)" : "none", outlineOffset: 2 }}
                />
              );
            })}
          </div>
          <label className="flex flex-col gap-1" style={{ fontSize: "var(--lb-small)" }}>
            <span>{t("strip.hue")}</span>
            <input
              type="range"
              min={0}
              max={360}
              value={state?.kelvin ? 0 : (state?.hue ?? 0)}
              disabled={!state}
              aria-label={t("strip.hue")}
              onChange={(e) => send({ kind: "color", hue: Number(e.target.value), saturation: 100 })}
              className="lb-hue"
            />
          </label>
          <label className="flex flex-col gap-1" style={{ fontSize: "var(--lb-small)" }}>
            <span className="flex justify-between">
              <span>{t("strip.brightness")}</span>
              <span className="tabular-nums lb-muted">{state ? formatPercent(state.brightness) : "—"}</span>
            </span>
            <input
              type="range"
              min={1}
              max={100}
              value={state?.brightness ?? 50}
              disabled={!state}
              aria-label={t("strip.brightness")}
              onChange={(e) => send({ kind: "brightness", value: Number(e.target.value) })}
              style={{ accentColor: state?.on ? color : undefined }}
            />
          </label>
          {error && (
            <div className="truncate" style={{ fontSize: "var(--lb-small)", color: "var(--lb-red)" }} title={error}>
              {t("strip.unreachable")}
            </div>
          )}
        </div>
      </Popover>
    </>
  );
}
