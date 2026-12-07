// Pinned taskbar shortcuts + live top-level windows, with running / focused indicator dots.
// Click: launch (not running) · focus / minimize (one window) · window list (several windows).
// Middle-click: open the app if it is not running, close its windows (WM_CLOSE, never a kill) if it is.
// Wheel over a running app: that app's mixer volume (`appVolumeStep` per notch) with a "45 %" chip.
// Hover a running app: live window previews (WindowPreviewCard).
// Drop files from Explorer on an icon: open them with that app (`open_files_with`).
// Right-click: Open / Run as administrator / browser profiles / close windows · Pin to / Unpin from Lucent. Order is stable: pins first (their saved
// order), then unpinned apps in launch order (backend `LAUNCH_ORDER`); focus only moves the indicator.
// Drag a pinned icon along the strip to reorder the pins (`reorder_pins`); a click without a drag stays a click.
// `appsMax` (settings) caps how many icons are shown.

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AppWindow as AppWindowIcon, Clock, FolderOpen, OctagonX, Pin, PinOff, Plus, ShieldCheck, UserRound, VolumeX, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { ContextMenu, type MenuItem } from "../components/ContextMenu";
import { Popover } from "../components/ui";
import { WindowPreviewCard } from "../components/WindowPreviewCard";
import { getHub, useHub } from "../engine/DataHub";
import { useI18n } from "../i18n";
import { canElevate, errorMessage, ipc, subscribe } from "../lib/ipc";
import { unreadForApp } from "../lib/unread";
import { patchSettings, usePreview, useSettings } from "../lib/hooks";
import { START_PINS_MAX } from "../components/SystemMenu";
import { exeKey, orderApps, stepVolume } from "../lib/dockApps";
import type { AppAudio, AppEntry, BrowserProfile, RecentItem, WidgetProps } from "../types/lucent";

/** Successful icons only; misses are retried (the backend may be busy or the file still loading). */
const iconCache = new Map<string, string>();
const inflight = new Map<string, Promise<string | null>>();
/** Mirrors the backend LRU bound so a long session cannot accumulate icon data URLs. */
const ICON_CACHE_LIMIT = 64;

function rememberIcon(key: string, url: string): void {
  iconCache.delete(key);
  iconCache.set(key, url);
  while (iconCache.size > ICON_CACHE_LIMIT) {
    const oldest = iconCache.keys().next().value;
    if (oldest === undefined) break;
    iconCache.delete(oldest);
  }
}

function fetchIcon(key: string): Promise<string | null> {
  let p = inflight.get(key);
  if (!p) {
    p = ipc
      .getAppIcon(key)
      .catch(() => null)
      .then((url) => {
        inflight.delete(key);
        if (url) rememberIcon(key, url);
        return url;
      });
    inflight.set(key, p);
  }
  return p;
}

function useIcon(key: string): string | null {
  const [src, setSrc] = useState<string | null>(() => iconCache.get(key) ?? null);
  useEffect(() => {
    const cached = iconCache.get(key);
    if (cached) {
      setSrc(cached);
      return;
    }
    let alive = true;
    let attempts = 0;
    let timer = 0;
    const attempt = () => {
      attempts += 1;
      void fetchIcon(key).then((url) => {
        if (!alive) return;
        if (url) setSrc(url);
        else if (attempts < 4) timer = window.setTimeout(attempt, 2500 * attempts);
      });
    };
    attempt();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [key]);
  return src;
}

type ScreenRect = [number, number, number, number];
/** A dock element's rect in physical screen px, given the dock window's inner position. */
/** The dock's client origin (physical px) and its real CSS -> physical scale: the client width over
 *  `innerWidth`, never `devicePixelRatio` alone (stale or zoomed on mixed-DPI setups). Bounding rects are
 *  viewport coordinates, so this holds in RTL too. */
async function screenOrigin(): Promise<{ x: number; y: number; scale: number }> {
  const win = getCurrentWindow();
  const [o, s] = await Promise.all([win.innerPosition(), win.innerSize()]);
  return { x: o.x, y: o.y, scale: window.innerWidth > 0 ? s.width / window.innerWidth : devicePixelRatio };
}

function toScreen(r: DOMRect, origin: { x: number; y: number; scale: number }): ScreenRect {
  const d = origin.scale;
  return [origin.x + r.left * d, origin.y + r.top * d, origin.x + r.right * d, origin.y + r.bottom * d].map(Math.round) as ScreenRect;
}

/** Mixer sessions, re-read at most every 2 s while the wheel turns (shared by every icon). */
let audioSessions: { list: AppAudio[]; at: number } = { list: [], at: 0 };


/** First hover waits this long; moving to an adjacent running app while a card is open is instant. */
const PREVIEW_DELAY_MS = 200;
/** Grace period to reach the card from the icon (or slide to a neighbour) before it closes. */
const PREVIEW_GRACE_MS = 250;

function AppButton(props: {
  app: AppEntry;
  onError: (msg: string) => void;
  onHoverStart: (app: AppEntry, el: HTMLElement) => void;
  onHoverEnd: () => void;
  onDismissPreview: () => void;
  onChanged: () => void;
  dropTarget: boolean;
  /** Bumped each time files are dropped on this icon. */
  dropCount: number;
  /** Pinned apps only: start a reorder drag (the strip follows the pointer from here). */
  onDragStart?: (app: AppEntry, e: React.PointerEvent<HTMLButtonElement>) => void;
  /** Offset (px along the strip) while this icon is being dragged. */
  dragOffset?: number;
  /** True right after a drag ended on this icon: its click is swallowed. */
  consumeDragClick: () => boolean;
}) {
  const { app, onError, onHoverStart, onHoverEnd, onDismissPreview, onChanged, dropTarget, dropCount, onDragStart, dragOffset, consumeDragClick } = props;
  const { t } = useI18n();
  const icon = useIcon(app.iconKey);
  const vertical = useHub((s) => s.position === "left" || s.position === "right");
  const [menu, setMenu] = useState(false);
  const [ctx, setCtx] = useState<{ x: number; y: number } | null>(null);
  const [recent, setRecent] = useState<RecentItem[]>([]);
  const [profiles, setProfiles] = useState<BrowserProfile[]>([]);
  const ref = useRef<HTMLButtonElement | null>(null);
  const running = app.windows.length > 0;
  const allMinimized = running && app.windows.every((w) => w.isMinimized);
  const unread = useSettings()?.unreadBadges === false ? null : unreadForApp(app.windows.map((w) => w.title), app.name, app.exePath);
  const attention = app.windows.some((w) => w.attention);

  // macOS dock motion: the icon bounces while its app opens (click or file drop), nothing else.
  const [bouncing, setBouncing] = useState(false);
  const bounceSince = useRef(0);
  const bounce = () => {
    bounceSince.current = Date.now();
    setBouncing(true);
  };
  useEffect(() => {
    if (dropCount > 0) bounce();
  }, [dropCount]);

  const launching = useRef(false);
  /** `newWindow`: « Nouvelle fenêtre » on a running app, which must open one rather than focus the open window. */
  const launch = (newWindow = false) => {
    const target = app.launchPath;
    // One launch in flight per icon: repeated clicks on a slow app no longer stack launch threads.
    if (!target || launching.current) return;
    launching.current = true;
    bounce();
    (newWindow ? ipc.launchNewWindow(target) : ipc.launchApp(target))
      .catch((e) => {
        setBouncing(false);
        onError(errorMessage(e));
      })
      .finally(() => (launching.current = false));
  };
  const imgClass = `lb-dock-img ${dropTarget ? "lb-drop-target" : ""} ${bouncing ? "lb-dock-launch" : ""}`;
  const away = getHub().position === "top" ? 1 : -1;

  /** The icon on screen (physical px): where the genie minimizes to and restores from. */
  const iconRect = async (): Promise<ScreenRect | undefined> => {
    const el = ref.current?.querySelector("[data-mag-icon]");
    const origin = await screenOrigin().catch(() => null);
    return el && origin ? toScreen(el.getBoundingClientRect(), origin) : undefined;
  };
  const activate = (hwnd: number) =>
    void iconRect()
      .then((rect) => ipc.activateWindow(hwnd, getHub().settings?.macosWindowAnimation === false ? undefined : rect))
      .catch((e) => onError(errorMessage(e)));

  // The click minimizes when this window is in front: its genie snapshot starts on the press.
  const press = () => {
    if (app.windows.length === 1 && !app.windows[0].isMinimized && getHub().settings?.macosWindowAnimation !== false) {
      void ipc.geniePrepare(app.windows[0].hwnd).catch(() => undefined);
    }
  };

  // Wheel: this app's own mixer volume. A stopped app keeps the dock's horizontal scroll.
  const [chip, setChip] = useState<number | "none" | null>(null);
  const chipTimer = useRef(0);
  const lastWheel = useRef(0);
  useEffect(() => () => window.clearTimeout(chipTimer.current), []);
  const showChip = (v: number | "none") => {
    setChip(v);
    window.clearTimeout(chipTimer.current);
    chipTimer.current = window.setTimeout(() => setChip(null), 1200);
  };
  const inPreview = usePreview();
  const onWheel = async (e: React.WheelEvent) => {
    if (inPreview || !running || e.deltaY === 0) return;
    e.stopPropagation();
    const now = performance.now();
    if (now - lastWheel.current < 25) return; // one step per notch, not per trackpad sample
    lastWheel.current = now;
    if (Date.now() - audioSessions.at > 2000) audioSessions = { list: await ipc.getAudioSessions().catch(() => []), at: Date.now() };
    const key = app.exePath ? exeKey(app.exePath) : "";
    const session = key ? audioSessions.list.find((a) => !a.isSystem && exeKey(a.exe) === key) : undefined;
    if (!session) return showChip("none");
    session.volume = stepVolume(session.volume, e.deltaY, getHub().settings?.appVolumeStep ?? 5);
    showChip(session.volume);
    ipc.setAppVolume(session.pid, session.volume).catch((err) => onError(errorMessage(err)));
  };
  const closeAll = () => app.windows.forEach((w) => ipc.closeAppWindow(w.hwnd).catch((e) => onError(errorMessage(e))));

  const click = () => {
    if (consumeDragClick()) return;
    onDismissPreview();
    if (!running) return launch();
    if (app.windows.length === 1) return activate(app.windows[0].hwnd);
    setMenu((m) => !m);
  };

  const pinned = app.pinnedPath !== null;
  const target = app.launchPath;
  const startPins = useSettings()?.startPins ?? [];
  const elevatable = !!target && canElevate(target, app.exePath);
  const openProfile = (dir: string | null) => target && ipc.launchBrowserProfile(target, dir).catch((e) => onError(errorMessage(e)));
  const ctxItems: MenuItem[] = [
    { id: "open", label: running ? t("apps.newWindow") : t("apps.open"), icon: AppWindowIcon, disabled: !target, onSelect: () => launch(running) },
    { id: "admin", label: t("apps.runAsAdmin"), icon: ShieldCheck, disabled: !elevatable, onSelect: () => target && ipc.launchAppAdmin(target).catch((e) => onError(errorMessage(e))) },
    // A browser: a window in another profile, or a new profile to sign in with a second account.
    ...(profiles.length
      ? [{
          id: "profiles",
          label: t("apps.profiles"),
          icon: UserRound,
          submenu: [
            ...profiles.map((p) => ({ id: `profile-${p.dir}`, label: p.name, onSelect: () => void openProfile(p.dir) })),
            { id: "profile-new", label: t("apps.newProfile"), separatorBefore: true, onSelect: () => void openProfile(null) },
          ],
        }]
      : []),
    { id: "location", label: t("apps.openLocation"), icon: FolderOpen, disabled: !app.exePath, onSelect: () => app.exePath && ipc.openPath(app.exePath).catch((e) => onError(errorMessage(e))) },
    ...(recent.length
      ? [{
          id: "recent",
          label: t("apps.recentFiles"),
          icon: Clock,
          submenu: recent.map((r) => ({ id: `recent-${r.path}`, label: r.name, onSelect: () => void ipc.openRecent(r.path).catch((e) => onError(errorMessage(e))) })),
        }]
      : []),
    ...(running
      ? [{
          id: "close",
          label: app.windows.length === 1 ? t("apps.closeWindow") : t("apps.closeWindows"),
          icon: X,
          onSelect: closeAll,
        },
        // Like Windows 11's taskbar (#33). Confirmed in a one-item submenu: unsaved work is lost.
        {
          id: "end-task",
          label: t("apps.endTask"),
          icon: OctagonX,
          danger: true,
          submenu: [{
            id: "end-task-confirm",
            label: t("apps.endTaskConfirm", { name: app.name }),
            icon: OctagonX,
            danger: true,
            onSelect: () => void ipc.endAppTask(app.windows.map((w) => w.hwnd)).catch((e) => onError(errorMessage(e))),
          }],
        }]
      : []),
    pinned
      ? { id: "unpin", label: t("apps.unpin"), icon: PinOff, separatorBefore: true, onSelect: () => ipc.unpinApp(app.pinnedPath!).then(onChanged, (e) => onError(errorMessage(e))) }
      : {
          id: "pin",
          label: t("apps.pin"),
          icon: Pin,
          separatorBefore: true,
          disabled: !app.launchPath,
          onSelect: () => app.launchPath && ipc.pinApp(app.launchPath, app.name, app.iconKey).then(onChanged, (e) => onError(errorMessage(e))),
        },
    // The Lucent Start menu keeps its own pins (`startPins`), apart from the dock's.
    target && startPins.some((p) => p.path === target)
      ? { id: "start-unpin", label: t("sysmenu.unpinStart"), icon: PinOff, onSelect: () => void patchSettings((x) => ({ ...x, startPins: (x.startPins ?? []).filter((p) => p.path !== target) })) }
      : {
          id: "start-pin",
          label: t("sysmenu.pinStart"),
          icon: Pin,
          disabled: !target || startPins.length >= START_PINS_MAX,
          onSelect: () => target && void patchSettings((x) => ({ ...x, startPins: [...(x.startPins ?? []).filter((p) => p.path !== target), { path: target, name: app.name }] })),
        },
    // Any program, not only the ones Lucent found: Windows' open dialog (.exe / .lnk).
    {
      id: "add-app",
      label: t("apps.addApp"),
      icon: Plus,
      onSelect: () =>
        void ipc
          .pickProgram()
          .then((path) => (path ? ipc.pinPaths([path]).then(onChanged) : undefined))
          .catch((e) => onError(errorMessage(e))),
    },
  ];

  return (
    <>
      <button
        ref={ref}
        data-mag=""
        data-mag-label={app.name}
        data-app-id={app.id}
        className={`lb-icon-btn lb-focus relative flex h-full shrink-0 flex-col items-center justify-center rounded-[12px]${attention ? " lb-attention" : ""}`}
        style={{
          width: "calc(var(--lb-icon) + 12px)",
          // `translate`, not `transform`: it composes with the magnification's own transforms.
          ...(dragOffset !== undefined && { translate: vertical ? `0 ${dragOffset}px` : `${dragOffset}px 0`, zIndex: 2, cursor: "grabbing" }),
        }}
        title={app.windows.length === 1 ? app.windows[0].title : app.name}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          press();
          if (!onDragStart) return;
          // Our own reorder: not the dock's widget drag / edge snap.
          e.stopPropagation();
          onDragStart(app, e);
        }}
        onWheel={(e) => void onWheel(e)}
        // No autoscroll cursor on the middle button.
        onMouseDown={(e) => e.button === 1 && e.preventDefault()}
        onClick={click}
        onPointerEnter={(e) => onHoverStart(app, e.currentTarget)}
        onPointerLeave={onHoverEnd}
        onContextMenu={(e) => {
          // Our own menu, not the dock's layout menu.
          e.preventDefault();
          e.stopPropagation();
          onDismissPreview();
          setCtx({ x: e.clientX, y: e.clientY });
          setRecent([]);
          setProfiles([]);
          if (app.launchPath) void ipc.browserProfiles(app.launchPath).then(setProfiles).catch(() => undefined);
          if (app.exePath) void ipc.appRecentFiles(app.exePath).then(setRecent).catch(() => undefined);
        }}
        onAuxClick={(e) => {
          if (e.button !== 1) return;
          onDismissPreview();
          if (running) closeAll();
          else launch();
        }}
      >
        <span
          data-mag-icon=""
          className="relative flex items-center justify-center"
          style={{ width: "var(--lb-icon)", height: "var(--lb-icon)", ["--lb-away" as string]: away }}
          // The bounce runs until the app has a window (checked once per hop, so it always lands), 10 s at most.
          onAnimationIteration={() => (running || Date.now() - bounceSince.current > 10_000) && setBouncing(false)}
        >
          {icon ? (
            <img
              src={icon}
              alt=""
              draggable={false}
              className={imgClass}
              style={{ width: "var(--lb-icon)", height: "var(--lb-icon)", opacity: allMinimized ? 0.72 : 1, imageRendering: "auto" }}
            />
          ) : (
            <AppWindowIcon style={{ width: "var(--lb-icon)", height: "var(--lb-icon)" }} className={`lb-muted ${imgClass}`} />
          )}
          {unread !== null && (
            <span
              className={unread === "dot" ? "lb-badge lb-badge-dot" : "lb-badge"}
              aria-label={typeof unread === "number" ? t("apps.unread", { name: app.name, n: unread }) : t("apps.unreadSome", { name: app.name })}
            >
              {typeof unread === "number" ? (unread > 99 ? "99+" : unread) : null}
            </span>
          )}
        </span>
        <span
          className="absolute bottom-[2px] left-1/2 h-[3px] -translate-x-1/2 rounded-full"
          style={{
            width: app.isActive ? 14 : running ? 4 : 0,
            background: app.isActive ? "var(--lb-accent)" : "var(--lb-muted)",
            opacity: running ? 1 : 0,
            transition: "width 220ms cubic-bezier(0.2, 0.9, 0.3, 1.2), opacity 160ms ease",
          }}
        />
        {chip !== null && (
          <span aria-live="polite" className="lb-media-volume pointer-events-none" style={{ inset: 2, padding: 0, borderRadius: 10 }}>
            {chip === "none" ? <VolumeX size={15} strokeWidth={2.4} aria-label={t("apps.noAudio", { name: app.name })} /> : <span className="tabular-nums">{chip}%</span>}
          </span>
        )}
      </button>
      <Popover anchor={ref} open={menu} onClose={() => setMenu(false)} width={260}>
        <div className="mb-1 truncate px-1 font-semibold">{app.name}</div>
        {app.windows.map((w) => (
          <button
            key={w.hwnd}
            className="lb-card flex w-full items-center gap-2 rounded-lg border-none px-2 py-1.5 text-start"
            onClick={() => {
              setMenu(false);
              activate(w.hwnd);
            }}
          >
            <span className="h-1.5 w-1.5 shrink-0 rounded-full" style={{ background: w.isActive ? "var(--lb-accent)" : "var(--lb-muted)" }} />
            <span className={`truncate ${w.isMinimized ? "lb-muted" : ""}`}>{w.title}</span>
          </button>
        ))}
        {target && (
          <button className="lb-card mt-1 w-full rounded-lg border-none px-2 py-1.5 text-start lb-muted" onClick={() => { setMenu(false); launch(true); }}>
            {t("apps.newWindow")}
          </button>
        )}
      </Popover>
      {ctx && <ContextMenu x={ctx.x} y={ctx.y} items={ctxItems} preferUp={getHub().position === "bottom"} onClose={() => setCtx(null)} />}
    </>
  );
}

export function PinnedRunningApps({ preview: previewProp }: WidgetProps) {
  const preview = usePreview() || Boolean(previewProp);
  const vertical = useHub((s) => s.position === "left" || s.position === "right");
  const { t } = useI18n();
  const [apps, setApps] = useState<AppEntry[]>([]);
  // JSON of the last list shown: kept across re-runs of the polling effect (each reveal re-runs it).
  const shownKey = useRef("");
  const [error, setError] = useState<string | null>(null);
  const [hover, setHover] = useState<{ id: string; rect: DOMRect } | null>(null);
  const hoverRef = useRef(hover);
  hoverRef.current = hover;
  const openTimer = useRef(0);
  const closeTimer = useRef(0);

  const dismissPreview = useCallback(() => {
    window.clearTimeout(openTimer.current);
    window.clearTimeout(closeTimer.current);
    setHover(null);
  }, []);
  const scheduleClose = useCallback(() => {
    window.clearTimeout(openTimer.current);
    window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => setHover(null), PREVIEW_GRACE_MS);
  }, []);
  const keepPreview = useCallback(() => window.clearTimeout(closeTimer.current), []);
  const hoverStart = useCallback(
    (app: AppEntry, el: HTMLElement) => {
      // Window previews open above / below the strip; a side dock goes straight to the window on click.
      if (preview || vertical || app.windows.length === 0) return scheduleClose();
      window.clearTimeout(openTimer.current);
      window.clearTimeout(closeTimer.current);
      const show = () => setHover({ id: app.id, rect: el.getBoundingClientRect() });
      if (hoverRef.current) show();
      else openTimer.current = window.setTimeout(show, PREVIEW_DELAY_MS);
    },
    [preview, vertical, scheduleClose],
  );
  useEffect(() => () => {
    window.clearTimeout(openTimer.current);
    window.clearTimeout(closeTimer.current);
  }, []);
  // The preview holds auto-hide: if its pointerleave never came (the window went click-through first), a blur,
  // real or the backend watchdog's, still closes it.
  useEffect(() => {
    window.addEventListener("blur", dismissPreview);
    return () => window.removeEventListener("blur", dismissPreview);
  }, [dismissPreview]);
  const [reloadKey, setReloadKey] = useState(0);
  const reload = useCallback(() => setReloadKey((k) => k + 1), []);
  const hovered = hover ? apps.find((a) => a.id === hover.id && a.windows.length > 0) : undefined;


  // Where each listed window's icon sits, so a click on the window's own minimize button can run the
  // genie without a round trip (backend `set_dock_icon_rects`). Sent only when it changed. Measured at rest:
  // after the reveal slide, an edge change or a pill resize (it was only re-measured when the app list changed,
  // so the genie aimed at old spots, or at nothing after a change while hidden). While slid away the last
  // resting rects stay (the genie lands where the dock comes back); the backend skips it behind a fullscreen app.
  const sentIcons = useRef("");
  const genie = useSettings()?.macosWindowAnimation !== false;
  const slidAway = useHub((s) => s.fullscreen);
  const edge = useHub((s) => s.position);
  const [relaid, setRelaid] = useState(0);
  useEffect(() => {
    const pill = groupRef.current?.closest(".lb-pill");
    if (preview || !pill) return;
    let timer = 0;
    const observer = new ResizeObserver(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setRelaid((n) => n + 1), 300);
    });
    observer.observe(pill);
    return () => {
      observer.disconnect();
      window.clearTimeout(timer);
    };
  }, [preview]);
  useEffect(() => {
    if (preview || slidAway) return;
    let alive = true;
    // Bounding rects include the pill's slide transform: wait for the reveal (460 ms) to settle.
    const timer = window.setTimeout(() => {
      void screenOrigin()
        .then((origin) => {
          if (!alive) return;
          const icons = !genie
            ? []
            : apps.flatMap((a) => {
                const el = document.querySelector(`[data-app-id="${CSS.escape(a.id)}"] [data-mag-icon]`);
                if (!el) return [];
                const rect = toScreen(el.getBoundingClientRect(), origin);
                return a.windows.map((w): [number, ScreenRect] => [w.hwnd, rect]);
              });
          const key = JSON.stringify(icons);
          if (key === sentIcons.current) return;
          sentIcons.current = key;
          void ipc.setDockIconRects(icons).catch(() => undefined);
        })
        .catch(() => undefined);
    }, 500);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [apps, preview, genie, slidAway, edge, relaid]);

  // Files dragged from Explorer: Tauri's native drop handler gives real paths (HTML5 drop does not).
  const [dropId, setDropId] = useState<string | null>(null);
  const [drops, setDrops] = useState<Record<string, number>>({});
  const appsRef = useRef(apps);
  appsRef.current = apps;
  useEffect(() => {
    if (preview) return;
    const hit = (p: { x: number; y: number }) =>
      document.elementFromPoint(p.x / devicePixelRatio, p.y / devicePixelRatio)?.closest<HTMLElement>("[data-app-id]")?.dataset.appId ?? null;
    const onStrip = (p: { x: number; y: number }) => {
      const r = groupRef.current?.getBoundingClientRect();
      const x = p.x / devicePixelRatio;
      const y = p.y / devicePixelRatio;
      // A little slack: the bar's padding around the icons counts too.
      return !!r && x >= r.left - 24 && x <= r.right + 24 && y >= r.top - 24 && y <= r.bottom + 24;
    };
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") return setDropId(null);
      const id = hit(payload.position);
      if (payload.type !== "drop") return setDropId(id);
      setDropId(null);
      const app = appsRef.current.find((a) => a.id === id);
      // Programs (.exe / .lnk) dropped on the bar but not on an icon: pinned to the dock.
      const programs = payload.paths.filter((p) => /\.(exe|lnk)$/i.test(p));
      if (!app && programs.length > 0 && onStrip(payload.position)) {
        ipc.pinPaths(programs).then(reload, (e) => setError(errorMessage(e)));
        return;
      }
      const target = app && (app.pinnedPath ?? app.exePath);
      if (!app || !target || payload.paths.length === 0) return;
      setDrops((d) => ({ ...d, [app.id]: (d[app.id] ?? 0) + 1 }));
      ipc.openFilesWith(target, payload.paths).catch((e) => setError(errorMessage(e)));
    });
    return () => void off.then((f) => f());
  }, [preview, reload]);
  // A file held over a running app's icon brings its window forward, like the Windows taskbar (#26): the file
  // can then be dropped into the app itself.
  useEffect(() => {
    const app = dropId ? appsRef.current.find((a) => a.id === dropId) : undefined;
    const win = app?.windows.find((w) => w.isActive) ?? app?.windows[0];
    if (!win) return;
    const timer = window.setTimeout(() => void ipc.focusAppWindow(win.hwnd).catch(() => undefined), 700);
    return () => window.clearTimeout(timer);
  }, [dropId]);

  useEffect(() => {
    let alive = true;
    let pending = false;
    let again = false;
    const load = () => {
      // No window enumeration while slid away (fullscreen app or auto-hide). `slidAway` re-runs
      // this effect, so the list is read the moment the dock comes back.
      if (getHub().fullscreen) return;
      // A change heard while a listing is in flight gets one more listing, not lost.
      if (pending) return void (again = true);
      pending = true;
      ipc
        .listApps()
        .then((list) => {
          if (!alive) return;
          const next = preview ? list.slice(0, 5) : list;
          // Same apps, windows and titles: no re-render of every icon (and icon-rect pass) every 1.5 s.
          const key = JSON.stringify(next);
          if (key === shownKey.current) return;
          shownKey.current = key;
          setApps(next);
        })
        .catch((e) => alive && setError(errorMessage(e)))
        .finally(() => {
          pending = false;
          if (again && alive) {
            again = false;
            load();
          }
        });
    };
    load();
    // Windows opened, closed, renamed, minimized or flashing arrive as `apps:changed` (the shell hook on the
    // sentinel window); the timer is a safety net for what the shell does not announce.
    const timer = window.setInterval(load, 4000);
    const off = subscribe("apps:foreground", () => window.setTimeout(load, 60));
    const offChanged = subscribe("apps:changed", load);
    return () => {
      alive = false;
      window.clearInterval(timer);
      off();
      offChanged();
    };
  }, [preview, reloadKey, slidAway]);

  // ------------------------------------------------------------ reorder pinned icons by dragging

  const groupRef = useRef<HTMLDivElement | null>(null);

  // Win+1 … Win+0 (win32/win_key.rs): the same as clicking that app, counted as shown on the dock.
  const appHotkeys = useSettings()?.appHotkeys !== false;
  useEffect(() => {
    if (preview || !appHotkeys) return;
    void ipc.setAppHotkeys(true).catch(() => undefined);
    const off = subscribe("dock:app-hotkey", (index) => groupRef.current?.querySelectorAll<HTMLButtonElement>("[data-app-id]")[index]?.click());
    return () => {
      off();
      void ipc.setAppHotkeys(false).catch(() => undefined);
    };
  }, [preview, appHotkeys]);
  /** `order`: pinned app ids as currently shown; `offset`: the dragged icon's shift from its slot. */
  const [drag, setDrag] = useState<{ id: string; order: string[]; offset: number } | null>(null);
  const swallowClick = useRef(false);
  const consumeDragClick = useCallback(() => {
    const swallow = swallowClick.current;
    swallowClick.current = false;
    return swallow;
  }, []);

  const startDrag = useCallback(
    (app: AppEntry, down: React.PointerEvent<HTMLButtonElement>) => {
      if (preview) return;
      const axis = (e: { clientX: number; clientY: number }) => (vertical ? e.clientY : e.clientX);
      const center = (el: Element) => {
        const r = el.getBoundingClientRect();
        return vertical ? r.top + r.height / 2 : r.left + r.width / 2;
      };
      const pinnedIds = appsRef.current.filter((a) => a.pinnedPath !== null).map((a) => a.id);
      const el = (id: string) => groupRef.current?.querySelector(`[data-app-id="${CSS.escape(id)}"]`) ?? null;
      const self = el(app.id);
      if (!self || pinnedIds.length < 2) return;
      const start = axis(down);
      const from = pinnedIds.indexOf(app.id);
      // Icons share one width: the step between two pins is the slot size.
      const [e0, e1] = [el(pinnedIds[0]), el(pinnedIds[1])];
      const slot = e0 && e1 ? center(e1) - center(e0) : 0;
      let order = pinnedIds;
      let started = false;

      const move = (e: PointerEvent) => {
        // Release lost (it went to another window): end here, a plain hover must never drag.
        if ((e.buttons & 1) === 0) return end();
        const p = axis(e);
        if (!started) {
          if (Math.abs(p - start) < 6) return;
          started = true;
          dismissPreview();
        }
        // Slot from the distance travelled, not the others' live centres: those move while the
        // icons swap and magnify, which made the last slot unreachable.
        const others = order.filter((id) => id !== app.id);
        const index = slot > 0 ? Math.min(others.length, Math.max(0, Math.round(from + (p - start) / slot))) : from;
        order = [...others.slice(0, index), app.id, ...others.slice(index)];
        // Offset from its new slot (independent of when React re-renders), so it stays under the pointer.
        setDrag({ id: app.id, order, offset: p - start - (index - from) * slot });
      };
      const end = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", end);
        window.removeEventListener("pointercancel", end);
        if (!started) return;
        swallowClick.current = true;
        window.setTimeout(() => (swallowClick.current = false), 0);
        setDrag(null);
        if (order.join("\n") === pinnedIds.join("\n")) return;
        const byId = new Map(appsRef.current.map((a) => [a.id, a]));
        // Shown at once; the next list from the backend carries the saved order.
        setApps((list) => [...order.map((id) => byId.get(id)!).filter(Boolean), ...list.filter((a) => a.pinnedPath === null)]);
        void ipc
          .reorderPins(order.map((id) => byId.get(id)?.pinnedPath).filter((t): t is string => !!t))
          .catch((e) => setError(errorMessage(e)))
          .finally(reload);
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", end);
      window.addEventListener("pointercancel", end);
    },
    [preview, vertical, dismissPreview, reload],
  );

  const appsMax = useSettings()?.appsMax ?? 0;
  // While dragging, the pins are shown in the dragged order.
  const shown = drag
    ? [...drag.order.map((id) => apps.find((a) => a.id === id)).filter((a): a is AppEntry => !!a), ...apps.filter((a) => !drag.order.includes(a.id))]
    : orderApps(apps, [], preview ? 0 : appsMax);

  return (
    <div className={`flex shrink-0 items-center ${vertical ? "w-full flex-col" : "h-full"}`} title={error ?? undefined}>
      <div ref={groupRef} data-mag-group="apps" className={`flex items-center gap-[2px] ${vertical ? "w-full flex-col" : "h-full"}`}>
        {shown.map((app) => (
          <AppButton
            key={app.id}
            app={app}
            onError={setError}
            onHoverStart={hoverStart}
            onHoverEnd={scheduleClose}
            onDismissPreview={dismissPreview}
            onChanged={reload}
            dropTarget={dropId === app.id}
            dropCount={drops[app.id] ?? 0}
            onDragStart={app.pinnedPath !== null ? startDrag : undefined}
            dragOffset={drag?.id === app.id ? drag.offset : undefined}
            consumeDragClick={consumeDragClick}
          />
        ))}
        {apps.length === 0 && <div className="whitespace-nowrap px-2 lb-muted">{t("apps.none")}</div>}
      </div>
      {hover && hovered && (
        <WindowPreviewCard app={hovered} anchor={hover.rect} onPointerEnter={keepPreview} onPointerLeave={scheduleClose} onDone={dismissPreview} />
      )}
      <div className="lb-apps-sep mx-[calc(var(--lb-gap)+2px)] h-[55%] w-px shrink-0" style={{ background: "var(--lb-track)" }} aria-hidden />
    </div>
  );
}
