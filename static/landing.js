(() => {
  "use strict";

  // Theme handled globally by motion.js

  // Telemetry ticker
  const tickerEl = document.getElementById("tickerText");
  const phrases = [
    "INT8 QUANTIZED · 7.27 MB",
    "88.63% ACCURACY",
    "25.39 MS CPU",
    "28 LENGTH-DEBIASED FEATURES",
  ];
  let idx = 0;
  let charIdx = phrases[0].length;
  let deleting = false;

  const reduceMotion =
    window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  if (!reduceMotion && tickerEl) {
    setTimeout(() => {
      deleting = true;
      const step = () => {
        const target = phrases[idx];
        if (deleting) {
          charIdx--;
          tickerEl.textContent = target.slice(0, charIdx);
          if (charIdx <= 0) {
            deleting = false;
            idx = (idx + 1) % phrases.length;
            setTimeout(step, 180);
            return;
          }
          setTimeout(step, 24);
        } else {
          charIdx++;
          tickerEl.textContent = target.slice(0, charIdx);
          if (charIdx >= target.length) {
            deleting = true;
            setTimeout(step, 2100);
            return;
          }
          setTimeout(step, 36);
        }
      };
      step();
    }, 1800);
  }

  // Count-up animation on scroll
  function animateCount(el) {
    const target = parseFloat(el.dataset.target || "0");
    const decimals = parseInt(el.dataset.decimals || "0", 10);
    const useComma = el.dataset.comma === "true";
    if (reduceMotion) {
      el.textContent = useComma
        ? Math.round(target).toLocaleString("en-US")
        : target.toFixed(decimals);
      return;
    }
    const duration = 700;
    const start = performance.now();
    const tick = (now) => {
      const p = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - p, 3);
      const val = target * eased;
      el.textContent = useComma
        ? Math.round(val).toLocaleString("en-US")
        : val.toFixed(decimals);
      if (p < 1) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  }

  const revealEls = document.querySelectorAll(".reveal-on-scroll");
  if ("IntersectionObserver" in window) {
    const obs = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          entry.target.classList.add("is-visible");
          entry.target.querySelectorAll(".count-up").forEach((el) => {
            if (!el.dataset.done) {
              el.dataset.done = "1";
              animateCount(el);
            }
          });
          obs.unobserve(entry.target);
        }
      },
      { threshold: 0.15 }
    );
    revealEls.forEach((el) => obs.observe(el));
  } else {
    revealEls.forEach((el) => {
      el.classList.add("is-visible");
      el.querySelectorAll(".count-up").forEach(animateCount);
    });
  }
})();
