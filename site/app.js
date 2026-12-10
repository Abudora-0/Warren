// Demo data. Every repo here is made up.
const INITIAL = () => [
  {
    id: "orchard-api", owner: "mira-dev", name: "orchard-api", status: "sync", size: "md",
    path: "C:\\code\\orchard-api", branch: "main", note: "clean", changes: [],
    says: "Everything is committed and pushed.",
    commits: [
      { h: "c2e7a90", m: "Cache the produce lookup", t: "2 days ago" },
      { h: "5d1b3f4", m: "Add health check route", t: "last week" },
      { h: "e08a6c1", m: "Set up the project", t: "last month" },
    ],
  },
  {
    id: "recipe-box", owner: "mira-dev", name: "recipe-box", status: "attention", size: "lg",
    path: "C:\\code\\recipe-box", branch: "main", note: "3 changes",
    changes: ["src/search.ts", "src/Recipe.tsx", "notes.md"],
    says: "3 files have uncommitted changes.",
    commits: [
      { h: "3f9a1c2", m: "Add tag filter", t: "today" },
      { h: "b07de41", m: "Fix empty search state", t: "yesterday" },
      { h: "91c5a08", m: "Start the recipe list", t: "last week" },
    ],
  },
  {
    id: "pixel-garden", owner: "mira-dev", name: "pixel-garden", status: "attention", size: "md",
    path: "C:\\code\\pixel-garden", branch: "main", note: "2 to push", changes: [],
    says: "2 commits are not pushed to the remote yet.",
    commits: [
      { h: "7ab4e19", m: "Animate the sprout", t: "3 days ago" },
      { h: "d3c0582", m: "Draw the watering can", t: "3 days ago" },
      { h: "0f6e2b7", m: "Add the tile grid", t: "last week" },
    ],
  },
  {
    id: "lantern-docs", owner: "lantern-labs", name: "lantern-docs", status: "sync", size: "md",
    path: "C:\\code\\work\\lantern-docs", branch: "main", note: "clean", changes: [],
    says: "Everything is committed and pushed.",
    commits: [
      { h: "a91f0d3", m: "Rewrite the install guide", t: "last week" },
      { h: "46be8c2", m: "Fix broken sidebar links", t: "2 weeks ago" },
      { h: "1c7d95e", m: "Move to the new docs layout", t: "last month" },
    ],
  },
  {
    id: "ledger-cli", owner: "lantern-labs", name: "ledger-cli", status: "sync", size: "md",
    path: "C:\\code\\work\\ledger-cli", branch: "develop", note: "clean", changes: [],
    says: "Everything is committed and pushed.",
    commits: [
      { h: "e5a2b60", m: "Parse dates without a year", t: "2 weeks ago" },
      { h: "88d4f1a", m: "Add the export command", t: "last month" },
      { h: "2b9c7d3", m: "First working version", t: "2 months ago" },
    ],
  },
  {
    id: "tide-tables", owner: "lantern-labs", name: "tide-tables", status: "attention", size: "md",
    path: "C:\\code\\work\\tide-tables", branch: "main", note: "4 behind", changes: [],
    says: "The remote has 4 commits you don't have yet.",
    commits: [
      { h: "f40c7e8", m: "Round tide heights", t: "last month" },
      { h: "6a1d3b9", m: "Add the harbour list", t: "last month" },
      { h: "b2e8095", m: "Start the project", t: "2 months ago" },
    ],
  },
  {
    id: "dotfiles", owner: "No remote", name: "dotfiles", status: "local", size: "md",
    path: "C:\\Users\\mira\\dotfiles", branch: "main", note: "local only", changes: [],
    says: "This repo has no remote. Its history lives only on this PC.",
    commits: [
      { h: "9d3f2a6", m: "Tidy the shell aliases", t: "last week" },
      { h: "c80b4e1", m: "Add the editor settings", t: "last month" },
      { h: "37e1d5c", m: "Initial commit", t: "last year" },
    ],
  },
  {
    id: "scratch-notes", owner: "No remote", name: "scratch-notes", status: "local", size: "md",
    path: "C:\\code\\scratch-notes", branch: "main", note: "local only", changes: [],
    says: "This repo has no remote. Its history lives only on this PC.",
    commits: [
      { h: "1e9a7c4", m: "Notes on the parser idea", t: "2 weeks ago" },
      { h: "d6f0b38", m: "Initial commit", t: "2 months ago" },
    ],
  },
  {
    id: "old-site", owner: "No remote", name: "old-site", status: "failed", size: "md",
    path: "D:\\backup\\old-site", branch: "", note: "unreadable", changes: [],
    says: "Git can't read this folder. It reports dubious ownership.",
    commits: [],
  },
];

const STATUS = {
  sync: "In sync",
  attention: "Needs attention",
  failed: "Failed",
  local: "Local only",
};

let repos = INITIAL();
let selected = "recipe-box";
let message = "";

const $ = (sel) => document.querySelector(sel);
const el = (tag, cls, text) => {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
};
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

function renderCount() {
  const need = repos.filter((r) => r.status === "attention").length;
  const tail = need === 0 ? "all in sync" : `${need} ${need === 1 ? "needs" : "need"} attention`;
  $("#map-count").textContent = `${plural(repos.length, "repo", "repos")}, ${tail}`;
}

function renderMap(animate) {
  const root = $("#map-groups");
  root.classList.toggle("intro", animate);
  root.replaceChildren();
  const owners = [...new Set(repos.map((r) => r.owner))];
  let i = 0;
  owners.forEach((owner, g) => {
    const group = repos.filter((r) => r.owner === owner);
    const tunnel = el("div", "tunnel");
    tunnel.style.setProperty("--g", g);
    const head = el("h3", "tunnel__owner", owner);
    head.append(el("span", "tunnel__count", plural(group.length, "repo", "repos")));
    const line = el("ul", "tunnel__line");
    for (const r of group) {
      const li = el("li");
      const btn = el("button", `node node--${r.size}`);
      btn.type = "button";
      btn.dataset.id = r.id;
      btn.setAttribute("aria-pressed", String(r.id === selected));
      btn.setAttribute("aria-label", `${r.name}, ${STATUS[r.status]}, ${r.note}`);
      const disc = el("span", "node__disc");
      const circle = el("span", `node__circle fill--${r.status}`);
      if (animate) circle.style.setProperty("--i", i);
      i += 1;
      disc.append(circle);
      btn.append(disc, el("span", "node__name", r.name), el("span", "node__note", r.note));
      li.append(btn);
      line.append(li);
    }
    tunnel.append(head, line);
    root.append(tunnel);
  });
  renderCount();
}

function renderPanel() {
  const r = repos.find((x) => x.id === selected);
  const panel = $("#panel");
  panel.replaceChildren();
  if (!r) return;

  panel.append(el("h3", "panel__name", r.name), el("p", "panel__path mono", r.path));

  const chips = el("div", "chips");
  if (r.branch) chips.append(el("span", "chip chip--mono", r.branch));
  const status = el("span", "chip");
  status.append(el("span", `dot fill--${r.status}`), document.createTextNode(STATUS[r.status]));
  chips.append(status);
  panel.append(chips, el("p", "panel__says", r.says));

  if (r.changes.length > 0) {
    const form = el("div", "panel__commit");
    const input = el("input", "field");
    input.type = "text";
    input.id = "panel-msg";
    input.value = "Update recipe search";
    input.setAttribute("aria-label", "Commit message");
    const btn = el("button", "btn btn--cta", `Commit all ${r.changes.length} files`);
    btn.type = "button";
    btn.id = "panel-commit";
    form.append(input, btn);
    panel.append(form);
  }

  if (message) {
    const toast = el("p", "toast", message);
    toast.setAttribute("role", "status");
    panel.append(toast);
  }

  if (r.commits.length > 0 || r.changes.length > 0) {
    panel.append(el("h4", "panel__sub", "History"));
    const list = el("ol", "timeline");
    if (r.changes.length > 0) {
      list.append(row("dirty", "Uncommitted changes", plural(r.changes.length, "file", "files")));
    }
    r.commits.forEach((c, idx) => {
      list.append(row(idx === 0 ? "head" : "", c.m, `${c.h}, ${c.t}`, idx === 0, true));
    });
    panel.append(list);
  }
}

function row(kind, msg, meta, head, mono) {
  const li = el("li");
  li.append(el("span", kind ? `tl__node tl__node--${kind}` : "tl__node"));
  const body = el("div");
  const line = el("p", "tl__msg", msg);
  if (head) line.append(el("span", "tl__tag", "HEAD"));
  body.append(line, el("p", mono ? "tl__meta mono" : "tl__meta", meta));
  li.append(body);
  return li;
}

function select(id) {
  selected = id;
  message = "";
  for (const b of document.querySelectorAll(".node")) {
    b.setAttribute("aria-pressed", String(b.dataset.id === id));
  }
  renderPanel();
}

function commit() {
  const r = repos.find((x) => x.id === selected);
  const text = ($("#panel-msg")?.value || "").trim();
  if (!r || r.changes.length === 0) return;
  if (!text) {
    $("#panel-msg").focus();
    return;
  }
  const hash = "8c41d07";
  r.commits.unshift({ h: hash, m: text, t: "just now" });
  r.changes = [];
  r.status = "sync";
  r.note = "clean";
  r.says = "Everything is committed and pushed.";
  message = `Committed ${hash}: ${text}`;
  renderMap(false);
  renderPanel();
  document.querySelector(`.node[data-id="${r.id}"]`)?.focus();
}

$("#map-groups").addEventListener("click", (e) => {
  const btn = e.target.closest(".node");
  if (btn) select(btn.dataset.id);
});
$("#panel").addEventListener("click", (e) => {
  if (e.target.id === "panel-commit") commit();
});
$("#panel").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.id === "panel-msg") commit();
});
$("#reset-demo").addEventListener("click", () => {
  repos = INITIAL();
  selected = "recipe-box";
  message = "";
  renderMap(false);
  renderPanel();
});

renderMap(true);
renderPanel();

// Commit vignette: the button names what it will do.
const ticks = [...document.querySelectorAll("#files .tick")];
const filesBtn = $("#files-btn");
function renderFilesBtn() {
  const n = ticks.filter((t) => t.checked).length;
  filesBtn.textContent = n === 0 ? `Commit all ${ticks.length} files` : `Commit ${plural(n, "file", "files")}`;
}
ticks.forEach((t) => t.addEventListener("change", renderFilesBtn));
renderFilesBtn();
filesBtn.addEventListener("click", () => {
  const n = ticks.filter((t) => t.checked).length || ticks.length;
  filesBtn.textContent = `Committed ${plural(n, "file", "files")}`;
  setTimeout(renderFilesBtn, 1600);
});

// Reword vignette: strip the trailer, then undo it.
const trailer = $("#msg-trailer");
const msgBtn = $("#msg-btn");
const msgNote = $("#msg-note");
let stripped = false;
msgBtn.addEventListener("click", () => {
  stripped = !stripped;
  trailer.hidden = stripped;
  msgBtn.textContent = stripped ? "Undo" : "Strip trailers";
  msgNote.textContent = stripped ? "Trailer removed. A backup was saved first." : "1 trailer line found.";
});

// Init vignette: the command list follows the choices.
const pick = (id) => document.querySelector(`#${id} [aria-pressed="true"]`).textContent;
function renderCmds() {
  const tpl = pick("tpl");
  const branch = pick("branch");
  const list = $("#cmds");
  list.replaceChildren();
  const lines = [`git init -b ${branch}`];
  if (tpl !== "None") lines.push(`# writes .gitignore for ${tpl}`);
  lines.push("git add .", 'git commit -m "Initial commit"');
  for (const line of lines) {
    const li = el("li", line.startsWith("#") ? "cmd-note" : "", line);
    list.append(li);
  }
}
for (const id of ["tpl", "branch"]) {
  $(`#${id}`).addEventListener("click", (e) => {
    const btn = e.target.closest(".pill");
    if (!btn) return;
    for (const p of $(`#${id}`).children) p.setAttribute("aria-pressed", String(p === btn));
    renderCmds();
  });
}
renderCmds();

// Header gets a surface once the page moves.
const bar = $("#bar");
const stick = () => bar.classList.toggle("bar--stuck", window.scrollY > 8);
window.addEventListener("scroll", stick, { passive: true });
stick();

// GitHub vignette: run the failed job again and watch it pass.
const ciBtn = $("#ci-btn");
const ciLog = $("#ci-log");
const failedLog = ciLog.innerHTML;

function setCi(fill, label, title, note) {
  $("#ci-chip").replaceChildren(el("span", `dot ${fill}`), document.createTextNode(label));
  $("#ci-notice-title").textContent = title;
  $("#ci-note").textContent = note;
}

function failCi() {
  setCi("fill--failed", "CI failing", "Checks failed on pixel-garden", "The end of the job's log.");
  ciLog.classList.remove("log--ok");
  ciLog.innerHTML = failedLog;
  ciBtn.textContent = "Run failed jobs again";
}

function passCi() {
  setCi("fill--sync", "CI passing", "Checks passed on pixel-garden", "All checks passed.");
  ciLog.classList.add("log--ok");
  ciLog.textContent = "> npm test\nPASS src/garden.test.ts\n  12 tiles, 12 expected";
  ciBtn.textContent = "Reset";
  ciBtn.disabled = false;
}

ciBtn.addEventListener("click", () => {
  if (ciBtn.textContent === "Reset") return failCi();
  ciBtn.disabled = true;
  setCi("dot--running", "CI running", "Checks running on pixel-garden", "Waiting for GitHub.");
  ciLog.textContent = "> npm test\nRunning...";
  setTimeout(passCi, 1800);
});
