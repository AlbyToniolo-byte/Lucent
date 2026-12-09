// Files dragged from Explorer onto the dock. WebView2 takes the drop itself (Tauri's own handler is off for the dock:
// it hooked the webview's child windows at creation, before the hidden dock had them, so every drop was refused).
// The page hands the dropped File objects to the backend, which reads their real paths (`win32::file_drop`).

import { subscribe } from "./ipc";

/** Positions are CSS px in the dock page. `over` answers whether the point is a drop target (copy cursor). */
export type FileDropEvent = { type: "over"; x: number; y: number } | { type: "leave" } | { type: "drop"; x: number; y: number; paths: string[] };
type Listener = (e: FileDropEvent) => boolean | void;

const listeners = new Set<Listener>();
const pending = new Map<number, { x: number; y: number }>();
let nextId = 1;
let started = false;

const hasFiles = (e: DragEvent) => !!e.dataTransfer && [...e.dataTransfer.types].includes("Files");
// Text dragged into a field keeps working; anything else dropped on the dock must not navigate the page to it.
const editable = (t: EventTarget | null) => t instanceof HTMLElement && !!t.closest("input, textarea, [contenteditable='true']");
const emit = (e: FileDropEvent) => [...listeners].map((l) => l(e)).some(Boolean);

function start(): void {
  if (started) return;
  started = true;
  document.addEventListener("dragover", (e) => {
    if (editable(e.target) && !hasFiles(e)) return;
    e.preventDefault();
    const accept = hasFiles(e) && emit({ type: "over", x: e.clientX, y: e.clientY });
    if (e.dataTransfer) e.dataTransfer.dropEffect = accept ? "copy" : "none";
  });
  document.addEventListener("dragleave", (e) => {
    if (!e.relatedTarget) emit({ type: "leave" });
  });
  document.addEventListener("drop", (e) => {
    if (editable(e.target) && !hasFiles(e)) return;
    e.preventDefault();
    const files = e.dataTransfer?.files;
    const post = (window as { chrome?: { webview?: { postMessageWithAdditionalObjects?: (m: unknown, o: FileList) => void } } }).chrome?.webview
      ?.postMessageWithAdditionalObjects;
    if (!files?.length || !post) return void emit({ type: "leave" });
    const id = nextId++;
    pending.set(id, { x: e.clientX, y: e.clientY });
    post({ lucentDrop: id }, files);
  });
  subscribe("files:dropped", ({ id, paths }) => {
    const at = pending.get(id);
    pending.delete(id);
    if (at) emit({ type: "drop", ...at, paths });
  });
}

export function onFileDrop(listener: Listener): () => void {
  start();
  listeners.add(listener);
  return () => void listeners.delete(listener);
}
