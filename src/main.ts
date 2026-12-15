import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

// ---- 型 ----

type Tab = "history" | "pinned" | "snippets" | "settings";
type Filter = "all" | "text" | "image";

interface Item {
  id: number;
  kind: "text" | "image";
  preview: string;
  thumb: string | null;
  width: number | null;
  height: number | null;
  sourceApp: string | null;
  pinned: boolean;
  ocrDone: boolean;
  createdAt: number;
  usedAt: number;
  charCount: number;
}

interface Snippet {
  id: number;
  title: string;
  body: string;
  updatedAt: number;
}

interface Settings {
  hotkey: string;
  maxItems: number;
  captureImages: boolean;
  ocrEnabled: boolean;
  ignoreConcealed: boolean;
  excludedApps: string[];
  autostart: boolean;
  joinSeparator: string;
}

interface Status {
  paused: boolean;
  ocrPending: number;
  ocrSupported: boolean;
  count: number;
  version: string;
  platform: string;
  dataDir: string;
}

// ---- 状態 ----

const isMac = navigator.userAgent.includes("Mac");
const MOD = isMac ? "Cmd" : "Ctrl";

let tab: Tab = "history";
let filter: Filter = "all";
let query = "";
let items: Item[] = [];
let cursor = 0;
let marked: number[] = []; // 選んだ順に並ぶ
let snippets: Snippet[] = [];
let snippetCursor = 0;
let editing: { id: number | null; title: string; body: string } | null = null;
let status: Status | null = null;
let ocrStartedAt = 0;
let loadSeq = 0;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const searchEl = $<HTMLInputElement>("search");
const listEl = $("list");
const previewEl = $("preview");
const bodyEl = $("body");
const settingsEl = $("settingsView");
const filtersEl = $("filters");
const statusEl = $("status");
const hintsEl = $("hints");
const markedInfoEl = $("markedInfo");

function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

function ago(ms: number): string {
  const s = Math.max(0, (Date.now() - ms) / 1000);
  if (s < 60) return "たった今";
  if (s < 3600) return `${Math.floor(s / 60)}分前`;
  if (s < 86400) return `${Math.floor(s / 3600)}時間前`;
  if (s < 86400 * 7) return `${Math.floor(s / 86400)}日前`;
  const d = new Date(ms);
  return `${d.getFullYear()}/${d.getMonth() + 1}/${d.getDate()}`;
}

function fullTime(ms: number): string {
  return new Date(ms).toLocaleString("ja-JP");
}

function oneLine(s: string): string {
  return s.replace(/\s+/g, " ").trim();
}

// ---- 読み込み ----

async function loadItems(keepId?: number) {
  const seq = ++loadSeq;
  const res = await invoke<Item[]>("list_items", {
    query,
    filter: tab === "pinned" ? "pinned" : filter,
    limit: 300,
    offset: 0,
  });
  if (seq !== loadSeq) return; // 古い結果は捨てる
  items = res;
  marked = marked.filter((id) => items.some((i) => i.id === id));
  if (keepId !== undefined) {
    const idx = items.findIndex((i) => i.id === keepId);
    cursor = idx >= 0 ? idx : Math.min(cursor, items.length - 1);
  } else {
    cursor = 0;
  }
  cursor = Math.max(0, cursor);
  renderList();
  renderPreview();
}

async function loadSnippets() {
  snippets = await invoke<Snippet[]>("list_snippets", { query });
  snippetCursor = Math.min(snippetCursor, Math.max(0, snippets.length - 1));
  renderSnippets();
}

async function refreshStatus() {
  status = await invoke<Status>("get_status");
  renderStatus();
}

// ---- 表示 ----

function renderTabs() {
  document.querySelectorAll<HTMLButtonElement>(".tab").forEach((b) => b.classList.toggle("on", b.dataset.tab === tab));
  document.querySelectorAll<HTMLButtonElement>(".chip").forEach((b) => b.classList.toggle("on", b.dataset.filter === filter));
  filtersEl.classList.toggle("hidden", tab !== "history");
  bodyEl.classList.toggle("hidden", tab === "settings");
  settingsEl.classList.toggle("hidden", tab !== "settings");
  searchEl.classList.toggle("hidden", tab === "settings");
  renderHints();
}

function renderList() {
  if (items.length === 0) {
    listEl.innerHTML = `<div class="empty">${
      query ? "見つかりませんでした" : tab === "pinned" ? "ピン留めはまだありません<br>" + MOD + "+P でピン留めできます" : "まだ履歴がありません<br>何かをコピーするとここに並びます"
    }</div>`;
    markedInfoEl.textContent = "";
    return;
  }
  const html = items
    .map((it, i) => {
      const order = marked.indexOf(it.id);
      const cls = ["row", i === cursor ? "cur" : "", order >= 0 ? "marked" : ""].join(" ");
      const num = order >= 0 ? `${order + 1}` : i < 9 ? `${i + 1}` : "";
      let main: string;
      if (it.kind === "image") {
        const ocr = it.preview ? oneLine(it.preview).slice(0, 80) : it.ocrDone ? "" : "文字を読み取り中…";
        main = `<img class="thumb" src="${it.thumb ?? ""}" alt="">
          <div class="line2">画像 ${it.width}×${it.height}${ocr ? " ・ " + esc(ocr) : ""}</div>`;
      } else {
        main = `<div class="line1">${esc(oneLine(it.preview).slice(0, 200))}</div>`;
      }
      const sub = [it.sourceApp, ago(it.usedAt)].filter(Boolean).join(" ・ ");
      return `<div class="${cls}" data-i="${i}">
        <div class="num">${num}</div>
        <div class="main">${main}${it.kind === "text" ? `<div class="line2">${esc(sub)}</div>` : ""}</div>
        <div>${it.pinned ? '<span class="tag pin">ピン</span>' : ""}</div>
      </div>`;
    })
    .join("");
  listEl.innerHTML = html;
  markedInfoEl.textContent = marked.length ? `${marked.length}件を選択中（Enter でまとめて貼り付け）` : "";
  scrollToCursor();
}

function scrollToCursor() {
  const row = listEl.querySelector<HTMLElement>(`.row[data-i="${cursor}"]`);
  row?.scrollIntoView({ block: "nearest" });
}

let previewSeq = 0;
async function renderPreview() {
  const it = items[cursor];
  const seq = ++previewSeq;
  if (!it) {
    previewEl.innerHTML = "";
    return;
  }
  const meta = [
    it.sourceApp ? `コピー元: ${esc(it.sourceApp)}` : "",
    `最初: ${fullTime(it.createdAt)}`,
    it.usedAt !== it.createdAt ? `最近: ${fullTime(it.usedAt)}` : "",
    it.kind === "text" ? `${it.charCount}文字` : `${it.width}×${it.height}`,
  ]
    .filter(Boolean)
    .map((m) => `<span>${m}</span>`)
    .join("");
  const actions = `<div class="actions">
      <button class="btn primary" data-act="paste">貼り付け</button>
      <button class="btn" data-act="copy">コピーだけ</button>
      <button class="btn" data-act="pin">${it.pinned ? "ピンを外す" : "ピン留め"}</button>
      ${it.kind === "text" ? '<button class="btn" data-act="snip">よく使う文に登録</button>' : ""}
      <button class="btn danger" data-act="delete">削除</button>
    </div>`;
  if (it.kind === "image") {
    const ocrPart = it.preview
      ? `<div class="pv-label">読み取った文字</div><pre class="pv-text">${esc(it.preview)}</pre>`
      : it.ocrDone
        ? `<div class="pv-label">読み取った文字</div><div class="pv-meta">文字は見つかりませんでした</div>`
        : `<div class="pv-meta"><span class="spin"></span>文字を読み取り中…</div>`;
    previewEl.innerHTML = `${actions}<div class="pv-meta">${meta}</div><img class="pv-img" id="pvImg" src="${it.thumb ?? ""}" alt="">${ocrPart}`;
    const full = await invoke<string | null>("get_image", { id: it.id });
    if (seq === previewSeq && full) {
      const img = document.getElementById("pvImg") as HTMLImageElement | null;
      if (img) img.src = full;
    }
  } else {
    previewEl.innerHTML = `${actions}<div class="pv-meta">${meta}</div><pre class="pv-text" id="pvText">${esc(it.preview)}</pre>`;
    if (it.charCount > it.preview.length) {
      const full = await invoke<string | null>("get_full_text", { id: it.id });
      if (seq === previewSeq && full) {
        const el = document.getElementById("pvText");
        if (el) el.textContent = full.length > 200_000 ? full.slice(0, 200_000) + "\n…（長いので途中まで表示）" : full;
      }
    }
  }
}

function renderSnippets() {
  if (tab !== "snippets") return;
  if (snippets.length === 0 && !editing) {
    listEl.innerHTML = `<div class="empty">よく使う文はまだありません<br>${MOD}+N で新しく作れます<br>履歴の文字から「よく使う文に登録」もできます</div>`;
  } else {
    listEl.innerHTML = snippets
      .map(
        (s, i) => `<div class="row ${i === snippetCursor && !editing ? "cur" : ""}" data-i="${i}">
          <div class="num">${i < 9 ? i + 1 : ""}</div>
          <div class="main"><div class="line1">${esc(s.title)}</div><div class="line2">${esc(oneLine(s.body).slice(0, 120))}</div></div>
          <div></div></div>`,
      )
      .join("");
    listEl.querySelector<HTMLElement>(`.row[data-i="${snippetCursor}"]`)?.scrollIntoView({ block: "nearest" });
  }
  renderSnippetEditor();
}

function renderSnippetEditor() {
  const s = snippets[snippetCursor];
  if (editing) {
    previewEl.innerHTML = `
      <div class="field"><label for="snTitle">名前</label>
        <input type="text" id="snTitle" value="${esc(editing.title)}" placeholder="空なら本文の1行目"></div>
      <div class="field" style="flex:1"><label for="snBody">本文</label>
        <textarea id="snBody" style="min-height:180px">${esc(editing.body)}</textarea></div>
      <div class="actions">
        <button class="btn primary" data-act="snSave">保存（${MOD}+S）</button>
        <button class="btn" data-act="snCancel">やめる（Esc）</button>
      </div><div class="msg" id="snMsg"></div>`;
    setTimeout(() => ($<HTMLTextAreaElement>(editing!.id === null && !editing!.body ? "snTitle" : "snBody")).focus(), 0);
    return;
  }
  if (!s) {
    previewEl.innerHTML = `<div class="actions"><button class="btn primary" data-act="snNew">新しく作る</button></div>`;
    return;
  }
  previewEl.innerHTML = `
    <div class="actions">
      <button class="btn primary" data-act="snPaste">貼り付け</button>
      <button class="btn" data-act="snEdit">直す（${MOD}+E）</button>
      <button class="btn" data-act="snNew">新しく作る（${MOD}+N）</button>
      <button class="btn danger" data-act="snDelete">削除</button>
    </div>
    <div class="pv-label">${esc(s.title)}</div>
    <pre class="pv-text">${esc(s.body)}</pre>`;
}

function renderStatus() {
  if (!status) return;
  const parts: string[] = [];
  if (status.ocrPending > 0) {
    if (!ocrStartedAt) ocrStartedAt = Date.now();
    const sec = Math.floor((Date.now() - ocrStartedAt) / 1000);
    parts.push(
      `<span class="spin"></span><span>画像の文字を読み取り中（残り${status.ocrPending}件・${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, "0")}）</span>`,
    );
  } else {
    ocrStartedAt = 0;
  }
  if (status.paused) parts.push(`<span class="paused">記録を一時停止中</span>`);
  parts.push(`<span>履歴 ${status.count}件</span>`);
  statusEl.innerHTML = parts.join("");
}

function renderHints() {
  const k = (s: string) => `<b>${s}</b>`;
  if (tab === "settings") hintsEl.innerHTML = `${k("Esc")} 閉じる`;
  else if (tab === "snippets")
    hintsEl.innerHTML = `${k("Enter")} 貼り付け　${k(MOD + "+N")} 新規　${k(MOD + "+E")} 直す　${k("Esc")} 閉じる`;
  else
    hintsEl.innerHTML = `${k("Enter")} 貼り付け　${k("Tab")} 複数選択　${k(MOD + "+P")} ピン　${k(MOD + "+D")} 削除　${k(MOD + "+Enter")} コピーだけ　${k("Esc")} 閉じる`;
}

// 読み取り中は経過時間を毎秒更新する
setInterval(() => {
  if (status && status.ocrPending > 0) renderStatus();
}, 1000);

// ---- 操作 ----

function selectedIds(): number[] {
  if (marked.length) return [...marked];
  const it = items[cursor];
  return it ? [it.id] : [];
}

async function pasteSelected(copyOnly = false) {
  const ids = selectedIds();
  if (!ids.length) return;
  marked = [];
  await invoke(copyOnly ? "copy_items" : "paste_items", { ids });
}

async function togglePin() {
  const it = items[cursor];
  if (!it) return;
  await invoke("set_pinned", { id: it.id, pinned: !it.pinned });
  await loadItems(it.id);
}

async function deleteCurrent() {
  const it = items[cursor];
  if (!it) return;
  await invoke("delete_item", { id: it.id });
  const next = items[cursor + 1] ?? items[cursor - 1];
  await loadItems(next?.id);
}

function toggleMark(i = cursor) {
  const it = items[i];
  if (!it) return;
  const at = marked.indexOf(it.id);
  if (at >= 0) marked.splice(at, 1);
  else marked.push(it.id);
  renderList();
}

function move(delta: number, extend = false) {
  if (tab === "snippets") {
    if (!snippets.length) return;
    snippetCursor = Math.max(0, Math.min(snippets.length - 1, snippetCursor + delta));
    renderSnippets();
    return;
  }
  if (!items.length) return;
  if (extend && !marked.includes(items[cursor].id)) marked.push(items[cursor].id);
  cursor = Math.max(0, Math.min(items.length - 1, cursor + delta));
  if (extend && !marked.includes(items[cursor].id)) marked.push(items[cursor].id);
  renderList();
  renderPreview();
}

async function setTab(t: Tab) {
  tab = t;
  editing = null;
  marked = [];
  renderTabs();
  if (t === "settings") {
    await renderSettings();
  } else if (t === "snippets") {
    await loadSnippets();
  } else {
    await loadItems();
  }
  if (t !== "settings") searchEl.focus();
}

async function saveSnippet() {
  if (!editing) return;
  const title = $<HTMLInputElement>("snTitle").value;
  const body = $<HTMLTextAreaElement>("snBody").value;
  try {
    const id = await invoke<number>("save_snippet", { id: editing.id, title, body });
    editing = null;
    await loadSnippets();
    const idx = snippets.findIndex((s) => s.id === id);
    if (idx >= 0) snippetCursor = idx;
    renderSnippets();
    searchEl.focus();
  } catch (e) {
    const m = document.getElementById("snMsg");
    if (m) {
      m.className = "msg err";
      m.textContent = String(e);
    }
  }
}

function startNewSnippet(body = "") {
  editing = { id: null, title: "", body };
  renderSnippets();
}

let deleteArmed = 0;
async function onAction(act: string, btn: HTMLElement) {
  const s = snippets[snippetCursor];
  switch (act) {
    case "paste":
      return pasteSelected(false);
    case "copy":
      return pasteSelected(true);
    case "pin":
      return togglePin();
    case "delete":
      return deleteCurrent();
    case "snip": {
      const it = items[cursor];
      if (!it) return;
      const full = (await invoke<string | null>("get_full_text", { id: it.id })) ?? it.preview;
      await setTab("snippets");
      return startNewSnippet(full);
    }
    case "snPaste":
      if (s) await invoke("paste_snippet", { id: s.id });
      return;
    case "snEdit":
      if (s) {
        editing = { id: s.id, title: s.title, body: s.body };
        renderSnippets();
      }
      return;
    case "snNew":
      return startNewSnippet();
    case "snSave":
      return saveSnippet();
    case "snCancel":
      editing = null;
      renderSnippets();
      searchEl.focus();
      return;
    case "snDelete":
      if (!s) return;
      if (Date.now() - deleteArmed > 3000) {
        deleteArmed = Date.now();
        btn.classList.add("armed");
        btn.textContent = "もう一度押すと削除";
        return;
      }
      deleteArmed = 0;
      await invoke("delete_snippet", { id: s.id });
      return loadSnippets();
  }
}

// ---- 設定 ----

const SEPARATORS: [string, string][] = [
  ["newline", "改行"],
  ["space", "空白"],
  ["tab", "タブ"],
  ["none", "なし（そのままつなぐ）"],
];

async function renderSettings() {
  const s = await invoke<Settings>("get_settings");
  await refreshStatus();
  const st = status!;
  settingsEl.innerHTML = `<div class="settings">
    <div class="settings-grid">
      <div>
        <h3>呼び出し</h3>
        <div class="field">
          <label for="hotkey">一覧を出すキー</label>
          <input type="text" id="hotkey" class="hotkey" readonly value="${esc(s.hotkey)}">
          <span class="help">ここを押してから、使いたいキーの組み合わせを押します</span>
        </div>
        <label class="check"><input type="checkbox" id="autostart" ${s.autostart ? "checked" : ""}>パソコンを起動したら自動で始める</label>

        <h3>残すもの</h3>
        <div class="field">
          <label for="maxItems">残しておく件数（ピン留めは数えません）</label>
          <input type="number" id="maxItems" min="10" max="100000" value="${s.maxItems}">
        </div>
        <label class="check"><input type="checkbox" id="captureImages" ${s.captureImages ? "checked" : ""}>画像も残す</label>
        <label class="check"><input type="checkbox" id="ocrEnabled" ${s.ocrEnabled ? "checked" : ""} ${st.ocrSupported ? "" : "disabled"}>画像の中の文字を読み取って探せるようにする${
          st.ocrSupported ? "" : "（この環境では使えません）"
        }</label>
        <label class="check"><input type="checkbox" id="paused" ${st.paused ? "checked" : ""}>記録を一時停止する</label>

        <h3>まとめて貼り付け</h3>
        <div class="field">
          <label for="joinSeparator">文字をまとめるときの区切り</label>
          <select id="joinSeparator">${SEPARATORS.map(([v, l]) => `<option value="${v}" ${s.joinSeparator === v ? "selected" : ""}>${l}</option>`).join("")}</select>
          <span class="help">画像が混ざるときは、1件ずつ順に貼り付けます</span>
        </div>
      </div>
      <div>
        <h3>パスワードなど</h3>
        <label class="check"><input type="checkbox" id="ignoreConcealed" ${s.ignoreConcealed ? "checked" : ""}>パスワード管理アプリが「残さないで」と印を付けたコピーは保存しない</label>
        <div class="field">
          <label for="excludedApps">このアプリからのコピーは保存しない（1行に1つ）</label>
          <textarea id="excludedApps" rows="8">${esc(s.excludedApps.join("\n"))}</textarea>
          <span class="help">アプリの実行ファイル名（.exe は省略可）。履歴の「コピー元」に出る名前を書けば確実です</span>
        </div>
        <h3>データ</h3>
        <div class="field">
          <span class="help">履歴はこのパソコンの中だけに保存し、外には送りません。<br>保存場所: ${esc(st.dataDir)}<br>版: ${esc(st.version)}（${esc(st.platform)}）</span>
        </div>
        <div class="actions"><button class="btn danger" id="clearAll">ピン留め以外の履歴を全部消す</button></div>
      </div>
    </div>
    <div class="actions" style="margin-top:14px"><button class="btn primary" id="saveSettings">保存</button></div>
    <div class="msg" id="settingsMsg"></div>
  </div>`;

  const hk = $<HTMLInputElement>("hotkey");
  let capturing = false;
  hk.addEventListener("click", () => {
    capturing = true;
    hk.classList.add("capturing");
    hk.value = "キーを押してください…";
  });
  hk.addEventListener("blur", () => {
    if (capturing) {
      capturing = false;
      hk.classList.remove("capturing");
      hk.value = s.hotkey;
    }
  });
  hk.addEventListener("keydown", (e) => {
    if (!capturing) return;
    e.preventDefault();
    e.stopPropagation();
    const combo = comboFromEvent(e);
    if (!combo) return;
    s.hotkey = combo;
    hk.value = combo;
    capturing = false;
    hk.classList.remove("capturing");
  });

  $<HTMLInputElement>("paused").addEventListener("change", async (e) => {
    await invoke("set_paused_cmd", { paused: (e.target as HTMLInputElement).checked });
    await refreshStatus();
  });

  let armed = 0;
  $("clearAll").addEventListener("click", async (e) => {
    const b = e.currentTarget as HTMLButtonElement;
    if (Date.now() - armed > 3000) {
      armed = Date.now();
      b.classList.add("armed");
      b.textContent = "もう一度押すと消します";
      return;
    }
    const n = await invoke<number>("clear_history");
    b.classList.remove("armed");
    b.textContent = "ピン留め以外の履歴を全部消す";
    showSettingsMsg(`${n}件消しました`, true);
    await refreshStatus();
  });

  $("saveSettings").addEventListener("click", async () => {
    const next: Settings = {
      hotkey: s.hotkey,
      maxItems: Number($<HTMLInputElement>("maxItems").value) || 1000,
      captureImages: $<HTMLInputElement>("captureImages").checked,
      ocrEnabled: $<HTMLInputElement>("ocrEnabled").checked,
      ignoreConcealed: $<HTMLInputElement>("ignoreConcealed").checked,
      excludedApps: $<HTMLTextAreaElement>("excludedApps").value.split(/\r?\n/),
      autostart: $<HTMLInputElement>("autostart").checked,
      joinSeparator: $<HTMLSelectElement>("joinSeparator").value,
    };
    try {
      const saved = await invoke<Settings>("save_settings", { settings: next });
      Object.assign(s, saved);
      hk.value = saved.hotkey;
      showSettingsMsg("保存しました", true);
      await refreshStatus();
    } catch (e) {
      showSettingsMsg(String(e), false);
    }
  });
}

function showSettingsMsg(text: string, ok: boolean) {
  const m = document.getElementById("settingsMsg");
  if (!m) return;
  m.className = `msg ${ok ? "ok" : "err"}`;
  m.textContent = text;
}

/** キー入力を "Ctrl+Alt+V" の形にする。修飾キーなしは F キーだけ許す */
function comboFromEvent(e: KeyboardEvent): string | null {
  const code = e.code;
  if (/^(Control|Shift|Alt|Meta|OS)/.test(code) || code === "") return null;
  let key: string | null = null;
  if (/^Key[A-Z]$/.test(code)) key = code.slice(3);
  else if (/^Digit\d$/.test(code)) key = code.slice(5);
  else if (/^F\d{1,2}$/.test(code)) key = code;
  else if (["Space", "Backquote", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Comma", "Period", "Slash", "Insert", "Home", "End", "PageUp", "PageDown"].includes(code)) key = code;
  if (!key) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push(isMac ? "Cmd" : "Super");
  if (!mods.length && !/^F\d/.test(key)) return null;
  return [...mods, key].join("+");
}

// ---- 入力 ----

let searchTimer = 0;
searchEl.addEventListener("input", () => {
  clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => {
    query = searchEl.value;
    if (tab === "snippets") loadSnippets();
    else loadItems();
  }, 90);
});

document.addEventListener("keydown", async (e) => {
  const mod = isMac ? e.metaKey : e.ctrlKey;
  const target = e.target as HTMLElement;
  const inEditor = target.tagName === "TEXTAREA" || (target.tagName === "INPUT" && target !== searchEl) || target.tagName === "SELECT";

  if (e.key === "Escape") {
    e.preventDefault();
    if (editing) {
      editing = null;
      renderSnippets();
      searchEl.focus();
    } else if (searchEl.value && tab !== "settings") {
      searchEl.value = "";
      query = "";
      tab === "snippets" ? loadSnippets() : loadItems();
    } else if (marked.length) {
      marked = [];
      renderList();
    } else {
      invoke("hide_window");
    }
    return;
  }
  if (mod && e.key === "Tab") {
    e.preventDefault();
    const order: Tab[] = ["history", "pinned", "snippets", "settings"];
    const next = order[(order.indexOf(tab) + (e.shiftKey ? order.length - 1 : 1)) % order.length];
    setTab(next);
    return;
  }

  if (tab === "snippets") {
    if (editing) {
      if (mod && e.key.toLowerCase() === "s") {
        e.preventDefault();
        saveSnippet();
      }
      return;
    }
    if (mod && e.key.toLowerCase() === "n") {
      e.preventDefault();
      return startNewSnippet();
    }
    if (mod && e.key.toLowerCase() === "e") {
      e.preventDefault();
      return onAction("snEdit", target);
    }
  }
  if (inEditor || tab === "settings") return;

  switch (e.key) {
    case "ArrowDown":
      e.preventDefault();
      return move(1, e.shiftKey);
    case "ArrowUp":
      e.preventDefault();
      return move(-1, e.shiftKey);
    case "PageDown":
      e.preventDefault();
      return move(8);
    case "PageUp":
      e.preventDefault();
      return move(-8);
    case "Enter":
      e.preventDefault();
      if (e.isComposing) return;
      if (tab === "snippets") {
        const s = snippets[snippetCursor];
        if (s) await invoke("paste_snippet", { id: s.id });
        return;
      }
      return pasteSelected(mod);
    case "Tab":
      if (tab === "snippets") return;
      e.preventDefault();
      toggleMark();
      return move(1);
  }
  if (mod && /^[1-9]$/.test(e.key)) {
    e.preventDefault();
    const n = Number(e.key) - 1;
    if (tab === "snippets") {
      const s = snippets[n];
      if (s) await invoke("paste_snippet", { id: s.id });
    } else if (items[n]) {
      marked = [];
      await invoke("paste_items", { ids: [items[n].id] });
    }
    return;
  }
  if (tab !== "snippets" && mod && e.key.toLowerCase() === "p") {
    e.preventDefault();
    return togglePin();
  }
  if (tab !== "snippets" && mod && e.key.toLowerCase() === "d") {
    e.preventDefault();
    return deleteCurrent();
  }
});

listEl.addEventListener("click", (e) => {
  const row = (e.target as HTMLElement).closest<HTMLElement>(".row");
  if (!row) return;
  const i = Number(row.dataset.i);
  if (tab === "snippets") {
    editing = null;
    snippetCursor = i;
    renderSnippets();
    return;
  }
  if (e.ctrlKey || e.metaKey) {
    toggleMark(i);
  } else if (e.shiftKey) {
    const [a, b] = [Math.min(cursor, i), Math.max(cursor, i)];
    for (let k = a; k <= b; k++) if (!marked.includes(items[k].id)) marked.push(items[k].id);
  }
  cursor = i;
  renderList();
  renderPreview();
  searchEl.focus();
});

listEl.addEventListener("dblclick", async (e) => {
  const row = (e.target as HTMLElement).closest<HTMLElement>(".row");
  if (!row) return;
  if (tab === "snippets") {
    const s = snippets[Number(row.dataset.i)];
    if (s) await invoke("paste_snippet", { id: s.id });
    return;
  }
  cursor = Number(row.dataset.i);
  marked = [];
  pasteSelected(false);
});

previewEl.addEventListener("click", (e) => {
  const btn = (e.target as HTMLElement).closest<HTMLElement>("[data-act]");
  if (btn) onAction(btn.dataset.act!, btn);
});

$("tabs").addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>(".tab");
  if (b) setTab(b.dataset.tab as Tab);
});

filtersEl.addEventListener("click", (e) => {
  const b = (e.target as HTMLElement).closest<HTMLButtonElement>(".chip");
  if (!b) return;
  filter = b.dataset.filter as Filter;
  renderTabs();
  loadItems();
  searchEl.focus();
});

// ---- 本体からの知らせ ----

listen<string>("clipshelf://changed", async () => {
  await refreshStatus();
  if (tab === "history" || tab === "pinned") {
    const cur = items[cursor]?.id;
    await loadItems(cur);
  }
});

listen<string>("clipshelf://shown", async (e) => {
  const t = (e.payload as Tab) || "history";
  searchEl.value = "";
  query = "";
  filter = "all";
  await setTab(t);
  await refreshStatus();
  cursor = 0;
  if (t !== "settings") searchEl.focus();
});

// 最初の表示
renderTabs();
loadItems();
refreshStatus();
