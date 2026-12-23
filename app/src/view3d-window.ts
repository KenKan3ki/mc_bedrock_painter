// The 3D view's own window: it shows what the map window shows and moves with it. The
// map window tells it, through events, where the map is and what changed.
import { listen } from "@tauri-apps/api/event";
import { api, errorText } from "./api";
import { View3D, type Area } from "./view3d";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const wrap = $("view3d");
const follow = $<HTMLInputElement>("follow");
const allBlocks = $<HTMLInputElement>("all-blocks");
const blocks = $<HTMLInputElement>("blocks");

let view: View3D;
try {
  view = new View3D(wrap);
} catch (e) {
  wrap.textContent = `The 3D view can't start on this computer: ${errorText(e)}`;
  throw e;
}

/** The map window's last view, kept so turning Follow back on catches up. */
let last: { view: Area; bounds: Area | null } | null = null;

async function start() {
  view.setAllBlocks(allBlocks.checked);
  view.setBlocks(blocks.checked);
  try {
    view.setPalettes(await api.palettes());
    const info = await api.info();
    if (info) view.setColours(info.settings.sea_level, info.snow_line_used);
  } catch (e) {
    console.error("3D view", e);
  }
  view.setOpen(true);
}
void start();

listen<{ view: Area; bounds: Area | null }>("view3d:follow", (e) => {
  last = e.payload;
  if (follow.checked) view.follow(e.payload.view, e.payload.bounds);
});
listen<[number, number][]>("view3d:tiles", (e) => view.tilesChanged(e.payload));
listen("view3d:structures", () => view.structuresChanged());
listen("view3d:refresh", async () => {
  try {
    view.setPalettes(await api.palettes());
  } catch (e) {
    console.error("3D view", e);
  }
  view.refreshAll();
});
listen<{ sea: number; snow: number }>("view3d:colours", (e) => view.setColours(e.payload.sea, e.payload.snow));
listen("view3d:reset", async () => {
  view.reset();
  try {
    view.setPalettes(await api.palettes());
    const info = await api.info();
    if (info) view.setColours(info.settings.sea_level, info.snow_line_used);
  } catch (e) {
    console.error("3D view", e);
  }
  view.refreshAll();
});

follow.addEventListener("change", () => {
  if (follow.checked && last) view.follow(last.view, last.bounds);
});
allBlocks.addEventListener("change", () => view.setAllBlocks(allBlocks.checked));
blocks.addEventListener("change", () => view.setBlocks(blocks.checked));
$("btn-3d-reset").addEventListener("click", () => view.frame());
window.addEventListener("keydown", (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const k = e.key.toLowerCase();
  const flip = (box: HTMLInputElement) => {
    box.checked = !box.checked;
    box.dispatchEvent(new Event("change"));
  };
  if (k === "a") flip(allBlocks);
  else if (k === "b") flip(blocks);
  else if (k === "m") flip(follow);
});
