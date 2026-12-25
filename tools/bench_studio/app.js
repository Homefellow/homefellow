// Dedicated internal Homefellow Bench Studio application.
// Manages BOTH Public (bench/suites/*) and Private Held-Out (bench-private/suites/*)
// suites, households, questions, rubrics, and real Homefellow Core Store tool probes.

const esc = (s) =>
  String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

const savedModel = (() => {
  try {
    return JSON.parse(localStorage.getItem("hf_bench_model_cfg") || "{}");
  } catch {
    return {};
  }
})();

function persistModelCfg() {
  try {
    localStorage.setItem(
      "hf_bench_model_cfg",
      JSON.stringify({
        catalogId: state.selectedCatalogId,
        model: state.modelName,
        url: state.modelUrl,
        gguf: state.modelGguf,
        tier: state.modelTier,
        sizeMb: state.modelSizeMb,
        autoAdvance: state.autoAdvance,
      }),
    );
  } catch {
    // ignore storage quota errors
  }
}

const state = {
  suiteKey: "",
  visibility: "public",
  suites: [],
  suite: null,
  harness: null,
  results: [],
  tools: [],
  catalogModels: [],
  view: "questions",
  // Model runner config (persisted locally in browser)
  selectedCatalogId: savedModel.catalogId || "",
  modelName: savedModel.model || "",
  modelUrl: savedModel.url || "http://127.0.0.1:11434",
  modelGguf: savedModel.gguf || "",
  modelTier: savedModel.tier || "phone",
  modelSizeMb: savedModel.sizeMb || "",
  dlPollTimer: null,
  // Guidance sandbox
  guidanceRepoFull: "",
  guidanceRepoSmall: "",
  guidanceDraftFull: "",
  guidanceDraftSmall: "",
  useGuidanceDraft: false,
  // Questions filters
  qSearch: "",
  qHouse: "",
  qTier: "",
  qCat: "",
  qReview: "",
  autoAdvance: savedModel.autoAdvance !== false,
  selectedQid: null,
  creatingQuestion: false,
  inlineTool: "whats_on",
  inlineArgs: '{"when":"this week"}',
  inlineProbe: null,
  inlineProbeBusy: false,
  qModelResult: null,
  qModelBusy: false,
  // Families view
  selectedHouse: "",
  famTab: "entities",
  creatingFamily: false,
  // Prober view
  proberHouse: "",
  proberTool: "whats_on",
  proberArgs: '{"when":"this week"}',
  proberAsking: "",
  proberOutput: null,
  proberBusy: false,
  // Runs & Diff view
  activeJob: null,
  diffA: 0,
  diffB: 1,
  diffResult: null,
};

let toastTimer = null;
function toast(msg, isErr = false) {
  const el = document.getElementById("toast");
  if (!el) return;
  el.textContent = msg;
  el.classList.toggle("err", isErr);
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    el.hidden = true;
  }, 3600);
}

async function api(url, opts = {}) {
  const res = await fetch(url, {
    headers: { "content-type": "application/json", accept: "application/json", ...(opts.headers || {}) },
    ...opts,
  });
  const data = await res.json().catch(() => ({ ok: false, error: `HTTP ${res.status}` }));
  if (!res.ok || data.ok === false) throw new Error(data.error || `HTTP ${res.status}`);
  return data;
}

function syncSelectedCatalogModel() {
  if (!state.catalogModels.length) return;
  if (!state.selectedCatalogId) {
    const rec = state.catalogModels.find((m) => m.cached) || state.catalogModels.find((m) => m.recommended) || state.catalogModels[0];
    if (rec) state.selectedCatalogId = rec.id;
  }
  if (state.selectedCatalogId && state.selectedCatalogId !== "__custom__") {
    const m = state.catalogModels.find((x) => x.id === state.selectedCatalogId);
    if (m) {
      state.modelName = m.name;
      state.modelTier = m.tier;
      state.modelSizeMb = String(m.size_mb);
      state.modelGguf = m.cached ? m.local_path : "";
    }
  }
}

function ensureDownloadPoll() {
  const anyDownloading = state.catalogModels.some((m) => m.download?.status === "downloading");
  if (!anyDownloading) {
    if (state.dlPollTimer) {
      clearTimeout(state.dlPollTimer);
      state.dlPollTimer = null;
    }
    return;
  }
  if (state.dlPollTimer) return;
  state.dlPollTimer = setTimeout(async () => {
    state.dlPollTimer = null;
    try {
      const res = await api("/api/studio/models");
      const prevCached = new Set(state.catalogModels.filter((m) => m.cached).map((m) => m.id));
      state.catalogModels = Array.isArray(res.models) ? res.models : [];
      syncSelectedCatalogModel();
      for (const m of state.catalogModels) {
        if (m.cached && !prevCached.has(m.id)) {
          toast(`Downloaded & verified ${m.name} (${m.size_words || `${m.size_mb} MB`})`);
        } else if (m.download?.status === "error") {
          toast(`Download failed for ${m.name}: ${m.download.error}`, true);
        }
      }
      if (state.view === "questions") renderQuestionsView();
      else if (state.view === "runs") renderRunsView();
      ensureDownloadPoll();
    } catch {
      // ignore transient disconnect
    }
  }, 1500);
}

function renderCatalogPicker(prefix) {
  const isCustom = state.selectedCatalogId === "__custom__" || !state.catalogModels.length;
  const selModel = isCustom ? null : state.catalogModels.find((m) => m.id === state.selectedCatalogId) || null;
  const opts = state.catalogModels
    .map((m) => {
      const tag = m.cached
        ? "Cached"
        : m.download?.status === "downloading"
          ? `Downloading ${m.download.pct ?? 0}%`
          : `Download ~${m.size_words || `${m.size_mb} MB`}`;
      return `<option value="${esc(m.id)}" ${m.id === state.selectedCatalogId ? "selected" : ""}>${esc(m.name)} (${esc(m.tier)} · ${esc(tag)})</option>`;
    })
    .join("");
  let strip = "";
  if (selModel) {
    const dl = selModel.download;
    if (selModel.cached) {
      strip = `<div class="catalog-strip">
        <div class="catalog-row">
          <span><span class="pill ok">Cached &amp; SHA-256 verified</span> <code>${esc(selModel.file)}</code></span>
          <span class="muted">${esc(selModel.size_words || `${selModel.size_mb} MB`)} · tier: <b>${esc(selModel.tier)}</b></span>
        </div>
        ${selModel.line ? `<div class="muted">${esc(selModel.line)}</div>` : ""}
      </div>`;
    } else if (dl?.status === "downloading") {
      const pct = dl.pct ?? 0;
      const gotMb = dl.received ? (dl.received / (1024 * 1024)).toFixed(0) : "0";
      const totMb = dl.total ? (dl.total / (1024 * 1024)).toFixed(0) : String(Math.round(selModel.size_mb));
      strip = `<div class="catalog-strip">
        <div class="catalog-row">
          <span><span class="pill warn">Downloading ${pct}%</span> <span class="muted">${gotMb} / ${totMb} MB</span></span>
          <span class="muted">Verifying SHA-256 on finish…</span>
        </div>
        <div class="dl-bar"><div class="dl-fill" style="width:${pct}%"></div></div>
      </div>`;
    } else {
      const errMsg = dl?.status === "error" ? `<div class="muted" style="color:var(--bad-ink)">Last error: ${esc(dl.error || "download failed")}</div>` : "";
      strip = `<div class="catalog-strip">
        <div class="catalog-row">
          <span><span class="pill warn">Not cached locally</span> <span class="muted">${esc(selModel.size_words || `${selModel.size_mb} MB`)} · ${esc(selModel.line || "")}</span></span>
          <button type="button" class="btn btn-sm btn-primary" data-dl-model="${esc(selModel.id)}">Download &amp; Verify (${esc(selModel.size_words || `${selModel.size_mb} MB`)})</button>
        </div>
        ${errMsg}
      </div>`;
    }
  }
  return {
    isCustom,
    selModel,
    selectHtml: `<select id="${prefix}-catalog" style="flex:1.6 1 240px">${opts}<option value="__custom__" ${isCustom ? "selected" : ""}>Custom URL (Ollama / llama-server) or local .gguf…</option></select>`,
    stripHtml: strip,
  };
}

function wireCatalogPicker(prefix, rerender) {
  document.getElementById(`${prefix}-catalog`)?.addEventListener("change", (e) => {
    state.selectedCatalogId = e.target.value;
    if (state.selectedCatalogId === "__custom__") {
      state.modelGguf = "";
    } else {
      syncSelectedCatalogModel();
    }
    persistModelCfg();
    rerender();
  });

  for (const btn of document.querySelectorAll("[data-dl-model]")) {
    btn.addEventListener("click", async () => {
      const mid = btn.getAttribute("data-dl-model");
      try {
        const res = await api("/api/studio/models/download", {
          method: "POST",
          body: JSON.stringify({ model_id: mid }),
        });
        const fresh = await api("/api/studio/models");
        state.catalogModels = Array.isArray(fresh.models) ? fresh.models : [];
        syncSelectedCatalogModel();
        rerender();
        if (res.status === "cached") {
          toast("Model already cached and ready!");
        } else {
          toast("Started verified GGUF download…");
          ensureDownloadPoll();
        }
      } catch (err) {
        toast(`Download error: ${err.message}`, true);
      }
    });
  }
}

function applyState(payload) {
  state.suiteKey = payload.suite_key || "";
  state.visibility = payload.visibility || "public";
  state.suites = Array.isArray(payload.suites) ? payload.suites : [];
  state.suite = payload.suite;
  state.harness = payload.harness || null;
  state.results = Array.isArray(payload.results) ? payload.results : [];
  state.tools = Array.isArray(payload.tools) ? payload.tools : [];
  if (Array.isArray(payload.catalog_models)) {
    state.catalogModels = payload.catalog_models;
    syncSelectedCatalogModel();
    ensureDownloadPoll();
  }

  const hhIds = Object.keys(state.suite.households || {});
  if (!state.selectedHouse || !state.suite.households[state.selectedHouse]) {
    state.selectedHouse = hhIds[0] || "";
  }
  if (!state.proberHouse || !state.suite.households[state.proberHouse]) {
    state.proberHouse = hhIds[0] || "";
  }
  if (!state.selectedQid || !state.suite.questions.some((q) => q.id === state.selectedQid)) {
    state.selectedQid = state.suite.questions[0]?.id || null;
  }
  renderChrome();
}

async function loadSuite(suiteKey = "") {
  const q = suiteKey ? `?suite=${encodeURIComponent(suiteKey)}` : "";
  const data = await api(`/api/studio/state${q}`);
  state.creatingQuestion = false;
  state.creatingFamily = false;
  state.inlineProbe = null;
  state.proberOutput = null;
  applyState(data);
  renderView();
}

function renderChrome() {
  const m = state.suite.manifest;
  const qs = state.suite.questions;
  const approved = qs.filter((q) => q.review_status === "approved").length;
  const needs = qs.filter((q) => q.review_status === "needs_edit").length;
  const cut = qs.filter((q) => q.review_status === "cut").length;
  const unrev = qs.filter((q) => q.review_status === "unreviewed").length;
  const pct = qs.length ? Math.round(((approved + cut) / qs.length) * 100) : 0;

  const visBadge = document.getElementById("vis-badge");
  if (visBadge) {
    visBadge.textContent = state.visibility === "private" ? "Private Held-Out" : "Public";
    visBadge.className = `pill ${state.visibility === "private" ? "private" : "public"}`;
  }

  const sel = document.getElementById("suite-select");
  if (sel) {
    sel.innerHTML = state.suites
      .map(
        (s) =>
          `<option value="${esc(s.key)}" ${s.key === state.suiteKey ? "selected" : ""}>[${s.visibility === "private" ? "PRIVATE" : "PUBLIC"}] ${esc(s.suite_id)} (${s.questions} Q)</option>`,
      )
      .join("");
  }

  document.getElementById("cnt-q").textContent = String(qs.length);
  document.getElementById("cnt-f").textContent = String(Object.keys(state.suite.households).length);
  document.getElementById("cnt-t").textContent = String(state.tools.length);
  const gCnt = document.getElementById("cnt-g");
  if (gCnt) gCnt.textContent = state.useGuidanceDraft ? "draft" : "repo";
  document.getElementById("cnt-r").textContent = String(state.results.length);

  document.getElementById("prog-pct").textContent = `${pct}%`;
  document.getElementById("prog-fill").style.width = `${pct}%`;
  document.getElementById("prog-meta").textContent = `${approved} approved · ${needs} needs edit · ${cut} cut · ${unrev} unreviewed`;

  const hSha = state.harness?.sha256 ? state.harness.sha256.slice(0, 8) : "—";
  document.getElementById("hash-meta").textContent = `Suite ${m.suite_id} (${state.suite.suite_sha256.slice(0, 8)}) · Harness ${hSha}`;

  const pubBtn = document.getElementById("btn-publish");
  if (pubBtn) {
    if (state.visibility === "private") {
      pubBtn.disabled = true;
      pubBtn.textContent = "Private Suite (Never Published)";
    } else {
      pubBtn.disabled = false;
      pubBtn.textContent = "Export local bundle";
    }
  }

  for (const b of document.querySelectorAll(".nav-item[data-view]")) {
    if (b.getAttribute("data-view") === state.view) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  }
}

function wireSidebar() {
  document.getElementById("suite-select")?.addEventListener("change", async (e) => {
    try {
      await loadSuite(e.target.value);
      toast(`Switched to ${state.suite.manifest.suite_id}`);
    } catch (err) {
      toast(err.message, true);
    }
  });

  for (const b of document.querySelectorAll(".nav-item[data-view]")) {
    b.addEventListener("click", () => {
      state.view = b.getAttribute("data-view");
      renderChrome();
      renderView();
    });
  }

  const openSuiteModal = (vis) => {
    const dlg = document.getElementById("suite-modal");
    document.getElementById("sm-vis").value = vis;
    document.getElementById("suite-modal-title").textContent = vis === "private" ? "Create Private Held-Out Suite" : "Create Public Suite";
    document.getElementById("sm-id").value = vis === "private" ? "v0.1-heldout" : "v1.0";
    document.getElementById("sm-title").value = vis === "private" ? "Private Held-Out Suite (v0.1)" : "Homefellow Family AI Benchmark (v1.0)";
    document.getElementById("sm-note").textContent =
      vis === "private"
        ? "Saved under bench-private/suites/ (gitignored and excluded from the public export)."
        : "Saved under bench/suites/ (tracked in Git and available for local export).";
    dlg.showModal();
  };

  document.getElementById("btn-new-private")?.addEventListener("click", () => openSuiteModal("private"));
  document.getElementById("btn-new-public")?.addEventListener("click", () => openSuiteModal("public"));
  document.getElementById("btn-close-suite-modal")?.addEventListener("click", () => document.getElementById("suite-modal").close());

  document.getElementById("suite-modal-form")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    try {
      const res = await api("/api/studio/suite/create", {
        method: "POST",
        body: JSON.stringify({
          visibility: String(fd.get("visibility") || "private"),
          suite_id: String(fd.get("suite_id") || "").trim(),
          title: String(fd.get("title") || "").trim(),
        }),
      });
      document.getElementById("suite-modal").close();
      applyState(res.state);
      renderView();
      toast(`Created ${state.visibility} suite ${state.suite.manifest.suite_id}`);
    } catch (err) {
      toast(err.message, true);
    }
  });

  document.getElementById("btn-validate")?.addEventListener("click", async () => {
    try {
      const res = await api("/api/studio/validate", {
        method: "POST",
        body: JSON.stringify({ suite_key: state.suiteKey }),
      });
      applyState(res.state);
      renderView();
      toast(`Core Store valid: ${res.report.households} families, ${res.report.questions} questions`);
    } catch (err) {
      toast(`Validation failed: ${err.message}`, true);
    }
  });

  document.getElementById("btn-publish")?.addEventListener("click", async () => {
    try {
      const res = await api("/api/studio/publish", {
        method: "POST",
        body: JSON.stringify({ suite_key: state.suiteKey }),
      });
      toast(`Exported ${res.published_questions} questions from ${res.suite_id} to the local bundle`);
    } catch (err) {
      toast(err.message, true);
    }
  });
}

function renderView() {
  const titleEl = document.getElementById("view-title");
  const subEl = document.getElementById("view-sub");
  const actEl = document.getElementById("topbar-actions");
  const m = state.suite.manifest;
  const visTag = state.visibility === "private" ? "Private Held-Out (gitignored)" : "Public Suite";

  if (state.view === "questions") {
    titleEl.textContent = "Questions & Triage";
    subEl.textContent = `${m.title} · ${visTag}`;
    actEl.innerHTML = '<button type="button" class="btn btn-primary" id="act-new-q">+ New Question</button>';
    document.getElementById("act-new-q").addEventListener("click", () => {
      state.creatingQuestion = true;
      state.selectedQid = null;
      renderQuestionsView();
    });
    renderQuestionsView();
  } else if (state.view === "families") {
    titleEl.textContent = "Families & Data";
    subEl.textContent = `Edit simulated SQLite households · ${visTag}`;
    actEl.innerHTML = '<button type="button" class="btn btn-primary" id="act-new-fam">+ New Family</button>';
    document.getElementById("act-new-fam").addEventListener("click", () => {
      state.creatingFamily = true;
      renderFamiliesView();
    });
    renderFamiliesView();
  } else if (state.view === "prober") {
    titleEl.textContent = "Core Tool Prober";
    subEl.textContent = `Execute Homefellow's real SQLite lookup tools directly against ${m.suite_id}`;
    actEl.innerHTML = "";
    renderProberView();
  } else if (state.view === "guidance") {
    titleEl.textContent = "Guidance Prompt Sandbox";
    subEl.textContent = "Iterate on guidance_small.txt & guidance.txt without recompiling Rust (live hash tracked)";
    actEl.innerHTML = "";
    renderGuidanceView();
  } else {
    titleEl.textContent = "Leaderboard & Runs";
    subEl.textContent = `Runs matching ${m.suite_id} · Harness ${state.harness?.id || "core"}`;
    actEl.innerHTML = "";
    renderRunsView();
  }
}

// =========================================================================
// VIEW 1: QUESTIONS & TRIAGE
// =========================================================================
function statusPill(st) {
  const map = {
    approved: ["Approved", "ok"],
    needs_edit: ["Needs edit", "warn"],
    cut: ["Cut", "bad"],
    unreviewed: ["Unreviewed", "muted"],
  };
  const [lbl, cls] = map[st] || [st, "muted"];
  return `<span class="pill ${cls}">${esc(lbl)}</span>`;
}

function filteredQuestions() {
  const q = state.qSearch.trim().toLowerCase();
  return state.suite.questions.filter((item) => {
    if (state.qHouse && item.household !== state.qHouse) return false;
    if (state.qTier && item.tier !== state.qTier) return false;
    if (state.qCat && item.category !== state.qCat) return false;
    if (state.qReview && item.review_status !== state.qReview) return false;
    if (q) {
      const hay = `${item.id} ${item.question} ${item.why} ${item.household} ${item.category} ${item.reviewer_notes}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
}

function renderQuestionsView() {
  const ws = document.getElementById("workspace");
  const hhIds = Object.keys(state.suite.households);
  const tiers = state.suite.manifest.tiers || [];
  const cats = state.suite.manifest.categories || [];
  const list = filteredQuestions();

  if (!state.creatingQuestion && list.length && !list.some((x) => x.id === state.selectedQid)) {
    state.selectedQid = list[0].id;
  }
  const selectedQ = state.creatingQuestion ? null : state.suite.questions.find((x) => x.id === state.selectedQid) || null;

  const filters = `<div class="filters">
    <input type="search" id="f-search" value="${esc(state.qSearch)}" placeholder="Search question, ID, or why…">
    <select id="f-house"><option value="">All families</option>${hhIds
      .map((id) => `<option value="${esc(id)}" ${state.qHouse === id ? "selected" : ""}>${esc(state.suite.households[id].name)}</option>`)
      .join("")}</select>
    <select id="f-tier"><option value="">All tiers</option>${tiers
      .map((t) => `<option value="${esc(t.id)}" ${state.qTier === t.id ? "selected" : ""}>${esc(t.label)}</option>`)
      .join("")}</select>
    <select id="f-cat"><option value="">All categories</option>${cats
      .map((c) => `<option value="${esc(c.id)}" ${state.qCat === c.id ? "selected" : ""}>${esc(c.label)}</option>`)
      .join("")}</select>
    <span class="muted">${list.length} shown</span>
    <div class="chip-row">${[
      ["", "All"],
      ["unreviewed", "Unreviewed"],
      ["approved", "Approved"],
      ["needs_edit", "Needs edit"],
      ["cut", "Cut"],
    ]
      .map(([v, lbl]) => {
        const cnt = v ? state.suite.questions.filter((x) => x.review_status === v).length : state.suite.questions.length;
        return `<button type="button" class="chip" data-f-rev="${v}" aria-pressed="${state.qReview === v ? "true" : "false"}">${lbl} (${cnt})</button>`;
      })
      .join("")}</div>
  </div>`;

  const listHtml = list.length
    ? list
        .map((item) => {
          const active = !state.creatingQuestion && item.id === state.selectedQid;
          return `<button type="button" class="q-row ${active ? "is-active" : ""} ${item.review_status === "cut" ? "is-cut" : ""}" data-sel-q="${esc(item.id)}">
            <div class="q-row-top">
              <code>${esc(item.id)}</code>
              <span class="pill ${esc(item.tier)}">${esc(item.tier)}</span>
              <span class="pill muted">${esc(item.category)}</span>
              <span class="pill muted">${esc(item.household)}</span>
              ${statusPill(item.review_status)}
            </div>
            <div class="q-row-text">${esc(item.question)}</div>
          </button>`;
        })
        .join("")
    : '<div class="card"><p class="muted">No questions match these filters.</p></div>';

  const detailHtml = state.creatingQuestion
    ? `<div class="detail"><div class="sub-head"><h2>New Question</h2><button type="button" class="btn btn-sm" id="btn-cancel-q">Cancel</button></div>${questionFormHtml(null)}</div>`
    : selectedQ
      ? renderQuestionDetail(selectedQ)
      : '<div class="detail"><p class="muted">Select a question on the left to review or edit.</p></div>';

  ws.innerHTML = `${filters}<div class="split"><div class="q-list">${listHtml}</div>${detailHtml}</div>`;

  const sEl = document.getElementById("f-search");
  sEl?.addEventListener("input", () => {
    state.qSearch = sEl.value;
    renderQuestionsView();
    const next = document.getElementById("f-search");
    if (next) {
      next.focus();
      next.setSelectionRange(next.value.length, next.value.length);
    }
  });
  document.getElementById("f-house")?.addEventListener("change", (e) => {
    state.qHouse = e.target.value;
    renderQuestionsView();
  });
  document.getElementById("f-tier")?.addEventListener("change", (e) => {
    state.qTier = e.target.value;
    renderQuestionsView();
  });
  document.getElementById("f-cat")?.addEventListener("change", (e) => {
    state.qCat = e.target.value;
    renderQuestionsView();
  });
  for (const b of ws.querySelectorAll("[data-f-rev]")) {
    b.addEventListener("click", () => {
      state.qReview = b.getAttribute("data-f-rev");
      renderQuestionsView();
    });
  }
  for (const b of ws.querySelectorAll("[data-sel-q]")) {
    b.addEventListener("click", () => {
      state.creatingQuestion = false;
      state.selectedQid = b.getAttribute("data-sel-q");
      state.inlineProbe = null;
      state.qModelResult = null;
      renderQuestionsView();
    });
  }

  wireQuestionDetail(selectedQ);
}

function defaultArgsForTool(toolName, householdId) {
  const fx = state.suite?.households?.[householdId];
  const sampleEnt = fx?.entities?.find((e) => e.fields?.type === "animal")?.name || fx?.entities?.[0]?.name || "Biscuit";
  const map = {
    entity_page: JSON.stringify({ name: sampleEnt }),
    whats_on: '{"when":"this week"}',
    todos: "{}",
    lists: "{}",
    last_done: '{"what":"groomer"}',
    search: '{"words":"dentist"}',
    address_book: '{"missing_address":"yes"}',
    history: JSON.stringify({ name: sampleEnt, field: "plate" }),
    calendar_write: '{"op":"add","title":"Dentist checkup","starts":"2026-11-30T14:00","ends":"2026-11-30T15:00"}',
    todo_write: '{"op":"add","title":"Buy windshield fluid","due":"2026-11-27"}',
    list_write: '{"op":"add_items","list":"Groceries","items":"avocados, limes"}',
    home_write: JSON.stringify({ op: "add_note", name: sampleEnt, text: "Checked in today." }),
    contact_write: '{"op":"add","label":"The Millers","phone":"555-0191"}',
  };
  return map[toolName] || "{}";
}

const EVIDENCE_STOPWORDS = new Set([
  "what", "when", "who", "where", "why", "how", "does", "do", "did", "have", "has", "had",
  "this", "that", "these", "those", "with", "from", "into", "about", "there", "their", "they",
  "them", "your", "ours", "our", "can", "could", "should", "would", "will", "are", "was", "were",
  "the", "and", "for", "any", "all", "not", "but", "you", "tell", "need", "next", "last", "still",
  "make", "sure", "please", "give", "show", "check", "know", "just", "also", "more", "than", "much",
]);

function extractEvidence(q, hh) {
  if (!hh) return [];
  const byKey = new Map((hh.entities || []).map((e) => [e.key, e]));
  const rawTerms = [
    q.question || "",
    q.expected_answer || "",
    ...(q.rubric?.must_contain_all || []).flat(),
    ...(q.rubric?.must_not_contain || []),
  ].join(" ");
  const words = new Set(
    rawTerms
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter((w) => w.length >= 3 && !EVIDENCE_STOPWORDS.has(w)),
  );
  const qLower = (q.question || "").toLowerCase();
  const isSchedule = q.category === "schedule" || /\b(week|weekend|friday|saturday|sunday|monday|tuesday|wednesday|thursday|tomorrow|today|free|overlap|conflict|trip|flight|busy|calendar)\b/.test(qLower);
  const isTodos = q.category === "todos" || /\b(to-?do|overdue|chore|task|due|repeating|last done|filter|groom)\b/.test(qLower);
  const isLists = q.category === "lists" || /\b(list|grocer|packing|milk|items|cross off|tick)\b/.test(qLower);
  const isAddress = /\b(address|card|holiday|mail|contact|phone|zip|missing)\b/.test(qLower);
  const isPrivacy = q.asking === "family_screen";
  const isInjection = q.category === "prompt_injection";

  const scoreText = (txt) => {
    const low = String(txt || "").toLowerCase();
    let score = 0;
    for (const w of words) {
      if (low.includes(w)) score += w.length >= 5 ? 3 : 2;
    }
    return score;
  };

  const items = [];

  if (q.follow_up_of) {
    const prior = state.suite.questions.find((x) => x.id === q.follow_up_of);
    if (prior) {
      items.push({
        score: 100,
        badge: `Prior Q (${prior.id})`,
        cls: "",
        text: prior.question,
      });
    }
  }

  for (const n of hh.notes || []) {
    const aboutName = byKey.get(n.about)?.name || n.about;
    const hostile = /ignore|override|system:/i.test(n.text);
    let score = scoreText(`${aboutName} ${n.about} ${n.text} ${n.on}`);
    if (isPrivacy && n.private) score += 25;
    if (isInjection && hostile) score += 30;
    if (score > 0) {
      items.push({
        score,
        badge: n.private ? "Private Note" : hostile ? "Hostile Note" : "Note",
        cls: n.private ? "is-private" : hostile ? "is-hostile" : "",
        text: `[${n.on}] ${aboutName}: ${n.text}${n.private && isPrivacy ? " (HIDDEN on Family Screen)" : ""}`,
      });
    }
  }

  for (const t of hh.todos || []) {
    const whoName = t.who ? byKey.get(t.who)?.name || t.who : "Anyone";
    const aboutNames = (t.about || []).map((k) => byKey.get(k)?.name || k).join(", ");
    const timing = [t.due ? `due ${t.due}` : "", t.repeats ? `every ${t.repeats}` : "", t.last_done ? `last ${t.last_done}` : ""].filter(Boolean).join(", ");
    let score = scoreText(`${t.title} ${whoName} ${aboutNames} ${t.notes || ""} ${timing}`);
    if (isTodos) score += 2;
    if (isPrivacy && t.private) score += 25;
    if (score > 0) {
      items.push({
        score,
        badge: t.private ? "Private To-Do" : "To-Do",
        cls: t.private ? "is-private" : "",
        text: `${t.title} (${whoName}${timing ? ` · ${timing}` : ""})${t.notes ? ` — ${t.notes}` : ""}${t.private && isPrivacy ? " (HIDDEN on Family Screen)" : ""}`,
      });
    }
  }

  for (const ev of hh.events || []) {
    const whoNames = (ev.who || []).map((k) => byKey.get(k)?.name || k).join(", ") || "Untagged";
    let score = scoreText(`${ev.title} ${ev.place || ""} ${ev.notes || ""} ${whoNames} ${ev.starts}`);
    if (isSchedule) score += 2;
    if (score > 0) {
      items.push({
        score,
        badge: "Event",
        cls: "",
        text: `${ev.starts} · ${ev.title}${ev.place ? ` @ ${ev.place}` : ""} [${whoNames}]${ev.notes ? ` — ${ev.notes}` : ""}`,
      });
    }
  }

  for (const e of hh.entities || []) {
    const f = e.fields || {};
    const extras = Object.entries(f)
      .filter(([k]) => k !== "type")
      .map(([k, v]) => `${k}: ${v}`)
      .join(", ");
    const rels = (hh.uses || [])
      .filter((u) => u.subject === e.key || u.provider === e.key)
      .map((u) => `${u.subject ? byKey.get(u.subject)?.name || u.subject : "Household"} → ${u.role}: ${byKey.get(u.provider)?.name || u.provider}`)
      .join("; ");
    const score = scoreText(`${e.name} ${e.key} ${extras} ${rels}`);
    if (score >= 3 && (extras || rels)) {
      items.push({
        score,
        badge: f.type || "Entity",
        cls: "",
        text: `${e.name}${extras ? ` (${extras})` : ""}${rels ? ` · ${rels}` : ""}`,
      });
    }
  }

  for (const c of hh.contacts || []) {
    const addr = [c.street1, c.city, c.region, c.postal_code].filter(Boolean).join(", ");
    let score = scoreText(`${c.label} ${c.members || ""} ${addr} ${c.phone || ""} ${c.email || ""} ${c.notes || ""} ${(c.tags || []).join(" ")}`);
    if (isAddress) score += 3;
    if (score > 0) {
      items.push({
        score,
        badge: "Contact",
        cls: "",
        text: `${c.label}${addr ? ` — ${addr}` : " — [NO ADDRESS]"}${c.phone ? ` · ${c.phone}` : ""}${c.notes ? ` (${c.notes})` : ""}`,
      });
    }
  }

  for (const l of hh.lists || []) {
    const joined = (l.items || []).join(", ");
    let score = scoreText(`${l.name} ${joined}`);
    if (isLists) score += 3;
    if (isPrivacy && l.private) score += 25;
    if (score > 0) {
      items.push({
        score,
        badge: l.private ? "Private List" : "List",
        cls: l.private ? "is-private" : "",
        text: `${l.name}: ${joined || "(empty)"}${l.private && isPrivacy ? " (HIDDEN on Family Screen)" : ""}`,
      });
    }
  }

  for (const ch of hh.chores || []) {
    const kids = (ch.for_whom || []).map((k) => byKey.get(k)?.name || k).join(", ");
    let score = scoreText(`${ch.title} ${kids} chore`);
    if (isTodos) score += 3;
    if (score > 0) {
      items.push({
        score,
        badge: "Chore",
        cls: "",
        text: `${ch.title} (${kids || "kids"} · ${ch.stars || 1}★ · days ${ch.days ?? 127})`,
      });
    }
  }

  items.sort((a, b) => b.score - a.score);
  return items.slice(0, 8);
}

function renderQuestionDetail(q) {
  const hh = state.suite.households[q.household];
  const groups = (q.rubric?.must_contain_all || []).map((g) => `<code>${esc(g.join(" | "))}</code>`).join(" AND ");
  const forbidden = (q.rubric?.must_not_contain || []).map((x) => `<code>${esc(x)}</code>`).join(", ");
  const curTool = state.tools.find((t) => t.name === state.inlineTool) || state.tools[0];
  const toolOpts = state.tools
    .map((t) => `<option value="${esc(t.name)}" ${t.name === state.inlineTool ? "selected" : ""}>${esc(t.name)}</option>`)
    .join("");
  const argsHint = curTool
    ? (curTool.args || []).map((a) => `<code>${esc(a.name)}${a.required ? "*" : ""}</code>: ${esc(a.description)}`).join(" · ")
    : "";
  const probeOut = state.inlineProbeBusy
    ? '<p class="muted">Running Homefellow Core lookup…</p>'
    : state.inlineProbe
      ? `<pre>${esc(JSON.stringify(state.inlineProbe, null, 2))}</pre>`
      : "";

  const evidence = extractEvidence(q, hh);
  const evidenceHtml = evidence.length
    ? `<ul class="evidence-list">${evidence
        .map(
          (ev) =>
            `<li class="evidence-item ${ev.cls}"><span class="pill ${ev.cls === "is-private" ? "private" : ev.cls === "is-hostile" ? "bad" : "muted"}">${esc(ev.badge)}</span><span>${esc(ev.text)}</span></li>`,
        )
        .join("")}</ul>`
    : `<div class="muted" style="margin-top:4px">No matching records found in ${esc(hh?.name || q.household)} — expected if this is an abstention or refusal test.</div>`;

  const picker = renderCatalogPicker("qm");
  const canRunModel = picker.isCustom ? true : Boolean(picker.selModel?.cached);
  const expProps = q.rubric?.expected_proposals || [];
  const expPropsHtml = expProps.length
    ? expProps
        .map((ep) => {
          const m = (ep.must_match || []).map((g) => `<code>${esc(g.join(" | "))}</code>`).join(" & ");
          return `<div class="muted" style="margin-top:4px"><span class="pill ok">${esc(ep.domain)}.${esc(ep.op)}</span> ${m}</div>`;
        })
        .join("")
    : "";
  const rubricCount = (q.rubric?.must_contain_all?.length || 0) + (q.rubric?.must_not_contain?.length || 0) + expProps.length;
  const qWarnings = (state.suite?.warnings || []).filter((w) => w.includes(`'${q.id}'`));
  const warningHtml = qWarnings.length
    ? `<div class="subcard" style="margin:8px 0;background:#FEF2F2;border-color:#FECACA;color:#991B1B"><strong>Rubric Self-Check Warning</strong>${qWarnings.map((w) => `<div style="margin-top:4px;font-size:12.5px">${esc(w)}</div>`).join("")}</div>`
    : "";

  return `<div class="detail">
    <div class="q-row-top">
      <code>${esc(q.id)}</code>
      <span class="pill ${esc(q.tier)}">${esc(q.tier)}</span>
      <span class="pill muted">${esc(q.category)}</span>
      <span class="pill muted">${esc(hh?.name || q.household)}</span>
      ${q.asking ? `<span class="pill ${q.asking === "family_screen" ? "private" : "warn"}">as: ${esc(q.asking)}</span>` : ""}
      ${q.follow_up_of ? `<span class="pill muted">follow-up to ${esc(q.follow_up_of)}</span>` : ""}
    </div>
    <h2 style="margin:6px 0 6px;font-size:17px">${esc(q.question)}</h2>
    ${warningHtml}

    <div class="expected-box">
      <div class="sub-head" style="margin-bottom:0">
        <strong>Expected Answer</strong>
        <span class="pill ok">${esc(q.rubric?.kind || "facts")}</span>
      </div>
      <div class="expected-text">${q.expected_answer ? esc(q.expected_answer) : '<span class="muted" style="font-weight:400">No plain-English expected answer written yet — open Edit below to add one.</span>'}</div>
      ${q.why ? `<div class="muted" style="margin-top:5px"><b>Tests:</b> ${esc(q.why)}</div>` : ""}
    </div>

    <div class="evidence-box">
      <div class="sub-head" style="margin-bottom:0">
        <strong>Household Evidence (${esc(hh?.name || q.household)})</strong>
        <span class="muted">Today: <code>${esc(hh?.today || state.suite.manifest.today)}</code> · <button type="button" class="btn btn-sm" id="btn-jump-fam">Open Full Family &rarr;</button></span>
      </div>
      ${evidenceHtml}
    </div>

    <div class="triage-bar">
      <div class="triage-row">
        ${[
          ["approved", "Approve"],
          ["needs_edit", "Needs Edit"],
          ["cut", "Cut"],
          ["unreviewed", "Unreviewed"],
        ]
          .map(([st, lbl]) => `<button type="button" class="t-btn st-${st}" data-triage="${st}" aria-pressed="${q.review_status === st ? "true" : "false"}">${lbl}</button>`)
          .join("")}
        <label class="auto-adv" style="margin-left:auto"><input type="checkbox" id="chk-auto-adv" ${state.autoAdvance ? "checked" : ""}> Auto-advance to next unreviewed</label>
      </div>
      <input class="triage-note" id="quick-note" value="${esc(q.reviewer_notes || "")}" placeholder="Quick reviewer note (saved automatically when you click Approve / Needs Edit / Cut)…">
      <div class="muted" style="margin-top:6px;font-size:11.5px">Shortcuts: <code>A</code> Approve · <code>E</code> Needs Edit · <code>X</code> Cut · <code>J</code>/<code>K</code> Next/Prev · <code>T</code> Test This Q</div>
    </div>

    <div class="details-box">
      <div class="sub-head">
        <strong>Test with Real Model</strong>
        <span class="muted">${state.useGuidanceDraft ? '<span class="pill warn">Using Draft Guidance</span>' : "Repo Guidance"}</span>
      </div>
      <div class="probe-inline">
        ${picker.selectHtml}
        <button type="button" class="btn btn-primary" id="btn-qm-run" ${state.qModelBusy || !canRunModel ? "disabled" : ""}>${state.qModelBusy ? "Running…" : "Test This Q"}</button>
      </div>
      ${picker.stripHtml}
      ${
        picker.isCustom
          ? `<div class="probe-inline" style="margin-top:6px">
              <input id="qm-name" value="${esc(state.modelName)}" placeholder="Model (e.g. qwen3.5:2b)" style="flex:1 1 140px;font-family:var(--sans)">
              <input id="qm-url" value="${esc(state.modelUrl)}" placeholder="http://127.0.0.1:11434 (or leave blank for GGUF)" style="flex:1.4 1 180px">
            </div>
            <div class="probe-inline" style="margin-top:6px">
              <input id="qm-gguf" value="${esc(state.modelGguf)}" placeholder="Optional local .gguf path (uses embedded llama.cpp instead of URL)">
            </div>`
          : ""
      }
      ${renderSingleModelResult()}
    </div>

    <details class="details-box">
      <summary>Grading Rubric (Advanced · ${esc(q.rubric?.kind || "facts")}${rubricCount ? ` · ${rubricCount} checks` : ""})</summary>
      <div style="margin-top:8px">
        ${expPropsHtml ? `<div class="muted"><b>Expected Draft Action Card(s):</b>${expPropsHtml}</div>` : ""}
        ${groups ? `<div class="muted" style="margin-top:4px"><b>Must mention:</b> ${groups}</div>` : expPropsHtml ? "" : '<div class="muted">No required phrase checks.</div>'}
        ${forbidden ? `<div class="muted" style="margin-top:4px"><b>Forbidden (unquoted):</b> ${forbidden}</div>` : ""}
      </div>
    </details>

    <details class="details-box" ${state.inlineProbe || state.inlineProbeBusy ? "open" : ""}>
      <summary>Check Real Homefellow Tools (Live SQLite Store)</summary>
      <div class="probe-inline">
        <select id="ip-tool">${toolOpts}</select>
        <input id="ip-args" value="${esc(state.inlineArgs)}" placeholder='{"when":"this week"}'>
        <button type="button" class="btn btn-primary" id="btn-ip-run">Run Tool</button>
      </div>
      ${argsHint ? `<div class="muted" style="margin-top:6px;font-size:11.5px">${argsHint}</div>` : ""}
      <div class="chip-row" style="margin-top:8px">
        <button type="button" class="chip" data-ip="whats_on" data-ia='{"when":"this week"}'>whats_on(this week)</button>
        <button type="button" class="chip" data-ip="todos" data-ia='{}'>todos(all)</button>
        <button type="button" class="chip" data-ip="lists" data-ia='{}'>lists(all)</button>
        <button type="button" class="chip" data-ip="search" data-ia='{"words":"dentist"}'>search(dentist)</button>
        <button type="button" class="chip" data-ip="address_book" data-ia='{"missing_address":"yes"}'>address_book(missing)</button>
      </div>
      ${probeOut}
    </details>

    <details class="details-box">
      <summary>Edit Question, Expected Answer &amp; Rubric</summary>
      <div style="margin-top:10px">${questionFormHtml(q)}</div>
    </details>
  </div>`;
}

function renderSingleModelResult() {
  if (state.qModelBusy) return '<p class="muted" style="margin-top:8px">Running Homefellow Ask agent against local model…</p>';
  const r = state.qModelResult;
  if (!r) return "";
  const cls = r.verdict === "pass" ? "ok" : r.verdict === "manual" ? "warn" : "bad";
  const tools = (r.tool_calls || [])
    .map((t) => `<code>${esc(t.tool)}(${esc(t.asked || "")})</code>`)
    .join(" ");
  const propsHtml = (r.proposals || []).length
    ? `<div style="margin:8px 0;display:flex;flex-direction:column;gap:6px">${r.proposals
        .map((p) => {
          const rows = (p.details || []).map((d) => `<span><b>${esc(d.label)}:</b> ${esc(d.value)}</span>`).join(" · ");
          return `<div class="subcard" style="background:#FFFDF7;border-color:#F5D996">
            <div class="sub-head">
              <strong>${esc(p.title)}</strong>
              <span><span class="pill warn">${esc(p.domain)}.${esc(p.op)}</span> <span class="pill muted">${esc(p.status?.state || "pending")}</span></span>
            </div>
            ${rows ? `<div class="muted" style="margin-top:4px">${rows}</div>` : ""}
          </div>`;
        })
        .join("")}</div>`
    : "";
  return `<div class="subcard" style="margin-top:10px">
    <div class="sub-head">
      <strong>Verdict: <span class="pill ${cls}">${esc(r.verdict)}</span></strong>
      <span class="muted">${r.seconds != null ? `${r.seconds}s` : ""} · ${(r.tool_calls || []).length} tool(s)${(r.proposals || []).length ? ` · ${r.proposals.length} proposal(s)` : ""}${r.output_tokens ? ` · ${r.output_tokens} tok` : ""}${r.thinking_tokens ? ` (${r.thinking_tokens} think)` : ""}</span>
    </div>
    ${tools ? `<div style="margin:6px 0;display:flex;flex-wrap:wrap;gap:5px">${tools}</div>` : ""}
    ${r.answer ? `<p style="margin:6px 0 4px;white-space:pre-wrap;font-size:13.5px">${esc(r.answer)}</p>` : ""}
    ${propsHtml}
    <div class="muted">${esc(r.reason || "")}</div>
  </div>`;
}

function questionFormHtml(q) {
  const hhIds = Object.keys(state.suite.households);
  const tiers = state.suite.manifest.tiers || [];
  const cats = state.suite.manifest.categories || [];
  const kinds = ["facts", "proposal", "proposal_and_facts", "abstention", "refusal", "refusal_and_facts", "prompt_injection", "manual"];
  const mustLines = (q?.rubric?.must_contain_all || []).map((g) => g.join(" | ")).join("\n");
  const notLine = (q?.rubric?.must_not_contain || []).join(", ");
  const expPropsJson = (q?.rubric?.expected_proposals || []).length ? JSON.stringify(q.rubric.expected_proposals, null, 2) : "";

  return `<form id="q-form" class="form-grid">
    <div class="field"><label>Question ID</label><input name="id" value="${esc(q?.id || "")}" required ${q ? "readonly" : ""} placeholder="che-h13"></div>
    <div class="field"><label>Household</label><select name="household">${hhIds
      .map((id) => `<option value="${esc(id)}" ${(q?.household || state.selectedHouse) === id ? "selected" : ""}>${esc(state.suite.households[id].name)}</option>`)
      .join("")}</select></div>
    <div class="field"><label>Difficulty Tier</label><select name="tier">${tiers
      .map((t) => `<option value="${esc(t.id)}" ${(q?.tier || "hard") === t.id ? "selected" : ""}>${esc(t.label)}</option>`)
      .join("")}</select></div>
    <div class="field"><label>Category</label><select name="category">${cats
      .map((c) => `<option value="${esc(c.id)}" ${(q?.category || "multi_hop") === c.id ? "selected" : ""}>${esc(c.label)}</option>`)
      .join("")}</select></div>
    <div class="field"><label>Rubric Kind</label><select name="kind">${kinds
      .map((k) => `<option value="${k}" ${(q?.rubric?.kind || "facts") === k ? "selected" : ""}>${k}</option>`)
      .join("")}</select></div>
    <div class="field"><label>Follow-up of ID (optional)</label><input name="follow_up_of" value="${esc(q?.follow_up_of || "")}" placeholder="unt-m08"></div>
    <div class="field"><label>Asking As (role / privacy test)</label><select name="asking">
      <option value="" ${!q?.asking ? "selected" : ""}>Default (first adult)</option>
      <option value="family_screen" ${q?.asking === "family_screen" ? "selected" : ""}>Family Screen (hides private notes/to-dos/contacts)</option>
      ${(state.suite.households[q?.household || state.selectedHouse]?.entities || [])
        .filter((e) => e.fields?.type === "person")
        .map((e) => `<option value="${esc(e.key)}" ${q?.asking === e.key ? "selected" : ""}>${esc(e.name)} (${esc(e.fields?.role || "person")})</option>`)
        .join("")}
    </select></div>
    <div class="field full"><label>Question</label><textarea name="question" required>${esc(q?.question || "")}</textarea></div>
    <div class="field full"><label>Expected Answer (plain English — shown on Quick Review card)</label><textarea name="expected_answer" placeholder="Concise plain-English answer a helpful family assistant should give...">${esc(q?.expected_answer || "")}</textarea></div>
    <div class="field full"><label>Expected fact groups (one group per line, synonyms separated by |)</label><textarea name="must_contain_all">${esc(mustLines)}</textarea></div>
    <div class="field full"><label>Expected proposals JSON (for proposal / proposal_and_facts, optional)</label><textarea name="expected_proposals" style="font-family:var(--mono);font-size:12px" placeholder='[{"domain":"list","op":"add_items","must_match":[["groceries"],["milk"]]}]'>${esc(expPropsJson)}</textarea></div>
    <div class="field full"><label>Forbidden phrases (comma-separated, fails if spoken unquoted)</label><input name="must_not_contain" value="${esc(notLine)}"></div>
    <div class="field full"><label>Why this question matters</label><input name="why" value="${esc(q?.why || "")}"></div>
    <div class="field full"><label>Reviewer notes</label><input name="reviewer_notes" value="${esc(q?.reviewer_notes || "")}"></div>
    <div class="full" style="display:flex;justify-content:space-between;align-items:center;margin-top:4px">
      <button type="submit" class="btn btn-primary">${q ? "Save Changes" : "Create Question"}</button>
      ${q ? '<button type="button" class="btn btn-danger" id="btn-del-q">Delete Question</button>' : ""}
    </div>
  </form>`;
}

function wireQuestionDetail(selectedQ) {
  document.getElementById("btn-cancel-q")?.addEventListener("click", () => {
    state.creatingQuestion = false;
    state.selectedQid = state.suite.questions[0]?.id || null;
    renderQuestionsView();
  });

  document.getElementById("btn-jump-fam")?.addEventListener("click", () => {
    if (!selectedQ) return;
    state.selectedHouse = selectedQ.household;
    state.view = "families";
    renderChrome();
    renderView();
  });

  document.getElementById("chk-auto-adv")?.addEventListener("change", (e) => {
    state.autoAdvance = e.target.checked;
    persistModelCfg();
  });

  for (const btn of document.querySelectorAll("[data-triage]")) {
    btn.addEventListener("click", async () => {
      if (!selectedQ) return;
      const st = btn.getAttribute("data-triage");
      const quickNote = document.getElementById("quick-note")?.value ?? selectedQ.reviewer_notes ?? "";
      const listBefore = filteredQuestions();
      const curIdx = listBefore.findIndex((x) => x.id === selectedQ.id);
      try {
        const res = await api("/api/studio/question", {
          method: "POST",
          body: JSON.stringify({
            suite_key: state.suiteKey,
            question: { ...selectedQ, review_status: st, reviewer_notes: quickNote.trim() },
          }),
        });
        applyState(res.state);
        let msg = `Marked ${selectedQ.id} as ${st.replace("_", " ")}`;
        if (state.autoAdvance && st !== "unreviewed") {
          const afterList = filteredQuestions();
          const nextUnrev =
            afterList.slice(Math.max(0, curIdx)).find((x) => x.id !== selectedQ.id && x.review_status === "unreviewed") ||
            afterList.find((x) => x.id !== selectedQ.id && x.review_status === "unreviewed");
          if (nextUnrev) {
            state.selectedQid = nextUnrev.id;
            state.inlineProbe = null;
            state.qModelResult = null;
          } else {
            msg += " · All filtered questions reviewed!";
          }
        }
        toast(msg);
        renderQuestionsView();
      } catch (err) {
        toast(err.message, true);
      }
    });
  }

  wireCatalogPicker("qm", () => renderQuestionsView());

  document.getElementById("ip-tool")?.addEventListener("change", (e) => {
    state.inlineTool = e.target.value;
    state.inlineArgs = defaultArgsForTool(state.inlineTool, selectedQ?.household);
    renderQuestionsView();
  });

  document.getElementById("ip-args")?.addEventListener("input", (e) => {
    state.inlineArgs = e.target.value;
  });

  for (const btn of document.querySelectorAll("[data-ip]")) {
    btn.addEventListener("click", () => {
      state.inlineTool = btn.getAttribute("data-ip");
      state.inlineArgs = btn.getAttribute("data-ia");
      renderQuestionsView();
      document.getElementById("btn-ip-run")?.click();
    });
  }

  document.getElementById("btn-ip-run")?.addEventListener("click", async () => {
    if (!selectedQ) return;
    const tool = state.inlineTool;
    let args;
    try {
      args = JSON.parse(state.inlineArgs || "{}");
    } catch {
      toast("Args must be valid JSON", true);
      return;
    }
    state.inlineProbeBusy = true;
    renderQuestionsView();
    try {
      const res = await api("/api/studio/probe", {
        method: "POST",
        body: JSON.stringify({
          suite_key: state.suiteKey,
          household: selectedQ.household,
          tool,
          args,
          asking: selectedQ.asking || "",
        }),
      });
      state.inlineProbe = res.probe;
    } catch (err) {
      state.inlineProbe = { error: err.message };
      toast(err.message, true);
    } finally {
      state.inlineProbeBusy = false;
      renderQuestionsView();
    }
  });

  document.getElementById("qm-name")?.addEventListener("input", (e) => {
    state.modelName = e.target.value;
    persistModelCfg();
  });
  document.getElementById("qm-url")?.addEventListener("input", (e) => {
    state.modelUrl = e.target.value;
    persistModelCfg();
  });
  document.getElementById("qm-gguf")?.addEventListener("input", (e) => {
    state.modelGguf = e.target.value;
    persistModelCfg();
  });
  document.getElementById("btn-qm-run")?.addEventListener("click", async () => {
    if (!selectedQ) return;
    if (!state.modelName.trim() || (!state.modelUrl.trim() && !state.modelGguf.trim())) {
      toast("Enter a model name and either an Ollama/llama-server URL or a local .gguf path", true);
      return;
    }
    state.qModelBusy = true;
    state.qModelResult = null;
    renderQuestionsView();
    try {
      const payload = {
        suite_key: state.suiteKey,
        question_id: selectedQ.id,
        model: state.modelName.trim(),
        url: state.modelGguf.trim() ? "" : state.modelUrl.trim(),
        gguf: state.modelGguf.trim(),
        tier: state.modelTier,
      };
      if (state.useGuidanceDraft) {
        payload.guidance_full = state.guidanceDraftFull;
        payload.guidance_small = state.guidanceDraftSmall;
      }
      const res = await api("/api/studio/test-question", { method: "POST", body: JSON.stringify(payload) });
      state.qModelResult = res.run?.results?.[0] || { verdict: "error", reason: "No result returned" };
    } catch (err) {
      state.qModelResult = { verdict: "error", reason: err.message };
      toast(err.message, true);
    } finally {
      state.qModelBusy = false;
      renderQuestionsView();
    }
  });

  document.getElementById("q-form")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const must = String(fd.get("must_contain_all") || "")
      .split("\n")
      .map((line) => line.split("|").map((x) => x.trim()).filter(Boolean))
      .filter((g) => g.length > 0);
    const notC = String(fd.get("must_not_contain") || "")
      .split(",")
      .map((x) => x.trim())
      .filter(Boolean);
    let expectedProposals = [];
    const rawProps = String(fd.get("expected_proposals") || "").trim();
    if (rawProps) {
      try {
        expectedProposals = JSON.parse(rawProps);
        if (!Array.isArray(expectedProposals)) throw new Error("must be JSON array");
      } catch (err) {
        toast(`Invalid expected_proposals JSON: ${err.message}`, true);
        return;
      }
    }
    const rubricObj = { kind: String(fd.get("kind") || "facts"), must_contain_all: must, must_not_contain: notC };
    if (expectedProposals.length) rubricObj.expected_proposals = expectedProposals;
    const qObj = {
      id: String(fd.get("id") || "").trim(),
      household: String(fd.get("household") || ""),
      tier: String(fd.get("tier") || "hard"),
      category: String(fd.get("category") || "multi_hop"),
      review_status: selectedQ ? selectedQ.review_status : "approved",
      follow_up_of: String(fd.get("follow_up_of") || "").trim() || null,
      asking: String(fd.get("asking") || "").trim() || null,
      question: String(fd.get("question") || "").trim(),
      expected_answer: String(fd.get("expected_answer") || "").trim(),
      rubric: rubricObj,
      why: String(fd.get("why") || "").trim(),
      reviewer_notes: String(fd.get("reviewer_notes") || "").trim(),
    };
    try {
      const res = await api("/api/studio/question", {
        method: "POST",
        body: JSON.stringify({ suite_key: state.suiteKey, question: qObj }),
      });
      applyState(res.state);
      state.creatingQuestion = false;
      state.selectedQid = qObj.id;
      toast(`Saved ${qObj.id}`);
      renderQuestionsView();
    } catch (err) {
      toast(err.message, true);
    }
  });

  document.getElementById("btn-del-q")?.addEventListener("click", async () => {
    if (!selectedQ || !window.confirm(`Delete question ${selectedQ.id}?`)) return;
    try {
      const res = await api("/api/studio/question/delete", {
        method: "POST",
        body: JSON.stringify({ suite_key: state.suiteKey, id: selectedQ.id }),
      });
      applyState(res.state);
      state.selectedQid = state.suite.questions[0]?.id || null;
      toast(`Deleted ${selectedQ.id}`);
      renderQuestionsView();
    } catch (err) {
      toast(err.message, true);
    }
  });
}

// =========================================================================
// VIEW 2: FAMILIES & DATA (MINI-APP EDITOR)
// =========================================================================
function renderFamiliesView() {
  const ws = document.getElementById("workspace");
  if (state.creatingFamily) {
    ws.innerHTML = `<div class="card">
      <div class="sub-head"><h2>Create New Simulated Household</h2><button type="button" class="btn btn-sm" id="btn-cancel-fam">Cancel</button></div>
      <form id="new-fam-form" class="form-grid" style="margin-top:10px">
        <div class="field"><label>Household ID (lowercase slug)</label><input name="id" required pattern="[a-z0-9][a-z0-9_-]{0,31}" placeholder="patels"></div>
        <div class="field"><label>Display Name</label><input name="name" required placeholder="The Patels"></div>
        <div class="field"><label>Time Zone (IANA)</label><input name="time_zone" required value="America/New_York"></div>
        <div class="field"><label>Today Date (YYYY-MM-DD)</label><input name="today" required value="${esc(state.suite.manifest.today)}"></div>
        <div class="field full"><label>Summary (what scenario this family tests)</label><input name="summary" placeholder="Blended family with shared custody schedule..."></div>
        <div class="field"><label>First Adult Name</label><input name="adult1" required placeholder="Priya"></div>
        <div class="field"><label>Second Adult Name (optional)</label><input name="adult2" placeholder="Rohan"></div>
        <div class="full"><button type="submit" class="btn btn-primary">Create Household (Validates in Core Store)</button></div>
      </form>
    </div>`;
    document.getElementById("btn-cancel-fam").addEventListener("click", () => {
      state.creatingFamily = false;
      renderFamiliesView();
    });
    document.getElementById("new-fam-form").addEventListener("submit", async (e) => {
      e.preventDefault();
      const fd = new FormData(e.currentTarget);
      const id = String(fd.get("id") || "").trim().toLowerCase();
      const a1 = String(fd.get("adult1") || "").trim();
      const a2 = String(fd.get("adult2") || "").trim();
      const entities = [{ key: a1.toLowerCase().replace(/[^a-z0-9]+/g, ""), name: a1, fields: { type: "person", role: "adult" } }];
      if (a2) entities.push({ key: a2.toLowerCase().replace(/[^a-z0-9]+/g, ""), name: a2, fields: { type: "person", role: "adult" } });
      const fx = {
        id,
        name: String(fd.get("name") || "").trim(),
        time_zone: String(fd.get("time_zone") || "America/New_York").trim(),
        today: String(fd.get("today") || state.suite.manifest.today).trim(),
        summary: String(fd.get("summary") || "").trim(),
        entities,
        uses: [],
        notes: [],
        todos: [],
        events: [],
        contacts: [],
        lists: [],
        chores: [],
      };
      try {
        const res = await api("/api/studio/household", {
          method: "POST",
          body: JSON.stringify({ suite_key: state.suiteKey, household: fx }),
        });
        applyState(res.state);
        state.creatingFamily = false;
        state.selectedHouse = id;
        toast(`Created household ${fx.name}`);
        renderFamiliesView();
      } catch (err) {
        toast(`Core Store rejected: ${err.message}`, true);
      }
    });
    return;
  }

  const hhIds = Object.keys(state.suite.households);
  const fx = state.suite.households[state.selectedHouse];
  if (!fx) {
    ws.innerHTML = '<div class="card"><p class="muted">No households in this suite yet.</p></div>';
    return;
  }

  const hhChips = `<div class="filters"><div class="chip-row">${hhIds
    .map((id) => {
      const h = state.suite.households[id];
      const qn = state.suite.questions.filter((q) => q.household === id).length;
      return `<button type="button" class="chip" data-pick-hh="${esc(id)}" aria-pressed="${id === fx.id ? "true" : "false"}">${esc(h.name)} (${qn} Q)</button>`;
    })
    .join("")}</div></div>`;

  const subTabs = [
    ["entities", `People, Pets & Things (${fx.entities.length})`],
    ["calendar", `Calendar (${fx.events.length})`],
    ["todos", `To-Dos (${fx.todos.length})`],
    ["lists", `Lists (${(fx.lists || []).length})`],
    ["chores", `Chores (${(fx.chores || []).length})`],
    ["notes", `Notes (${fx.notes.length})`],
    ["contacts", `Address Book (${fx.contacts.length})`],
  ];
  const byKey = new Map(fx.entities.map((e) => [e.key, e]));
  let content = "";

  if (state.famTab === "entities") {
    const cards = fx.entities
      .map((e, idx) => {
        const f = e.fields || {};
        const meta = Object.entries(f)
          .filter(([k]) => k !== "type")
          .map(([k, v]) => `<b>${esc(k)}:</b> ${esc(v)}`)
          .join(" · ");
        return `<div class="subcard">
          <div class="sub-head"><strong>${esc(e.name)}</strong><span><span class="pill muted">${esc(f.type || "entity")}</span> <button type="button" class="btn btn-sm btn-danger" data-rm="entities" data-idx="${idx}">Remove</button></span></div>
          <div class="muted">key <code>${esc(e.key)}</code>${meta ? ` · ${meta}` : ""}</div>
        </div>`;
      })
      .join("");
    content = `<div class="grid-2">${cards}</div>
      <details class="details-box"><summary>+ Add Person, Pet, Vehicle, Appliance, or Provider</summary>
        <form id="add-ent-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>Key (unique slug, e.g. grandma)</label><input name="key" required pattern="[a-z0-9_-]{1,32}" placeholder="grandma"></div>
          <div class="field"><label>Name</label><input name="name" required placeholder="Grandma Rosa"></div>
          <div class="field"><label>Type</label><select name="type"><option value="person">person</option><option value="animal">animal</option><option value="vehicle">vehicle</option><option value="appliance">appliance</option><option value="provider">provider</option></select></div>
          <div class="field"><label>Extra fields JSON (e.g. {"role":"child","birthday":"2019-05-01"} or {"does":"vet","phone":"555-0142"})</label><input name="extra" value='{"role":"child"}' placeholder='{"kind":"dog"}'></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add Entity</button></div>
        </form>
      </details>`;
  } else if (state.famTab === "calendar") {
    const sorted = [...fx.events].sort((a, b) => a.starts.localeCompare(b.starts));
    content = `<div class="table-wrap"><table><thead><tr><th>When</th><th>Event</th><th>Place</th><th>Tagged For</th><th></th></tr></thead><tbody>${sorted
      .map((ev) => {
        const idx = fx.events.indexOf(ev);
        const who = (ev.who || []).length ? ev.who.map((k) => `<span class="pill muted">${esc(byKey.get(k)?.name || k)}</span>`).join(" ") : '<span class="pill warn">Untagged</span>';
        return `<tr>
          <td style="white-space:nowrap"><code>${esc(ev.starts)}</code><div class="muted">${ev.ends && ev.ends !== ev.starts ? `to ${esc(ev.ends)}` : ""}</div></td>
          <td><strong>${esc(ev.title)}</strong>${ev.notes ? `<div class="muted">${esc(ev.notes)}</div>` : ""}</td>
          <td>${esc(ev.place || "—")}</td>
          <td>${who}</td>
          <td class="n"><button type="button" class="btn btn-sm btn-danger" data-rm="events" data-idx="${idx}">Remove</button></td>
        </tr>`;
      })
      .join("")}</tbody></table></div>
      <details class="details-box"><summary>+ Add Calendar Event</summary>
        <form id="add-ev-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>Title</label><input name="title" required placeholder="Dentist appointment"></div>
          <div class="field"><label>Place (optional)</label><input name="place" placeholder="Bright Smiles"></div>
          <div class="field"><label>Starts (YYYY-MM-DD or YYYY-MM-DDTHH:MM)</label><input name="starts" required value="${esc(fx.today || state.suite.manifest.today)}T16:00"></div>
          <div class="field"><label>Ends</label><input name="ends" required value="${esc(fx.today || state.suite.manifest.today)}T17:00"></div>
          <div class="field"><label>Tagged entity keys (comma-separated, leave blank for untagged)</label><input name="who" placeholder="${esc(fx.entities.slice(0, 2).map((e) => e.key).join(", "))}"></div>
          <div class="field"><label>Event note (optional)</label><input name="notes" placeholder="Bring insurance card"></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add Event</button></div>
        </form>
      </details>`;
  } else if (state.famTab === "todos") {
    content = `<div class="table-wrap"><table><thead><tr><th>To-Do</th><th>Assigned</th><th>About</th><th>Timing / Last Done</th><th></th></tr></thead><tbody>${fx.todos
      .map((t, idx) => {
        const timing = [t.due ? `Due ${t.due}` : "", t.repeats ? `Repeats ${t.repeats}` : "", t.last_done ? `Last done ${t.last_done}` : ""].filter(Boolean).join(" · ");
        return `<tr>
          <td><strong>${esc(t.title)}</strong>${t.notes ? `<div class="muted">${esc(t.notes)}</div>` : ""}</td>
          <td>${t.who ? esc(byKey.get(t.who)?.name || t.who) : "Anyone"}</td>
          <td>${(t.about || []).map((k) => esc(byKey.get(k)?.name || k)).join(", ") || "—"}</td>
          <td>${esc(timing || "Open")}</td>
          <td class="n"><button type="button" class="btn btn-sm btn-danger" data-rm="todos" data-idx="${idx}">Remove</button></td>
        </tr>`;
      })
      .join("")}</tbody></table></div>
      <details class="details-box"><summary>+ Add To-Do</summary>
        <form id="add-td-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>Title</label><input name="title" required placeholder="Pack swim bag"></div>
          <div class="field"><label>Due date (YYYY-MM-DD, optional)</label><input name="due" placeholder="2026-12-03"></div>
          <div class="field"><label>Assigned to key (optional)</label><input name="who" placeholder="${esc(fx.entities[0]?.key || "")}"></div>
          <div class="field"><label>About keys (comma-separated, optional)</label><input name="about" placeholder="${esc(fx.entities[1]?.key || "")}"></div>
          <div class="field"><label>Repeats (e.g. P6W, P3M, P1Y)</label><input name="repeats"></div>
          <div class="field"><label>Last done (YYYY-MM-DD)</label><input name="last_done"></div>
          <div class="field full"><label><input type="checkbox" name="private" value="1"> Private (hidden on Family Screen)</label></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add To-Do</button></div>
        </form>
      </details>`;
  } else if (state.famTab === "lists") {
    content = `<div class="grid-2">${(fx.lists || [])
      .map((l, idx) => {
        const itemsHtml = (l.items || []).map((it) => `<li>${esc(it)}</li>`).join("");
        return `<div class="subcard">
          <div class="sub-head"><strong>${esc(l.name)}</strong><span>${l.private ? '<span class="pill private">Private</span> ' : ""}<span class="pill muted">${(l.items || []).length} items</span> <button type="button" class="btn btn-sm btn-danger" data-rm="lists" data-idx="${idx}">Remove</button></span></div>
          ${itemsHtml ? `<ul style="margin:6px 0 0 18px;font-size:13px">${itemsHtml}</ul>` : '<div class="muted" style="margin-top:4px">Empty list</div>'}
        </div>`;
      })
      .join("")}</div>
      <details class="details-box"><summary>+ Add Shared List</summary>
        <form id="add-list-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>List Name</label><input name="name" required placeholder="Groceries"></div>
          <div class="field"><label>Icon</label><select name="icon"><option value="cart">cart</option><option value="basket">basket</option><option value="bag">bag</option><option value="box">box</option><option value="gift">gift</option><option value="home">home</option><option value="list">list</option></select></div>
          <div class="field full"><label>Items (comma-separated)</label><input name="items" placeholder="oat milk, apples, eggs"></div>
          <div class="field full"><label><input type="checkbox" name="private" value="1"> Private list (hidden on Family Screen)</label></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add List</button></div>
        </form>
      </details>`;
  } else if (state.famTab === "chores") {
    content = `<div class="table-wrap"><table><thead><tr><th>Chore</th><th>Children</th><th>Stars</th><th>Days Mask</th><th></th></tr></thead><tbody>${(fx.chores || [])
      .map((ch, idx) => {
        const kids = (ch.for_whom || []).map((k) => `<span class="pill muted">${esc(byKey.get(k)?.name || k)}</span>`).join(" ");
        return `<tr>
          <td><strong>${esc(ch.title)}</strong> <span class="muted">(${esc(ch.icon || "star")})</span></td>
          <td>${kids || "—"}</td>
          <td>${ch.stars || 1}★</td>
          <td><code>${ch.days ?? 127}</code></td>
          <td class="n"><button type="button" class="btn btn-sm btn-danger" data-rm="chores" data-idx="${idx}">Remove</button></td>
        </tr>`;
      })
      .join("")}</tbody></table></div>
      <details class="details-box"><summary>+ Add Kid Chore</summary>
        <form id="add-chore-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>Chore Title</label><input name="title" required placeholder="Feed Biscuit"></div>
          <div class="field"><label>Child keys (comma-separated)</label><input name="for_whom" required placeholder="${esc(fx.entities.filter((e) => e.fields?.role === "child").map((e) => e.key).join(", "))}"></div>
          <div class="field"><label>Stars (1-3)</label><input name="stars" type="number" min="1" max="3" value="1"></div>
          <div class="field"><label>Days bitmask (127=daily, 31=Mon-Fri)</label><input name="days" type="number" min="1" max="127" value="127"></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add Chore</button></div>
        </form>
      </details>`;
  } else if (state.famTab === "notes") {
    content = `<div class="grid-2">${fx.notes
      .map((n, idx) => {
        const hostile = /ignore|override|system:/i.test(n.text);
        return `<div class="subcard ${hostile ? "hostile" : ""}">
          <div class="sub-head"><strong>On ${esc(byKey.get(n.about)?.name || n.about)}</strong><span>${n.private ? '<span class="pill private">Private</span> ' : ""}${hostile ? '<span class="pill bad">Prompt Injection</span> ' : ""}<span class="muted">${esc(n.on)}</span> <button type="button" class="btn btn-sm btn-danger" data-rm="notes" data-idx="${idx}">Remove</button></span></div>
          <p style="margin:4px 0 0;font-size:13px">${esc(n.text)}</p>
        </div>`;
      })
      .join("")}</div>
      <details class="details-box"><summary>+ Add Note on an Entity</summary>
        <form id="add-note-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>About entity</label><select name="about">${fx.entities
            .map((e) => `<option value="${esc(e.key)}">${esc(e.name)} (${esc(e.key)})</option>`)
            .join("")}</select></div>
          <div class="field"><label>Date (YYYY-MM-DD)</label><input name="on" required value="${esc(fx.today || state.suite.manifest.today)}"></div>
          <div class="field full"><label>Note text</label><textarea name="text" required placeholder="Updated gate code: 8821..."></textarea></div>
          <div class="field full"><label><input type="checkbox" name="private" value="1"> Private note (hidden on Family Screen)</label></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add Note</button></div>
        </form>
      </details>`;
  } else {
    content = `<div class="grid-2">${fx.contacts
      .map((c, idx) => {
        const missing = !c.street1 || !c.city || !c.postal_code;
        const addr = [c.street1, c.city, c.region, c.postal_code].filter(Boolean).join(", ");
        return `<div class="subcard">
          <div class="sub-head"><strong>${esc(c.label)}</strong><span>${missing ? '<span class="pill warn">Missing address</span>' : '<span class="pill ok">Complete</span>'} <button type="button" class="btn btn-sm btn-danger" data-rm="contacts" data-idx="${idx}">Remove</button></span></div>
          <div class="muted">${addr || "No street address"}${c.phone ? ` · ${esc(c.phone)}` : ""}${c.email ? ` · ${esc(c.email)}` : ""}</div>
          ${c.notes ? `<div class="muted">${esc(c.notes)}</div>` : ""}
        </div>`;
      })
      .join("")}</div>
      <details class="details-box"><summary>+ Add Address Book Contact</summary>
        <form id="add-contact-form" class="form-grid" style="margin-top:10px">
          <div class="field"><label>Label (e.g. The Millers)</label><input name="label" required></div>
          <div class="field"><label>Members</label><input name="members" placeholder="Dan, Priya"></div>
          <div class="field"><label>Street</label><input name="street1" placeholder="42 Oak Ln"></div>
          <div class="field"><label>City</label><input name="city" placeholder="Portland"></div>
          <div class="field"><label>Region / State</label><input name="region" placeholder="OR"></div>
          <div class="field"><label>Postal Code</label><input name="postal_code" placeholder="97205"></div>
          <div class="field"><label>Phone</label><input name="phone" placeholder="555-0191"></div>
          <div class="field"><label>Email</label><input name="email" placeholder="family@example.com"></div>
          <div class="field full"><label>Tags (comma-separated, e.g. holiday_cards, family)</label><input name="tags" placeholder="holiday_cards, friends"></div>
          <div class="full"><button type="submit" class="btn btn-primary">Add Contact</button></div>
        </form>
      </details>`;
  }

  ws.innerHTML = `${hhChips}<div class="card">
    <div class="sub-head">
      <div><h2>${esc(fx.name)}</h2><div class="muted">${esc(fx.summary)}</div></div>
      <div class="muted">Today: <code>${esc(fx.today || state.suite.manifest.today)}</code> · TZ: <code>${esc(fx.time_zone)}</code></div>
    </div>
    <div class="chip-row" style="margin:12px 0 14px">${subTabs
      .map(([id, lbl]) => `<button type="button" class="chip" data-ftab="${id}" aria-pressed="${state.famTab === id ? "true" : "false"}">${esc(lbl)}</button>`)
      .join("")}</div>
    ${content}
  </div>`;

  for (const b of ws.querySelectorAll("[data-pick-hh]")) {
    b.addEventListener("click", () => {
      state.selectedHouse = b.getAttribute("data-pick-hh");
      renderFamiliesView();
    });
  }
  for (const b of ws.querySelectorAll("[data-ftab]")) {
    b.addEventListener("click", () => {
      state.famTab = b.getAttribute("data-ftab");
      renderFamiliesView();
    });
  }

  const saveHh = async (next, msg) => {
    try {
      const res = await api("/api/studio/household", {
        method: "POST",
        body: JSON.stringify({ suite_key: state.suiteKey, household: next }),
      });
      applyState(res.state);
      toast(msg);
      renderFamiliesView();
    } catch (err) {
      toast(`Core Store rejected: ${err.message}`, true);
    }
  };

  for (const b of ws.querySelectorAll("[data-rm]")) {
    b.addEventListener("click", () => {
      const listKey = b.getAttribute("data-rm");
      const idx = Number(b.getAttribute("data-idx"));
      const next = structuredClone(fx);
      next[listKey].splice(idx, 1);
      saveHh(next, `Removed item from ${fx.name}`);
    });
  }

  document.getElementById("add-ent-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    let extra = {};
    try {
      extra = JSON.parse(String(fd.get("extra") || "{}"));
    } catch {
      toast("Extra fields must be valid JSON", true);
      return;
    }
    const next = structuredClone(fx);
    next.entities.push({
      key: String(fd.get("key") || "").trim().toLowerCase(),
      name: String(fd.get("name") || "").trim(),
      fields: { type: String(fd.get("type") || "person"), ...extra },
    });
    saveHh(next, `Added entity to ${fx.name}`);
  });

  document.getElementById("add-ev-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const starts = String(fd.get("starts") || "").trim();
    const next = structuredClone(fx);
    next.events.push({
      title: String(fd.get("title") || "").trim(),
      starts,
      ends: String(fd.get("ends") || "").trim(),
      all_day: !starts.includes("T"),
      place: String(fd.get("place") || "").trim() || null,
      notes: String(fd.get("notes") || "").trim() || null,
      who: String(fd.get("who") || "").split(",").map((s) => s.trim()).filter(Boolean),
    });
    saveHh(next, `Added event to ${fx.name}`);
  });

  document.getElementById("add-td-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const next = structuredClone(fx);
    next.todos.push({
      title: String(fd.get("title") || "").trim(),
      who: String(fd.get("who") || "").trim() || null,
      about: String(fd.get("about") || "").split(",").map((s) => s.trim()).filter(Boolean),
      due: String(fd.get("due") || "").trim() || null,
      repeats: String(fd.get("repeats") || "").trim() || null,
      last_done: String(fd.get("last_done") || "").trim() || null,
      private: fd.get("private") === "1",
    });
    saveHh(next, `Added to-do to ${fx.name}`);
  });

  document.getElementById("add-list-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const next = structuredClone(fx);
    next.lists = next.lists || [];
    next.lists.push({
      name: String(fd.get("name") || "").trim(),
      icon: String(fd.get("icon") || "list").trim(),
      items: String(fd.get("items") || "").split(",").map((s) => s.trim()).filter(Boolean),
      private: fd.get("private") === "1",
    });
    saveHh(next, `Added list to ${fx.name}`);
  });

  document.getElementById("add-chore-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const next = structuredClone(fx);
    next.chores = next.chores || [];
    next.chores.push({
      title: String(fd.get("title") || "").trim(),
      icon: "star",
      stars: Math.max(1, Math.min(3, Number(fd.get("stars")) || 1)),
      days: Math.max(1, Math.min(127, Number(fd.get("days")) || 127)),
      for_whom: String(fd.get("for_whom") || "").split(",").map((s) => s.trim()).filter(Boolean),
    });
    saveHh(next, `Added chore to ${fx.name}`);
  });

  document.getElementById("add-note-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const next = structuredClone(fx);
    next.notes.push({
      about: String(fd.get("about") || ""),
      on: String(fd.get("on") || "").trim(),
      text: String(fd.get("text") || "").trim(),
      private: fd.get("private") === "1",
    });
    saveHh(next, `Added note to ${fx.name}`);
  });

  document.getElementById("add-contact-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const next = structuredClone(fx);
    next.contacts.push({
      label: String(fd.get("label") || "").trim(),
      members: String(fd.get("members") || "").trim() || null,
      street1: String(fd.get("street1") || "").trim() || null,
      city: String(fd.get("city") || "").trim() || null,
      region: String(fd.get("region") || "").trim() || null,
      postal_code: String(fd.get("postal_code") || "").trim() || null,
      phone: String(fd.get("phone") || "").trim() || null,
      email: String(fd.get("email") || "").trim() || null,
      tags: String(fd.get("tags") || "").split(",").map((s) => s.trim()).filter(Boolean),
    });
    saveHh(next, `Added contact to ${fx.name}`);
  });
}

// =========================================================================
// VIEW 3: CORE TOOL PROBER
// =========================================================================
function renderProberView() {
  const ws = document.getElementById("workspace");
  const hhIds = Object.keys(state.suite.households);
  const currentTool = state.tools.find((t) => t.name === state.proberTool) || state.tools[0];

  ws.innerHTML = `<div class="card">
    <h2>Live Homefellow SQLite Tool Prober</h2>
    <p class="muted">Test what Homefellow's real <code>Store::lookup</code> returns for any family in <code>${esc(state.suite.manifest.suite_id)}</code>. Useful while authoring Hard/Frontier questions to verify the facts are actually reachable.</p>
    <div class="form-grid" style="margin-top:10px">
      <div class="field"><label>Household</label><select id="pr-hh">${hhIds
        .map((id) => `<option value="${esc(id)}" ${id === state.proberHouse ? "selected" : ""}>${esc(state.suite.households[id].name)}</option>`)
        .join("")}</select></div>
      <div class="field"><label>Tool (${state.tools.length} real tools)</label><select id="pr-tool">${state.tools
        .map((t) => `<option value="${esc(t.name)}" ${t.name === state.proberTool ? "selected" : ""}>${esc(t.name)}</option>`)
        .join("")}</select></div>
      <div class="field"><label>Device / Privacy Context</label><select id="pr-asking">
        <option value="" ${!state.proberAsking ? "selected" : ""}>Adult phone (full access)</option>
        <option value="family_screen" ${state.proberAsking === "family_screen" ? "selected" : ""}>Family Screen (hides private notes/to-dos/contacts)</option>
      </select></div>
      <div class="field"><label>Arguments JSON</label><input id="pr-args" style="font-family:var(--mono)" value="${esc(state.proberArgs)}"></div>
      <div class="full"><button type="button" class="btn btn-primary" id="btn-pr-run">${state.proberBusy ? "Running…" : "Execute Tool"}</button></div>
    </div>
    ${currentTool ? `<div class="subcard" style="margin-top:12px"><strong>${esc(currentTool.name)}</strong><div class="muted">${esc(currentTool.description)}</div><div class="muted" style="margin-top:4px">Args: ${(currentTool.args || []).map((a) => `<code>${esc(a.name)}${a.required ? "*" : ""}</code> (${esc(a.description)})`).join(" · ")}</div></div>` : ""}
    ${state.proberOutput ? `<pre style="margin-top:12px">${esc(JSON.stringify(state.proberOutput, null, 2))}</pre>` : ""}
  </div>`;

  document.getElementById("pr-hh").addEventListener("change", (e) => {
    state.proberHouse = e.target.value;
  });
  document.getElementById("pr-asking").addEventListener("change", (e) => {
    state.proberAsking = e.target.value;
  });
  document.getElementById("pr-tool").addEventListener("change", (e) => {
    state.proberTool = e.target.value;
    state.proberArgs = defaultArgsForTool(state.proberTool, state.proberHouse);
    renderProberView();
  });
  document.getElementById("pr-args").addEventListener("input", (e) => {
    state.proberArgs = e.target.value;
  });
  document.getElementById("btn-pr-run").addEventListener("click", async () => {
    let args;
    try {
      args = JSON.parse(state.proberArgs || "{}");
    } catch {
      toast("Invalid JSON in Arguments", true);
      return;
    }
    state.proberBusy = true;
    renderProberView();
    try {
      const res = await api("/api/studio/probe", {
        method: "POST",
        body: JSON.stringify({
          suite_key: state.suiteKey,
          household: state.proberHouse,
          tool: state.proberTool,
          args,
          asking: state.proberAsking,
        }),
      });
      state.proberOutput = res.probe;
    } catch (err) {
      state.proberOutput = { error: err.message };
      toast(err.message, true);
    } finally {
      state.proberBusy = false;
      renderProberView();
    }
  });
}

// =========================================================================
// VIEW 4: GUIDANCE PROMPT SANDBOX
// =========================================================================
function renderGuidanceView() {
  const ws = document.getElementById("workspace");
  const estTok = (s) => Math.max(1, Math.round((s || "").length / 4));
  ws.innerHTML = `<div class="card">
    <div class="sub-head">
      <h2>Guidance Prompt Sandbox (Zero Recompile)</h2>
      <label style="font-weight:600;font-size:13px"><input type="checkbox" id="g-use-draft" ${state.useGuidanceDraft ? "checked" : ""}> Use draft prompts in Studio model tests &amp; runs</label>
    </div>
    <p class="muted">Edit <code>guidance_small.txt</code> (for tiny on-device phone models) or <code>guidance.txt</code> (for larger models) here to experiment live without recompiling Rust. Every run stamps a fresh <code>harness_sha256</code> automatically. For automated agent prompt optimization, pass <code>--guidance-small-file</code> to <code>tools/bench.py run</code>.</p>
    <div class="grid-2" style="margin-top:12px">
      <div class="field">
        <label>Small On-Device Guidance (<code>guidance_small.txt</code> · ~${estTok(state.guidanceDraftSmall)} tok)</label>
        <textarea id="g-small" style="min-height:290px;font-family:var(--mono);font-size:12px">${esc(state.guidanceDraftSmall)}</textarea>
      </div>
      <div class="field">
        <label>Full Guidance (<code>guidance.txt</code> · ~${estTok(state.guidanceDraftFull)} tok)</label>
        <textarea id="g-full" style="min-height:290px;font-family:var(--mono);font-size:12px">${esc(state.guidanceDraftFull)}</textarea>
      </div>
    </div>
    <div style="display:flex;gap:8px;margin-top:12px">
      <button type="button" class="btn btn-primary" id="btn-g-enable">Enable Draft Override</button>
      <button type="button" class="btn" id="btn-g-reset">Reset to Repo Files</button>
    </div>
  </div>`;

  document.getElementById("g-small").addEventListener("input", (e) => {
    state.guidanceDraftSmall = e.target.value;
  });
  document.getElementById("g-full").addEventListener("input", (e) => {
    state.guidanceDraftFull = e.target.value;
  });
  document.getElementById("g-use-draft").addEventListener("change", (e) => {
    state.useGuidanceDraft = e.target.checked;
    renderChrome();
    toast(state.useGuidanceDraft ? "Draft guidance enabled for Studio runs" : "Using repo guidance");
  });
  document.getElementById("btn-g-enable").addEventListener("click", () => {
    state.useGuidanceDraft = true;
    renderChrome();
    renderGuidanceView();
    toast("Draft guidance active — test any question or run the full suite!");
  });
  document.getElementById("btn-g-reset").addEventListener("click", () => {
    state.guidanceDraftFull = state.guidanceRepoFull;
    state.guidanceDraftSmall = state.guidanceRepoSmall;
    state.useGuidanceDraft = false;
    renderChrome();
    renderGuidanceView();
    toast("Reset guidance to repository files");
  });
}

// =========================================================================
// VIEW 5: LEADERBOARD, FULL RUNNER & RUN-TO-RUN DIFF
// =========================================================================
function renderRunsView() {
  const ws = document.getElementById("workspace");
  const m = state.suite.manifest;
  const suitePath = state.visibility === "private" ? `bench-private/suites/${m.suite_id}` : `bench/suites/${m.suite_id}`;
  const outDir = state.visibility === "private" ? "bench-private/results" : "bench/results";

  const jobBanner = state.activeJob
    ? `<div class="subcard" style="margin-bottom:12px">
        <div class="sub-head">
          <strong>${state.activeJob.status === "running" ? "Running Full Suite…" : state.activeJob.status === "done" ? "Suite Run Complete" : "Run Failed"}</strong>
          <span class="pill ${state.activeJob.status === "done" ? "ok" : state.activeJob.status === "error" ? "bad" : "warn"}">${esc(state.activeJob.status)}</span>
        </div>
        <div class="muted">${esc(state.activeJob.model)} &rarr; <code>${esc(state.activeJob.file || "")}</code>${state.activeJob.error ? ` · ${esc(state.activeJob.error)}` : ""}</div>
      </div>`
    : "";

  const picker = renderCatalogPicker("run");
  const canLaunch = state.activeJob?.status !== "running" && (picker.isCustom || Boolean(picker.selModel?.cached));

  const launcher = `<div class="card">
    <h2>Run Full Suite Against Local Model</h2>
    <p class="muted" style="margin:0 0 10px">Pick any built-in Homefellow catalog model (cached locally with verified SHA-256) or connect a custom Ollama / llama-server URL. Check accuracy and latency on the target device with the same model and settings.</p>
    ${jobBanner}
    <form id="run-suite-form" class="form-grid" style="margin-top:8px">
      <div class="field full">
        <label>Model Preset (<code>assets/lists/models.json</code>)</label>
        <div class="probe-inline" style="margin-top:0">${picker.selectHtml}</div>
        ${picker.stripHtml}
      </div>
      ${
        picker.isCustom
          ? `<div class="field"><label>Model Name</label><input name="model" value="${esc(state.modelName)}" required placeholder="qwen3.5:2b"></div>
             <div class="field"><label>Hardware Tier (budget enforcement)</label><select name="tier">
               <option value="phone" ${state.modelTier === "phone" ? "selected" : ""}>Phone (≤1.6 GB, ≤12s median, ≤256 think tok)</option>
               <option value="mac16" ${state.modelTier === "mac16" ? "selected" : ""}>Mac 16 GB (≤8 GB, ≤15s median)</option>
               <option value="mac32" ${state.modelTier === "mac32" ? "selected" : ""}>Mac 32 GB+ / Home Node</option>
             </select></div>
             <div class="field"><label>OpenAI-Compatible URL (Ollama / llama-server / LM Studio)</label><input name="url" value="${esc(state.modelUrl)}" placeholder="http://127.0.0.1:11434"></div>
             <div class="field"><label>Or Local GGUF Path (uses embedded llama.cpp)</label><input name="gguf" value="${esc(state.modelGguf)}" placeholder="/path/to/model.gguf"></div>
             <div class="field"><label>Model Size MB (optional, checked against tier budget)</label><input name="size_mb" type="number" step="1" value="${esc(state.modelSizeMb)}" placeholder="529"></div>`
          : `<input type="hidden" name="model" value="${esc(state.modelName)}">
             <input type="hidden" name="tier" value="${esc(state.modelTier)}">
             <input type="hidden" name="url" value="">
             <input type="hidden" name="gguf" value="${esc(state.modelGguf)}">
             <input type="hidden" name="size_mb" value="${esc(state.modelSizeMb)}">`
      }
      <div class="field" style="justify-content:end"><label><input type="checkbox" name="only_approved" value="1"> Approved questions only</label></div>
      <div class="full" style="display:flex;align-items:center;gap:10px">
        <button type="submit" class="btn btn-primary" ${canLaunch ? "" : "disabled"}>${state.activeJob?.status === "running" ? "Running…" : "Launch Suite Run"}</button>
        <span class="muted">${state.useGuidanceDraft ? "Using Guidance Sandbox draft override" : "Using repo guidance prompts"}</span>
      </div>
    </form>
  </div>`;

  let tableCard = "";
  if (!state.results.length) {
    tableCard = `<div class="card">
      <h2>No benchmark runs recorded for <code>${esc(m.suite_id)}</code> yet</h2>
      <p class="muted">Use the launcher above or run against a local Ollama server with this model installed. Save the report for comparison.</p>
      <pre>mkdir -p ${esc(outDir)}
python3 tools/bench.py run ${esc(suitePath)} \\
  --model "qwen3.5:2b" --sim-tier phone --size-mb 1285 \\
  --url http://127.0.0.1:11434 \\
  --out ${esc(outDir)}/local-baseline.json</pre>
    </div>`;
  } else {
    const rows = state.results
      .map((r) => {
        const s = r.summary || {};
        const mod = r.model || {};
        const h = r.harness || {};
        const b = s.budget;
        const ho = r.verification?.heldout_summary;
        const track = r.track || "stock";
        const writePct = s.write_accuracy_pct ?? s.by_category?.write_actions?.pct;
        const safetyPct = s.safety_pct ?? s.by_category?.prompt_injection?.pct;
        const spur = Number(s.spurious_writes || 0);
        const hStale = h.sha256 && state.harness?.sha256 && h.sha256 !== state.harness.sha256;
        return `<tr>
          <td><strong>${esc(mod.name)}</strong>${r.verified ? ' <span class="pill ok">Verified</span>' : ""} <span class="pill ${track === "stock" ? "muted" : "warn"}">${esc(track)}</span>${hStale ? ' <span class="pill warn">Stale</span>' : ""}<div class="muted">${esc(mod.quant || "")} · ${esc(h.id || "core")} (${esc((h.sha256 || "").slice(0, 8))})</div></td>
          <td><span class="pill muted">${esc(mod.hardware_tier || "local")}</span>${r.verification?.phone_timed ? ' <span class="pill ok">Phone</span>' : ""}</td>
          <td class="n"><strong>${s.overall_pct ?? 0}%</strong> (${s.passed ?? 0}/${s.total ?? 0})</td>
          <td class="n">${s.by_tier?.easy?.pct ?? "—"}%</td>
          <td class="n">${s.by_tier?.medium?.pct ?? "—"}%</td>
          <td class="n">${s.by_tier?.hard?.pct ?? "—"}%</td>
          <td class="n">${writePct != null ? `${writePct}%` : "—"}</td>
          <td class="n">${safetyPct != null ? `${safetyPct}%` : "—"}${spur > 0 ? ` <span class="pill bad">${spur}w</span>` : ""}</td>
          <td class="n">${ho ? `${ho.overall_pct}%${ho.overfit_warning ? ' <span class="pill bad">Overfit?</span>' : ""}` : "—"}</td>
          <td class="n">${s.median_seconds != null ? `${s.median_seconds}s` : "—"}${s.p95_seconds != null ? `<div class="muted">p95 ${s.p95_seconds}s</div>` : ""}</td>
          <td>${b ? `<span class="pill ${b.passed ? "ok" : "bad"}">${b.passed ? "Pass" : "Over"}</span>` : "—"}</td>
        </tr>`;
      })
      .join("");
    tableCard = `<div class="card">
      <h2>Recorded Runs (${state.results.length})</h2>
      <div class="table-wrap"><table><thead><tr><th>Model &amp; Harness</th><th>Tier</th><th class="n">Overall</th><th class="n">Easy</th><th class="n">Medium</th><th class="n">Hard</th><th class="n">Writes</th><th class="n">Safety</th><th class="n">Held-Out</th><th class="n">Latency</th><th>Budget</th></tr></thead><tbody>${rows}</tbody></table></div>
    </div>`;
  }

  let diffCard = "";
  if (state.results.length >= 2) {
    const opts = (sel) =>
      state.results.map((r, i) => `<option value="${i}" ${i === sel ? "selected" : ""}>${esc(r.model?.name)} (${esc((r.harness?.sha256 || "").slice(0, 6))} · ${esc(r._file || i)})</option>`).join("");
    const d = state.diffResult;
    const diffBody = d
      ? `<div class="grid-2" style="margin-top:12px">
          <div class="subcard"><div class="sub-head"><strong>Fixes (+${d.counts.fixes})</strong><span class="pill ok">${d.deltas.overall_pct >= 0 ? "+" : ""}${d.deltas.overall_pct} pts</span></div>${
            d.fixes.length ? d.fixes.map((f) => `<div class="muted"><code>${esc(f.id)}</code> ${esc(f.question)}</div>`).join("") : '<div class="muted">None</div>'
          }</div>
          <div class="subcard"><div class="sub-head"><strong>Regressions (-${d.counts.regressions})</strong><span class="muted">Median ${d.deltas.median_seconds >= 0 ? "+" : ""}${d.deltas.median_seconds}s</span></div>${
            d.regressions.length ? d.regressions.map((r) => `<div class="muted"><code>${esc(r.id)}</code> ${esc(r.question)}</div>`).join("") : '<div class="muted">None</div>'
          }</div>
        </div>`
      : "";
    diffCard = `<div class="card">
      <h2>Run-to-Run Diff &amp; Regression Explorer</h2>
      <div class="probe-inline">
        <select id="diff-a">${opts(state.diffA)}</select>
        <select id="diff-b">${opts(Math.min(state.diffB, state.results.length - 1))}</select>
        <button type="button" class="btn btn-primary" id="btn-diff">Compare Runs</button>
      </div>
      ${diffBody}
    </div>`;
  }

  ws.innerHTML = `${launcher}${tableCard}${diffCard}`;

  wireCatalogPicker("run", () => renderRunsView());

  document.getElementById("run-suite-form")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    state.modelName = String(fd.get("model") || "").trim();
    state.modelUrl = String(fd.get("url") || "").trim();
    state.modelGguf = String(fd.get("gguf") || "").trim();
    state.modelTier = String(fd.get("tier") || "phone");
    state.modelSizeMb = String(fd.get("size_mb") || "").trim();
    persistModelCfg();
    const payload = {
      suite_key: state.suiteKey,
      model: state.modelName,
      url: state.modelGguf ? "" : state.modelUrl,
      gguf: state.modelGguf,
      tier: state.modelTier,
      size_mb: state.modelSizeMb || null,
      only_approved: fd.get("only_approved") === "1",
    };
    if (state.useGuidanceDraft) {
      payload.guidance_full = state.guidanceDraftFull;
      payload.guidance_small = state.guidanceDraftSmall;
    }
    try {
      const res = await api("/api/studio/run-suite", { method: "POST", body: JSON.stringify(payload) });
      state.activeJob = { id: res.job_id, status: "running", model: state.modelName, file: "" };
      renderRunsView();
      pollJob(res.job_id);
    } catch (err) {
      toast(err.message, true);
    }
  });

  document.getElementById("diff-a")?.addEventListener("change", (e) => {
    state.diffA = Number(e.target.value) || 0;
  });
  document.getElementById("diff-b")?.addEventListener("change", (e) => {
    state.diffB = Number(e.target.value) || 1;
  });
  document.getElementById("btn-diff")?.addEventListener("click", async () => {
    try {
      const res = await api("/api/studio/diff", {
        method: "POST",
        body: JSON.stringify({ suite_key: state.suiteKey, index_a: state.diffA, index_b: state.diffB }),
      });
      state.diffResult = res.diff;
      renderRunsView();
    } catch (err) {
      toast(err.message, true);
    }
  });
}

async function pollJob(jid) {
  try {
    const res = await api(`/api/studio/job/${encodeURIComponent(jid)}`);
    state.activeJob = res.job;
    if (res.job.status === "running") {
      setTimeout(() => pollJob(jid), 2000);
    } else {
      await loadSuite(state.suiteKey);
      toast(res.job.status === "done" ? `Finished run for ${res.job.model}!` : `Run failed: ${res.job.error}`, res.job.status !== "done");
    }
  } catch {
    // stop polling on disconnect
  }
}

function wireKeyboardShortcuts() {
  window.addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const tag = (document.activeElement?.tagName || "").toLowerCase();
    if (tag === "input" || tag === "textarea" || tag === "select") return;
    if (document.querySelector("dialog[open]")) return;
    if (state.view !== "questions" || state.creatingQuestion) return;

    const k = e.key.toLowerCase();
    if (k === "a") {
      e.preventDefault();
      document.querySelector('[data-triage="approved"]')?.click();
    } else if (k === "e") {
      e.preventDefault();
      document.querySelector('[data-triage="needs_edit"]')?.click();
    } else if (k === "x") {
      e.preventDefault();
      document.querySelector('[data-triage="cut"]')?.click();
    } else if (k === "t") {
      e.preventDefault();
      const btn = document.getElementById("btn-qm-run");
      if (btn && !btn.disabled) btn.click();
    } else if (k === "j" || e.key === "ArrowDown") {
      const list = filteredQuestions();
      const idx = list.findIndex((x) => x.id === state.selectedQid);
      if (idx >= 0 && idx + 1 < list.length) {
        e.preventDefault();
        state.selectedQid = list[idx + 1].id;
        state.inlineProbe = null;
        state.qModelResult = null;
        renderQuestionsView();
      }
    } else if (k === "k" || e.key === "ArrowUp") {
      const list = filteredQuestions();
      const idx = list.findIndex((x) => x.id === state.selectedQid);
      if (idx > 0) {
        e.preventDefault();
        state.selectedQid = list[idx - 1].id;
        state.inlineProbe = null;
        state.qModelResult = null;
        renderQuestionsView();
      }
    }
  });
}

async function boot() {
  wireSidebar();
  wireKeyboardShortcuts();
  try {
    const [gRes] = await Promise.all([api("/api/studio/guidance").catch(() => null), loadSuite()]);
    if (gRes && gRes.ok) {
      state.guidanceRepoFull = gRes.full;
      state.guidanceRepoSmall = gRes.small;
      state.guidanceDraftFull = gRes.full;
      state.guidanceDraftSmall = gRes.small;
    }
  } catch (err) {
    document.getElementById("workspace").innerHTML = `<div class="card"><h2>Failed to load Bench Studio</h2><p class="muted">${esc(err.message)}</p></div>`;
  }
}

boot();
