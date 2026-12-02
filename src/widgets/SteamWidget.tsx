// « Amis Steam »: friends online and in game (Steam Web API, see api_poller::fetch_steam).

import { Star } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { BrandGlyph, Popover, ProviderState, WidgetCard } from "../components/ui";
import { useI18n } from "../i18n";
import { ipc } from "../lib/ipc";
import { usePreview, useProvider } from "../lib/hooks";
import type { SteamData, SteamFriend, WidgetProps } from "../types/winglass";

/** Steam's own colours: in game green, online blue, away / busy faded blue. */
function stateColor(f: SteamFriend): string {
  if (f.state === "offline") return "#6b6f78";
  if (f.game) return "#90ba3c";
  return f.state === "online" ? "#57cbde" : "rgba(87, 203, 222, 0.5)";
}

function Avatar({ f, size }: { f: SteamFriend; size: number }) {
  const [broken, setBroken] = useState(false);
  return (
    <span className="relative inline-flex shrink-0" style={{ width: size, height: size }}>
      {f.avatar && !broken ? (
        <img src={f.avatar} alt="" width={size} height={size} className="rounded-[5px]" onError={() => setBroken(true)} draggable={false} />
      ) : (
        <span className="flex h-full w-full items-center justify-center rounded-[5px] font-bold" style={{ background: "var(--lb-card-hover)", fontSize: size * 0.45 }}>
          {f.name.slice(0, 1).toUpperCase()}
        </span>
      )}
      <span className="absolute -bottom-0.5 -right-0.5 rounded-full" style={{ width: size * 0.36, height: size * 0.36, background: stateColor(f), boxShadow: "0 0 0 2px rgba(20,22,30,0.9)" }} />
    </span>
  );
}

const CONFIG_KEY = "steam:favorites";

/** Favourite friends (SteamID64s) + « only favourites », shared by every Steam widget. */
interface SteamConfig {
  favorites: string[];
  onlyFavorites: boolean;
}

function useSteamConfig(preview: boolean) {
  const [config, setConfig] = useState<SteamConfig>({ favorites: [], onlyFavorites: false });
  useEffect(() => {
    if (preview) return;
    void ipc
      .getNote(CONFIG_KEY)
      .then((raw) => raw && setConfig((c) => ({ ...c, ...(JSON.parse(raw) as Partial<SteamConfig>) })))
      .catch(() => undefined);
  }, [preview]);
  const save = (next: SteamConfig) => {
    setConfig(next);
    void ipc.saveNote(CONFIG_KEY, JSON.stringify(next)).catch(() => undefined);
  };
  return { config, save };
}

export function SteamWidget({ span }: WidgetProps) {
  const { t } = useI18n();
  const view = useProvider<SteamData>("steam");
  const preview = usePreview();
  const [open, setOpen] = useState(false);
  const [showOffline, setShowOffline] = useState(false);
  const card = useRef<HTMLDivElement | null>(null);
  const { config, save } = useSteamConfig(preview);
  const glyph = <BrandGlyph id="steam" size={span === "1x1" ? 18 : 22} />;
  if (!view.data) return <ProviderState span={span} providerId="steam" glyph={glyph} name="Steam" status={view.status} error={view.error} />;
  const favorite = (f: SteamFriend) => config.favorites.includes(f.id);
  // « Only favourites » with none picked yet shows everyone, so there is someone to star.
  const onlyFav = config.onlyFavorites && config.favorites.length > 0;
  const pool = onlyFav ? view.data.friends.filter(favorite) : view.data.friends;
  const online = pool.filter((f) => f.state !== "offline");
  const offline = pool.filter((f) => f.state === "offline");
  const playing = online.filter((f) => f.game);
  const label = (f: SteamFriend) => f.game ?? t(`steam.state.${f.state}`);
  const subtitle = playing.length === 1 ? playing[0].game! : playing.length > 1 ? t("steam.playing", { count: playing.length }) : online.length ? t("steam.nobodyPlaying") : t("steam.nobody");
  const toggleFavorite = (f: SteamFriend) =>
    save({ ...config, favorites: favorite(f) ? config.favorites.filter((id) => id !== f.id) : [...config.favorites, f.id] });
  const listed = onlyFav || showOffline ? [...online, ...offline] : online;

  return (
    <>
      <WidgetCard span={span} cardRef={card} title={view.error ?? t("steam.online", { count: online.length })} onClick={() => !preview && setOpen((o) => !o)} fit="value">
        <div className={`flex min-w-0 items-center gap-2 ${span === "1x1" ? "" : "w-full"}`}>
          {glyph}
          <div className="min-w-0 leading-tight">
            <div className="truncate font-semibold tabular-nums" style={{ color: online.length ? "#57cbde" : undefined }}>
              {span === "1x1" ? online.length : t("steam.online", { count: online.length })}
            </div>
            {span !== "1x1" && (
              <div className="truncate lb-muted" style={{ fontSize: "var(--lb-small)", color: playing.length ? "#90ba3c" : undefined }}>
                {subtitle}
              </div>
            )}
          </div>
          {span !== "1x1" && online.length > 0 && (
            <div className="ml-auto flex shrink-0 items-center gap-1">
              {online.slice(0, span === "3x1" ? 6 : 3).map((f) => (
                <Avatar key={f.id} f={f} size={22} />
              ))}
            </div>
          )}
        </div>
      </WidgetCard>
      <Popover anchor={card} open={open && !preview} onClose={() => setOpen(false)} width={290}>
        <div className="flex flex-col gap-0.5">
          <div className="flex items-center gap-2 px-2 pb-1.5">
            <span className="min-w-0 flex-1 truncate font-semibold">{t("widget.steam.name")}</span>
            <button
              type="button"
              className="lb-focus flex shrink-0 items-center gap-1 rounded-full border-none px-2.5 py-1 font-semibold"
              style={{ fontSize: "var(--lb-small)", background: config.onlyFavorites ? "rgba(255, 196, 0, 0.18)" : "var(--lb-track)", color: config.onlyFavorites ? "#ffc400" : undefined }}
              aria-pressed={config.onlyFavorites}
              onClick={() => save({ ...config, onlyFavorites: !config.onlyFavorites })}
            >
              <Star size={12} fill={config.onlyFavorites ? "currentColor" : "none"} /> {t("steam.onlyFavorites")}
            </button>
          </div>
          {config.onlyFavorites && !onlyFav && <div className="px-2 pb-1 lb-muted" style={{ fontSize: "var(--lb-small)" }}>{t("steam.pickFavorites")}</div>}
          {listed.length === 0 && <div className="px-2 py-1.5 lb-muted">{t("steam.nobody")}</div>}
          {listed.map((f) => (
            <div key={f.id} className="lb-row flex items-center rounded-lg" style={{ opacity: f.state === "offline" ? 0.55 : 1 }}>
              <button
                type="button"
                className="flex min-w-0 flex-1 items-center gap-2.5 border-none bg-transparent px-2 py-1.5 text-left"
                title={t("steam.chat")}
                onClick={() => void ipc.openTarget(`steam://friends/message/${f.id}`)}
              >
                <Avatar f={f} size={28} />
                <div className="min-w-0 flex-1 leading-tight">
                  <div className="truncate font-semibold">{f.name}</div>
                  <div className="truncate" style={{ fontSize: "var(--lb-small)", color: f.state === "offline" ? undefined : stateColor(f) }}>
                    {label(f)}
                  </div>
                </div>
              </button>
              <button
                type="button"
                className="lb-icon-btn mr-1 h-7 w-7 shrink-0"
                aria-label={favorite(f) ? t("steam.unfavorite") : t("steam.favorite")}
                title={favorite(f) ? t("steam.unfavorite") : t("steam.favorite")}
                onClick={() => toggleFavorite(f)}
              >
                <Star size={14} color={favorite(f) ? "#ffc400" : "currentColor"} fill={favorite(f) ? "#ffc400" : "none"} style={{ opacity: favorite(f) ? 1 : 0.5 }} />
              </button>
            </div>
          ))}
          {!onlyFav && offline.length > 0 && (
            <button type="button" className="lb-row rounded-lg border-none bg-transparent px-2 py-1 text-left lb-faint" style={{ fontSize: "var(--lb-small)" }} onClick={() => setShowOffline((v) => !v)}>
              {showOffline ? t("steam.hideOffline") : t("steam.offline", { count: offline.length })}
            </button>
          )}
        </div>
      </Popover>
    </>
  );
}
