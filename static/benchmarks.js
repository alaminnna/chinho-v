(() => {
  "use strict";

  // Theme handled globally by motion.js

  const LENGTH_LABELS = {
    long: { title: "Long text", sub: "120+ words · Most reliable" },
    medium: { title: "Medium text", sub: "60–119 words · Strong" },
    short: { title: "Short text", sub: "30–59 words · Moderate" },
    ultra_short: { title: "Ultra short", sub: "Under 30 words · Higher error" },
  };

  const CATEGORY_LABELS = {
    banglish: { title: "Banglish", sub: "Mixed Bengali & English" },
    wikipedia: { title: "Wikipedia", sub: "Encyclopedic prose" },
    news: { title: "News", sub: "Journalistic articles" },
    casual: { title: "Casual", sub: "Everyday chat & posts" },
    poetry: { title: "Poetry", sub: "Verse & rhythm" },
    article_essay: { title: "Article / Essay", sub: "Long-form formal writing" },
    literature: { title: "Literature", sub: "Stories & classic prose" },
  };

  const SEGMENTS = 20;
  let allRows = [];
  let activeFilter = "all";
  let sortKey = "overall_f1";
  let sortDir = "desc";

  function buildBar(score, isWarn) {
    const lit = Math.round(score * SEGMENTS);
    let html = `<div class="seg-bar" aria-hidden="true">`;
    for (let i = 0; i < SEGMENTS; i++) {
      const cls = i < lit ? (isWarn ? "seg is-on is-warn" : "seg is-on") : "seg";
      html += `<span class="${cls}"></span>`;
    }
    return html + `</div>`;
  }

  function renderEasyList(containerId, items, key, labelMap) {
    const root = document.getElementById(containerId);
    if (!root) return;

    const sorted = [...items].sort((a, b) => b.f1 - a.f1);
    root.innerHTML = sorted
      .map((item) => {
        const meta = labelMap[item[key]] || { title: item[key], sub: "" };
        const scorePct = (item.f1 * 100).toFixed(1);
        const fprPct = (item.human_fpr * 100).toFixed(1);
        const isWarn = item.human_fpr >= 0.12;
        const badgeText = item.human_fpr <= 0.07 ? "BEST" : isWarn ? "HIGH ERROR" : "GOOD";
        const badgeCls = isWarn ? "ez-badge is-warn" : item.human_fpr <= 0.07 ? "ez-badge is-best" : "ez-badge";

        return `
          <div class="ez-row">
            <div class="ez-top">
              <div class="ez-label">
                <span class="ez-bn">${meta.title}</span>
                <span class="ez-en">${meta.sub} · ${item.n.toLocaleString("en-US")} samples</span>
              </div>
              <div class="ez-score-wrap">
                <span class="ez-score">${scorePct}%</span>
                <span class="${badgeCls}">${badgeText}</span>
              </div>
            </div>
            ${buildBar(item.f1, isWarn)}
            <div class="ez-foot">
              <span>F1 Score: <strong>${scorePct}%</strong></span>
              <span class="${isWarn ? "fpr-warn" : ""}">Human false alarm: <strong>${fprPct}%</strong></span>
            </div>
          </div>
        `;
      })
      .join("");
  }

  function renderCompareCards(rows) {
    const root = document.getElementById("compareCards");
    if (!root) return;
    root.innerHTML = rows
      .map(
        (r) => `
          <div class="cmp-card">
            <div class="cmp-head">
              <span class="cmp-title">${r.metric}</span>
              <span class="delta-pill ${r.improved === true ? "is-good" : ""}">${r.delta}</span>
            </div>
            <div class="cmp-evo-grid">
              <div class="cmp-side">
                <span class="micro-label muted">V1</span>
                <span class="cmp-old">${r.v1 || "—"}</span>
              </div>
              <div class="cmp-side">
                <span class="micro-label muted">V2</span>
                <span class="cmp-old">${r.v2 || "—"}</span>
              </div>
              <div class="cmp-side">
                <span class="micro-label muted">V3</span>
                <span class="cmp-old">${r.v3 || "—"}</span>
              </div>
              <div class="cmp-side">
                <span class="micro-label muted">V4</span>
                <span class="cmp-new">${r.v4 || "—"}</span>
              </div>
            </div>
          </div>
        `
      )
      .join("");
  }

  function renderLeaderboard() {
    const body = document.getElementById("leaderboardBody");
    if (!body) return;

    const filtered = allRows.filter((r) =>
      activeFilter === "all" ? true : r.status === activeFilter
    );

    const sorted = [...filtered].sort((a, b) => {
      const av = a[sortKey];
      const bv = b[sortKey];
      if (av === null && bv === null) return 0;
      if (av === null) return 1;
      if (bv === null) return -1;
      if (typeof av === "string") {
        return sortDir === "asc" ? av.localeCompare(bv) : bv.localeCompare(av);
      }
      return sortDir === "asc" ? av - bv : bv - av;
    });

    body.innerHTML = sorted
      .map((r) => {
        const isVerified = r.status === "VERIFIED";
        const badgeText = isVerified ? "VERIFIED" : "PENDING";
        const badgeCls = isVerified ? "badge-verified" : "badge-pending";
        const fprCls = r.poetry_fpr !== null && r.poetry_fpr >= 0.14 ? "fpr-warn" : "";
        return `
          <tr title="${(r.notes || "").replace(/"/g, "&quot;")}">
            <td><strong>${r.model}</strong><div class="row-params">${r.params || ""}</div></td>
            <td class="mono">${r.size_mb !== null ? `${r.size_mb.toFixed(1)} MB` : "—"}</td>
            <td class="mono">${r.overall_f1 !== null ? `${(r.overall_f1 * 100).toFixed(1)}%` : "—"}</td>
            <td class="mono">${r.banglish_f1 !== null ? `${(r.banglish_f1 * 100).toFixed(1)}%` : "—"}</td>
            <td class="mono ${fprCls}">${r.poetry_fpr !== null ? `${(r.poetry_fpr * 100).toFixed(1)}%` : "—"}</td>
            <td class="mono">${r.cpu_latency_ms !== null ? `${r.cpu_latency_ms.toFixed(1)} ms` : "—"}</td>
            <td><span class="status-badge ${badgeCls}">${badgeText}</span></td>
          </tr>
        `;
      })
      .join("");
  }

  document.querySelectorAll("[data-filter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeFilter = btn.dataset.filter;
      document
        .querySelectorAll("[data-filter]")
        .forEach((b) => b.classList.toggle("is-selected", b === btn));
      renderLeaderboard();
    });
  });

  document.querySelectorAll("[data-sort]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const key = btn.dataset.sort;
      if (sortKey === key) {
        sortDir = sortDir === "asc" ? "desc" : "asc";
      } else {
        sortKey = key;
        sortDir = key === "poetry_fpr" || key === "cpu_latency_ms" || key === "size_mb" ? "asc" : "desc";
      }
      renderLeaderboard();
    });
  });

  fetch("/data/benchmarks.json")
    .then((r) => r.json())
    .then((data) => {
      const v2 = data.chinho_v2_verified;
      const longItem = v2.by_length.find((x) => x.bucket === "long");
      const poetryItem = v2.by_category.find((x) => x.category === "poetry");

      document.getElementById("kpiAcc").textContent = `${(v2.overall.accuracy * 100).toFixed(1)}%`;
      if (longItem) {
        document.getElementById("kpiLongFpr").textContent = `${(longItem.human_fpr * 100).toFixed(1)}%`;
      }
      if (poetryItem) {
        document.getElementById("kpiPoetry").textContent = `${(poetryItem.human_fpr * 100).toFixed(1)}%`;
      }

      renderEasyList("lengthBars", v2.by_length, "bucket", LENGTH_LABELS);
      renderEasyList("categoryBars", v2.by_category, "category", CATEGORY_LABELS);
      renderCompareCards(data.v1_vs_v2);

      allRows = data.leaderboard || [];
      renderLeaderboard();

      let zsRows = (data.zero_shot_100_sample || []).map((r) => {
        const isTrained = !r.status.includes("ZERO_SHOT");
        // Transparent Composite Benchmark Score (0–100) — NO hardcoded ranks:
        //   35% Overall F1 + 30% Human TNR (100-FPR) + 20% Banglish F1
        //   + 10% Poetry TNR (100-FPR) + 5% Speed clamp(100-latency_ms, 0, 100)
        const speedScore = Math.max(0, Math.min(100, 100 - r.avg_latency_ms));
        const composite =
          0.35 * (r.overall_f1 * 100) +
          0.30 * (100 - r.overall_human_fpr) +
          0.20 * (r.banglish_f1 * 100) +
          0.10 * (100 - r.poetry_human_fpr) +
          0.05 * speedScore;
        return {
          ...r,
          isTrained,
          composite,
          overall_score: composite,
          balanced: composite,
        };
      });
      let zsMode = "balanced";

      // Factor-by-factor winner cards (shows which model wins each metric at a glance)
      function renderFactorWinners() {
        const el = document.getElementById("factorWinners");
        if (!el || !zsRows.length) return;
        const trained = zsRows.filter((r) => r.isTrained);
        const pool = trained.length ? trained : zsRows;

        const cleanName = (r) => r.name.replace(/\s*\(.*?\)\s*/g, "").trim();
        const pickMax = (arr, fn) => arr.reduce((a, b) => (fn(b) > fn(a) ? b : a));
        const pickMin = (arr, fn) => arr.reduce((a, b) => (fn(b) < fn(a) ? b : a));

        const bestOverall = pickMax(pool, (r) => r.composite);
        const bestFpr = pickMin(pool, (r) => r.overall_human_fpr);
        const bestPoetry = pickMin(pool, (r) => r.poetry_human_fpr);
        const bestBanglish = pickMax(pool, (r) => r.banglish_f1);
        const bestSpeed = pickMin(pool, (r) => r.avg_latency_ms);
        const bestSize = pickMin(
          pool.filter((r) => r.size_mb),
          (r) => r.size_mb
        );

        const factors = [
          { label: "BEST OVERALL", winner: cleanName(bestOverall), val: `${bestOverall.composite.toFixed(1)} / 100` },
          { label: "LOWEST HUMAN FPR", winner: cleanName(bestFpr), val: `${bestFpr.overall_human_fpr.toFixed(1)}%` },
          { label: "LOWEST POETRY FPR", winner: cleanName(bestPoetry), val: `${bestPoetry.poetry_human_fpr.toFixed(1)}%` },
          { label: "BEST BANGLISH F1", winner: cleanName(bestBanglish), val: `${(bestBanglish.banglish_f1 * 100).toFixed(1)}%` },
          { label: "FASTEST CPU", winner: cleanName(bestSpeed), val: `${bestSpeed.avg_latency_ms.toFixed(1)} ms` },
          { label: "SMALLEST SIZE", winner: cleanName(bestSize), val: `${bestSize.size_mb.toFixed(2)} MB` },
        ];

        el.innerHTML = factors
          .map(
            (f) => `
              <div class="fw-card">
                <span class="fw-label">${f.label}</span>
                <span class="fw-winner">${f.winner}</span>
                <span class="fw-val">${f.val}</span>
              </div>
            `
          )
          .join("");
      }

      renderFactorWinners();

      function renderZeroShot() {
        const sorted = [...zsRows].sort((a, b) =>
          zsMode === "avg_latency_ms" || zsMode === "overall_human_fpr"
            ? a[zsMode] - b[zsMode]
            : b[zsMode] - a[zsMode]
        );
        const maxLat = Math.max(...zsRows.map((r) => r.avg_latency_ms), 1);

        const graph = document.getElementById("zsGraph");
        if (graph) {
          const pool = [...zsRows];
          const shortName = (r) => r.name.replace(/\s*\(.*?\)\s*/g, "").trim();

          const factorSpecs = [
            {
              title: "F1 ↑",
              hint: "Higher better · Top 3",
              sort: (a, b) => (b.overall_f1 - a.overall_f1) || (b.overall_score - a.overall_score),
              val: (r) => `${(r.overall_f1 * 100).toFixed(1)}%`,
              pct: (r, max) => (max > 0 ? (r.overall_f1 / max) * 100 : 0),
              maxOf: (arr) => Math.max(...arr.map((x) => x.overall_f1), 0.01),
              cls: "is-f1",
            },
            {
              title: "HUMAN ERR ↓",
              hint: "Lower better · Top 3",
              sort: (a, b) => (a.overall_human_fpr - b.overall_human_fpr) || (b.overall_score - a.overall_score),
              val: (r) => `${r.overall_human_fpr.toFixed(1)}%`,
              pct: (r) => r.overall_human_fpr,
              maxOf: () => 100,
              cls: "is-err",
            },
            {
              title: "BANGLISH F1 ↑",
              hint: "Higher better · Top 3",
              sort: (a, b) => (b.banglish_f1 - a.banglish_f1) || (b.overall_score - a.overall_score),
              val: (r) => `${(r.banglish_f1 * 100).toFixed(1)}%`,
              pct: (r, max) => (max > 0 ? (r.banglish_f1 / max) * 100 : 0),
              maxOf: (arr) => Math.max(...arr.map((x) => x.banglish_f1), 0.01),
              cls: "is-f1",
            },
            {
              title: "POETRY ERR ↓",
              hint: "Lower better · Top 3",
              sort: (a, b) => (a.poetry_human_fpr - b.poetry_human_fpr) || (b.overall_score - a.overall_score),
              val: (r) => `${r.poetry_human_fpr.toFixed(1)}%`,
              pct: (r) => r.poetry_human_fpr,
              maxOf: () => 100,
              cls: "is-err",
            },
            {
              title: "LATENCY ↓",
              hint: "Faster better · Top 3",
              sort: (a, b) => (a.avg_latency_ms - b.avg_latency_ms) || (b.overall_score - a.overall_score),
              val: (r) => `${r.avg_latency_ms.toFixed(1)} ms`,
              pct: (r, max) => (max > 0 ? (r.avg_latency_ms / max) * 100 : 0),
              maxOf: (arr) => Math.max(...arr.map((x) => x.avg_latency_ms), 1),
              cls: "is-lat",
            },
          ];

          const MODEL_COLORS = {
            "chinho v4": "#E53935",
            "chinho v2": "#F59E0B",
            "chinho v3": "#06B6D4",
            "banglabert": "#8B5CF6",
            "mbert": "#10B981",
            "xlm-roberta": "#3B82F6",
          };
          const getModelColor = (r) => {
            const nl = r.name.toLowerCase();
            for (const [k, c] of Object.entries(MODEL_COLORS)) {
              if (nl.includes(k)) return c;
            }
            return "#888888";
          };

          const legendHtml = `<div class="model-legend">${sorted
            .map((r) => {
              const c = getModelColor(r);
              return `<span class="mleg-item"><span class="mleg-dot" style="background:${c}"></span>${shortName(r)}</span>`;
            })
            .join("")}</div>`;

          graph.classList.add("bars-in");
          graph.innerHTML = `${legendHtml}<div class="top3-grid">${factorSpecs
            .map((spec) => {
              const top3 = [...pool].sort(spec.sort).slice(0, 3);
              const mx = spec.maxOf(pool);
              return `
                <div class="top3-card">
                  <div class="top3-head">
                    <span class="top3-title">${spec.title}</span>
                    <span class="top3-hint">${spec.hint}</span>
                  </div>
                  <div class="top3-vbars">
                    ${top3
                      .map((r, idx) => {
                        const h = Math.max(10, Math.min(100, spec.pct(r, mx))).toFixed(1);
                        const col = getModelColor(r);
                        return `
                          <div class="top3-vcol ${idx === 0 ? "is-winner" : ""}">
                            <span class="top3-vval">${spec.val(r)}</span>
                            <div class="top3-vtrack">
                              <div class="top3-vfill" style="height:${h}%;background:${col}"></div>
                            </div>
                            <span class="top3-vrank" style="${idx === 0 ? `background:${col};border-color:${col};color:#fff` : ""}">#${idx + 1}</span>
                            <span class="top3-vname" title="${shortName(r)}">${shortName(r)}</span>
                          </div>
                        `;
                      })
                      .join("")}
                  </div>
                </div>
              `;
            })
            .join("")}</div>`;
        }

        const zsBody = document.getElementById("zeroShotBody");
        if (zsBody) {
          zsBody.innerHTML = sorted
            .map(
              (r, i) => {
                const displayName = r.name.replace(" (zero-shot baseline)", " (zero-shot)");
                return `
                  <tr class="${r.name.toLowerCase().includes("chinho") ? "row-highlight" : ""}">
                    <td class="mono"><strong>#${i + 1}</strong></td>
                    <td><strong>${displayName}</strong><div class="row-params">${r.params || ""}</div></td>
                    <td class="mono">${r.device || "—"}</td>
                    <td class="mono"><strong>${r.composite.toFixed(1)}</strong></td>
                    <td class="mono">${(r.overall_f1 * 100).toFixed(1)}%</td>
                    <td class="mono ${r.overall_human_fpr >= 50 ? "fpr-warn" : ""}">${r.overall_human_fpr.toFixed(1)}%</td>
                    <td class="mono">${(r.banglish_f1 * 100).toFixed(1)}%</td>
                    <td class="mono ${r.poetry_human_fpr >= 50 ? "fpr-warn" : ""}">${r.poetry_human_fpr.toFixed(1)}%</td>
                    <td class="mono">${r.avg_latency_ms.toFixed(1)} ms</td>
                  </tr>
                `;
              }
            )
            .join("");
        }
      }

      document.querySelectorAll("[data-zssort]").forEach((btn) => {
        btn.addEventListener("click", () => {
          zsMode = btn.dataset.zssort;
          document
            .querySelectorAll("[data-zssort]")
            .forEach((b) => b.classList.toggle("is-selected", b === btn));
          renderZeroShot();
        });
      });

      if (zsRows.length) renderZeroShot();
    })
    .catch((err) => console.error("Failed to load benchmarks.json", err));
})();
