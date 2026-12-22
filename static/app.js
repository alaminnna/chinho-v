(() => {
  "use strict";

  const TICK_COUNT = 24;
  const SHORT_WARN_EN =
    "Short text detected (< 80 words). Confidence scores are most reliable on full-length Bengali text (80–100+ words).";
  const SAMPLES = {
    human:
      "নিও প্রাইম (পূর্বে নিও ক্রিকেট নামে পরিচিত) ক্রীড়া বিনোদন বিষয়ক একটি চ্যানেল। চ্যানেলটি মূলত সহোদর চ্যানেল নিও স্পোর্টস + এর সাথে নিও স্পোর্টস হিসেবে চালু করা হয়েছিল। এই চ্যানেলটি ক্রিকেট নিবেদিত হিসেবে পুনরায় নিও ক্রিকেট নাম নিয়ে ২০০৮ সালের ২ এপ্রিল চালু করা হয়। এটি নিম্বাস কমিউনিকেশনস লিমিটেড এর একটি অংশ এবং মুম্বাই, ভারতে এর সদর দফতর অবস্থিত। চ্যানেলটি বিশ্বের প্রায় ৩০টির মত দেশে সম্প্রচারিত হয়ে থাকে। নিম্বাস বাংলাদেশে অনুষ্ঠিতব্য সকল আন্তর্জাতিক ক্রিকেট খেলা একচেটিয়া সম্প্রচারের অধিকার রয়েছে। ফুটবল: বুন্দেসলিগা - জার্মান জাতীয় ফুটবল লীগ - ১ম বিভাগ টেনিস: ফ্রেঞ্চ ওপেন (নিও স্পোর্টস এর সঙ্গে যোগদান করা হয়) মিক্সড মার্শাল আর্টস: সুপার এইট লীগ (হারায় ইএসপিএন স্টার স্পোর্টস) নিও স্পোর্টস",
    ai:
      "কৃত্রিম বুদ্ধিমত্তা আধুনিক বিশ্বের অন্যতম গুরুত্বপূর্ণ প্রযুক্তিগত বিপ্লব হিসেবে বিবেচিত হচ্ছে। এটি শিক্ষা, স্বাস্থ্যসেবা, কৃষি এবং অর্থনীতির মতো বিভিন্ন ক্ষেত্রে অভূতপূর্ব পরিবর্তন নিয়ে আসছে। উদাহরণস্বরূপ, স্বাস্থ্যখাতে রোগ নির্ণয় প্রক্রিয়াকে আরও দ্রুত এবং নির্ভুল করতে এআই-ভিত্তিক প্রযুক্তি ব্যবহৃত হচ্ছে। তবে এই প্রযুক্তির যথাযথ ব্যবহার নিশ্চিত করতে হলে নৈতিক নীতিমালা প্রণয়ন, তথ্য সুরক্ষা জোরদার করা এবং দক্ষ মানবসম্পদ গড়ে তোলা অপরিহার্য। পরিশেষে বলা যায়, সঠিক পরিকল্পনা ও সমন্বিত উদ্যোগের মাধ্যমে আমরা একটি টেকসই ভবিষ্যৎ গড়ে তুলতে পারি।",
    banglish:
      "আমি গতকাল রাতে একটি নতুন project শুরু করেছি, নাম দিয়েছে Chinho। প্রথমে ভেবেছিলাম Python FastAPI দিয়ে server বানাব, কিন্তু RAM usage বেশি হচ্ছিল। পরে Rust Axum আর ONNX Runtime ব্যবহার করে দেখলাম মাত্র 7.27 MB model load হয় এবং CPU তে 30 ms এর নিচে response পাওয়া যায়! আমার laptop এ Ubuntu বা Docker নেই, Windows PowerShell দিয়েই সব build করে test করেছি। ফোনে একই Wi-Fi দিয়ে localhost IP খুলে চেক করলাম—dark mode এবং light mode দুটোই এখন একদম clean লাগছে। কিছু ছোটখাটো CSS bug ছিল, ওগুলোও fix করে দিয়েছি।",
  };

  const $ = (id) => document.getElementById(id);

  const inputText = $("inputText");
  const wordCountEl = $("wordCount");
  const charCountEl = $("charCount");
  const scriptTagEl = $("scriptTag");
  const clearBtn = $("clearBtn");
  const analyzeBtn = $("analyzeBtn");
  const analyzeLabel = $("analyzeLabel");
  const errorBox = $("errorBox");
  const liveWarning = $("liveWarning");
  const stateTag = $("stateTag");
  const standbyState = $("standbyState");
  const resultState = $("resultState");
  const probReadout = $("probReadout");
  const verdictPill = $("verdictPill");
  const meterTrack = $("meterTrack");
  const meterTicks = $("meterTicks");
  const axisThreshold = $("axisThreshold");
  const warningBox = $("warningBox");
  const valWords = $("valWords");
  const valConfidence = $("valConfidence");
  const valLatency = $("valLatency");
  const valThreshold = $("valThreshold");
  const sigBurstiness = $("sigBurstiness");
  const sigTtr = $("sigTtr");
  const sigPunct = $("sigPunct");
  const sigScript = $("sigScript");
  // Theme handled globally by motion.js

  let activeController = null;
  let selectedModel = "v4";
  const MODEL_BADGES = {
    v4: "ACTIVE: CHINHO V4 · 6.79 MB · INT8",
    v3: "ACTIVE: CHINHO V3 FLASH · 4.20 MB · INT8",
    v2: "ACTIVE: CHINHO V2 · 7.27 MB · INT8",
  };
  const activeModelText = $("activeModelText");
  const resultModelPill = $("resultModelPill");

  const modelSelect = $("modelSelect");
  if (modelSelect) {
    selectedModel = modelSelect.value || "v4";
    modelSelect.addEventListener("change", () => {
      selectedModel = modelSelect.value;
      if (activeModelText) {
        activeModelText.textContent = MODEL_BADGES[selectedModel] || selectedModel.toUpperCase();
      }
    });
  }

  // Build 24 segmented meter ticks once
  const ticks = [];
  for (let i = 0; i < TICK_COUNT; i++) {
    const t = document.createElement("div");
    t.className = "tick";
    meterTicks.appendChild(t);
    ticks.push(t);
  }

  // Theme toggle delegated in motion.js

  function detectScript(text) {
    let bn = 0;
    let lat = 0;
    for (const ch of text) {
      const cp = ch.codePointAt(0);
      if (cp >= 0x0980 && cp <= 0x09ff) bn++;
      else if ((cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122)) lat++;
    }
    const total = bn + lat;
    if (total === 0) return "—";
    if (bn / total >= 0.85) return "BN";
    if (lat / total >= 0.85) return "EN";
    return "MIX";
  }

  function updateCounters() {
    const raw = inputText.value;
    const trimmed = raw.trim();
    const words = trimmed ? trimmed.split(/\s+/).filter(Boolean).length : 0;
    wordCountEl.textContent = String(words);
    charCountEl.textContent = String(Array.from(raw).length);
    scriptTagEl.textContent = trimmed ? detectScript(trimmed) : "—";

    if (liveWarning) {
      if (words > 0 && words < 80) {
        liveWarning.textContent = SHORT_WARN_EN;
        liveWarning.classList.add("amber-warning");
        liveWarning.classList.toggle("is-urgent", words < 30);
        liveWarning.hidden = false;
      } else {
        liveWarning.hidden = true;
      }
    }
  }

  function showError(msg) {
    errorBox.textContent = msg;
    errorBox.hidden = false;
  }

  function hideError() {
    errorBox.hidden = true;
    errorBox.textContent = "";
  }

  function setScanning(active) {
    analyzeBtn.disabled = active;
    analyzeBtn.classList.toggle("is-scanning", active);
    analyzeLabel.textContent = active ? "SCANNING" : "ANALYZE";
    stateTag.textContent = active ? "SCANNING" : stateTag.dataset.last || "STANDBY";
  }

  function renderMeter(probPct, state, isLowRel) {
    const lit = Math.round((probPct / 100) * TICK_COUNT);
    meterTrack.setAttribute("aria-valuenow", String(Math.round(probPct)));
    meterTrack.classList.toggle("is-low-rel", Boolean(isLowRel));
    ticks.forEach((tick, idx) => {
      tick.className = "tick";
      if (idx < lit) {
        setTimeout(() => {
          tick.classList.add("is-on");
          if (state === "ai") tick.classList.add("is-ai");
          else if (state === "uncertain") tick.classList.add("is-uncertain");
          else tick.classList.add("is-human");
        }, idx * 12);
      }
    });
  }

  async function analyze() {
    const text = inputText.value.trim();
    hideError();
    if (!text) {
      showError("অনুগ্রহ করে কিছু বাংলা বা Banglish লেখা দিন।");
      inputText.focus();
      return;
    }

    if (activeController) activeController.abort();
    activeController = new AbortController();
    setScanning(true);

    try {
      const resp = await fetch("/api/detect", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text, model: selectedModel }),
        signal: activeController.signal,
      });

      const data = await resp.json().catch(() => ({}));
      if (!resp.ok) {
        showError(data.message || `ERROR ${resp.status}`);
        return;
      }

      const prob = Math.max(0, Math.min(1, Number(data.probability)));
      const probPct = prob * 100;
      const wordCount = Number(data.word_count ?? 0);
      const isLowRel = wordCount < 80;
      const thr = 0.65;

      // Honest 3-state verdict using 0.65 threshold
      let state = "human";
      let verdictText = "HUMAN";
      if (prob >= 0.65) {
        state = "ai";
        verdictText = "AI-GENERATED";
      } else if (prob >= 0.45) {
        state = "uncertain";
        verdictText = "UNCERTAIN / MIXED";
      }

      probReadout.textContent = `${probPct.toFixed(1)}%`;
      const reliabilityPill = $("reliabilityPill");
      if (reliabilityPill) {
        reliabilityPill.hidden = !isLowRel;
      }
      if (resultModelPill && data.model_used) {
        resultModelPill.textContent = `${data.model_used.toUpperCase()} · ${Number(data.latency_ms).toFixed(1)} MS`;
      }
      const badgeModel = $("badgeModel");
      const badgeLatency = $("badgeLatency");
      const badgeThr = $("badgeThr");
      if (badgeModel) badgeModel.textContent = `MODEL: ${data.model_used || selectedModel}`;
      if (badgeLatency) badgeLatency.textContent = `${Number(data.latency_ms).toFixed(1)} ms CPU`;
      if (badgeThr) badgeThr.textContent = `THRESHOLD: ${thr.toFixed(2)}`;
      verdictPill.textContent = verdictText;
      verdictPill.className = `verdict-pill is-${state}`;

      valWords.textContent = String(wordCount);
      valConfidence.textContent = isLowRel ? "LOW" : String(data.confidence_tier);
      valLatency.textContent = `${Number(data.latency_ms).toFixed(1)} ms`;
      valThreshold.textContent = thr.toFixed(2);
      axisThreshold.textContent = `THR 65%`;

      if (isLowRel) {
        warningBox.textContent = SHORT_WARN_EN;
        warningBox.classList.add("amber-warning");
        warningBox.classList.toggle("is-urgent", wordCount < 30);
        warningBox.hidden = false;
      } else {
        warningBox.hidden = true;
      }

      const s = data.signals || {};
      const b = data.script_breakdown || {};
      sigBurstiness.textContent = Number(s.burstiness_cv ?? 0).toFixed(3);
      sigTtr.textContent = Number(s.lexical_diversity ?? 0).toFixed(3);
      sigPunct.textContent = Number(s.punctuation_ratio ?? 0).toFixed(3);
      sigScript.textContent = `${Math.round((b.bengali ?? 0) * 100)}% / ${Math.round((b.latin ?? 0) * 100)}% / ${Math.round((b.digit ?? 0) * 100)}%`;

      stateTag.dataset.last = "COMPLETE";
      standbyState.hidden = true;
      resultState.hidden = false;

      requestAnimationFrame(() => renderMeter(probPct, state, isLowRel));
    } catch (err) {
      if (err && err.name === "AbortError") return;
      showError("সার্ভারের সাথে সংযোগ করা যায়নি।");
    } finally {
      setScanning(false);
    }
  }

  inputText.addEventListener("input", updateCounters);
  analyzeBtn.addEventListener("click", analyze);
  inputText.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      analyze();
    }
  });

  clearBtn.addEventListener("click", () => {
    inputText.value = "";
    updateCounters();
    hideError();
    stateTag.dataset.last = "STANDBY";
    stateTag.textContent = "STANDBY";
    resultState.hidden = true;
    standbyState.hidden = false;
    inputText.focus();
  });

  $("sampleHumanBtn").addEventListener("click", () => {
    inputText.value = SAMPLES.human;
    updateCounters();
    hideError();
  });
  $("sampleAiBtn").addEventListener("click", () => {
    inputText.value = SAMPLES.ai;
    updateCounters();
    hideError();
  });
  $("sampleBanglishBtn").addEventListener("click", () => {
    inputText.value = SAMPLES.banglish;
    updateCounters();
    hideError();
  });

  updateCounters();
})();
