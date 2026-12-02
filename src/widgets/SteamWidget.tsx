// « Amis Steam »: friends online and in game (Steam Web API, see api_poller::fetch_steam).

import { useRef, useState } from "react";
import { BrandGlyph, Popover, ProviderState, WidgetCard } from "../components/ui";
import { useI18n } from "../i18n";
import { ipc } from "../lib/ipc";
import { usePreview, useProvider } from "../lib/hooks";
import type { SteamData, SteamFriend, WidgetProps } from "../types/winglass";

/** Steam's own colours: in game green, online blue, away / busy faded blue. */
function stateColor(f: SteamFriend): string {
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

export function SteamWidget({ span }: WidgetProps) {
  const { t } = useI18n();
  const view = useProvider<SteamData>("steam");
  const preview = usePreview();
  const [open, setOpen] = useState(false);
  const card = useRef<HTMLDivElement | null>(null);
  const glyph = <BrandGlyph id="steam" size={span === "1x1" ? 18 : 22} />;
  if (!view.data) return <ProviderState span={span} providerId="steam" glyph={glyph} name="Steam" status={view.status} error={view.error} />;
  const { friends, offline } = view.data;
  const playing = friends.filter((f) => f.game);
  const label = (f: SteamFriend) => f.game ?? t(`steam.state.${f.state}`);
  const subtitle = playing.length === 1 ? playing[0].game! : playing.length > 1 ? t("steam.playing", { count: playing.length }) : friends.length ? t("steam.nobodyPlaying") : t("steam.nobody");

  return (
    <>
      <WidgetCard span={span} cardRef={card} title={view.error ?? t("steam.online", { count: friends.length })} onClick={() => !preview && setOpen((o) => !o)} fit="value">
        <div className={`flex min-w-0 items-center gap-2 ${span === "1x1" ? "" : "w-full"}`}>
          {glyph}
          <div className="min-w-0 leading-tight">
            <div className="truncate font-semibold tabular-nums" style={{ color: friends.length ? "#57cbde" : undefined }}>
              {span === "1x1" ? friends.length : t("steam.online", { count: friends.length })}
            </div>
            {span !== "1x1" && (
              <div className="truncate lb-muted" style={{ fontSize: "var(--lb-small)", color: playing.length ? "#90ba3c" : undefined }}>
                {subtitle}
              </div>
            )}
          </div>
          {span !== "1x1" && friends.length > 0 && (
            <div className="ml-auto flex shrink-0 items-center gap-1">
              {friends.slice(0, span === "3x1" ? 6 : 3).map((f) => (
                <Avatar key={f.id} f={f} size={22} />
              ))}
            </div>
          )}
        </div>
      </WidgetCard>
      <Popover anchor={card} open={open && !preview} onClose={() => setOpen(false)} width={280}>
        <div className="flex flex-col gap-0.5">
          {friends.length === 0 && <div className="px-2 py-1.5 lb-muted">{t("steam.nobody")}</div>}
          {friends.map((f) => (
            <button
              key={f.id}
              type="button"
              className="lb-row flex w-full items-center gap-2.5 rounded-lg border-none bg-transparent px-2 py-1.5 text-left"
              title={t("steam.chat")}
              onClick={() => void ipc.openTarget(`steam://friends/message/${f.id}`)}
            >
              <Avatar f={f} size={28} />
              <div className="min-w-0 flex-1 leading-tight">
                <div className="truncate font-semibold">{f.name}</div>
                <div className="truncate" style={{ fontSize: "var(--lb-small)", color: stateColor(f) }}>
                  {label(f)}
                </div>
              </div>
            </button>
          ))}
          {offline > 0 && (
            <div className="px-2 pt-1 lb-faint" style={{ fontSize: "var(--lb-small)" }}>
              {t("steam.offline", { count: offline })}
            </div>
          )}
        </div>
      </Popover>
    </>
  );
}
