(() => {
  "use strict";

  // Theme handled globally by motion.js

  // Mobile-only tab switcher (PC ignores this and shows full reference)
  const apiMain = document.querySelector(".api-main");
  const mTabs = document.querySelectorAll(".m-tab");

  function setMobileTab(tab) {
    if (!apiMain) return;
    apiMain.dataset.mobileTab = tab;
    mTabs.forEach((btn) => {
      const active = btn.dataset.mtab === tab;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-selected", String(active));
    });
  }

  mTabs.forEach((btn) => {
    btn.addEventListener("click", () => setMobileTab(btn.dataset.mtab));
  });

  const jumpBtn = document.getElementById("jumpTestBtn");
  if (jumpBtn) {
    jumpBtn.addEventListener("click", () => setMobileTab("test"));
  }

  const baseUrl = window.location.origin;
  const baseUrlEl = document.getElementById("baseUrl");
  if (baseUrlEl) baseUrlEl.textContent = baseUrl;

  const SNIPPETS = {
    curl: `curl -X POST ${baseUrl}/api/detect \\
  -H "Content-Type: application/json" \\
  -d '{"text": "আমি বাংলায় গান গাই, তুমি কেমন আছো?"}'`,
    js: `const res = await fetch("${baseUrl}/api/detect", {
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify({
    text: "আমি বাংলায় গান গাই, তুমি কেমন আছো?"
  })
});
const data = await res.json();
console.log(data.label, data.probability);`,
    py: `import requests

res = requests.post(
    "${baseUrl}/api/detect",
    json={"text": "আমি বাংলায় গান গাই, তুমি কেমন আছো?"},
    timeout=15,
)
print(res.json())`,
  };

  let currentLang = "curl";
  const snippetBox = document.getElementById("snippetBox");
  const copyBtn = document.getElementById("copySnippetBtn");

  function renderSnippet() {
    snippetBox.textContent = SNIPPETS[currentLang];
  }

  document.querySelectorAll("[data-lang]").forEach((btn) => {
    btn.addEventListener("click", () => {
      currentLang = btn.dataset.lang;
      document
        .querySelectorAll("[data-lang]")
        .forEach((b) => b.classList.toggle("is-selected", b === btn));
      renderSnippet();
    });
  });

  copyBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(SNIPPETS[currentLang]);
      copyBtn.textContent = "COPIED";
      setTimeout(() => (copyBtn.textContent = "COPY"), 1400);
    } catch (_) {
      copyBtn.textContent = "FAILED";
      setTimeout(() => (copyBtn.textContent = "COPY"), 1400);
    }
  });

  renderSnippet();

  // Quick GET endpoint testers
  const quickOut = document.getElementById("quickJsonOut");
  const pgText = document.getElementById("pgText");
  const pgSendBtn = document.getElementById("pgSendBtn");
  const pgStatus = document.getElementById("pgStatus");
  const pgResponse = document.getElementById("pgResponse");

  async function testGet(path, targetEl, statusEl) {
    targetEl.hidden = false;
    if (statusEl) statusEl.textContent = "GET…";
    targetEl.textContent = `GET ${path} ...`;
    try {
      const t0 = performance.now();
      const resp = await fetch(path);
      const data = await resp.json();
      const ms = (performance.now() - t0).toFixed(1);
      if (statusEl) statusEl.textContent = `HTTP ${resp.status} · ${ms} ms`;
      targetEl.textContent = JSON.stringify(data, null, 2);
    } catch (err) {
      if (statusEl) statusEl.textContent = "ERROR";
      targetEl.textContent = `// ERROR: ${err.message}`;
    }
  }

  document.getElementById("pingHealthBtn").addEventListener("click", () => testGet("/health", quickOut, null));
  document.getElementById("pingStatsBtn").addEventListener("click", () => testGet("/api/stats", quickOut, null));

  // Mobile-friendly quick chips inside Playground
  document.getElementById("mSampleBn").addEventListener("click", () => {
    pgText.value =
      "আজ বৃষ্টি থামার পর জানালার পাশে বসে হঠাৎ পুরনো কথাগুলো মনে পড়ল। রাস্তার ওপারে চায়ের দোকানে তখন রেডিও বাজছিল, আর ভেজা পিচের ওপর রিকশার বেল বেজে উঠছিল থেমে থেমে।";
  });
  document.getElementById("mSampleMix").addEventListener("click", () => {
    pgText.value =
      "ভাই, production server-এ আবার timeout মারছে! আমি logs check করলাম, cache full হয়ে গেছে।";
  });
  document.getElementById("mPingHealth").addEventListener("click", () => testGet("/health", pgResponse, pgStatus));
  document.getElementById("mPingStats").addEventListener("click", () => testGet("/api/stats", pgResponse, pgStatus));

  pgSendBtn.addEventListener("click", async () => {
    pgSendBtn.disabled = true;
    pgStatus.textContent = "SENDING…";
    pgResponse.hidden = false;
    try {
      const t0 = performance.now();
      const resp = await fetch("/api/detect", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text: pgText.value }),
      });
      const data = await resp.json();
      const ms = (performance.now() - t0).toFixed(1);
      pgStatus.textContent = `HTTP ${resp.status} · ${ms} ms`;
      pgResponse.textContent = JSON.stringify(data, null, 2);
    } catch (err) {
      pgStatus.textContent = "ERROR";
      pgResponse.textContent = String(err);
    } finally {
      pgSendBtn.disabled = false;
    }
  });
})();
