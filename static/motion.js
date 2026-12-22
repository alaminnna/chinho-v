(() => {
  "use strict";

  const TABS = [
    {
      key: "home",
      label: "HOME",
      desktopLabel: "Home",
      href: "/",
      icon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/></svg>`,
    },
    {
      key: "detect",
      label: "DETECT",
      desktopLabel: "Detect",
      href: "/detect",
      icon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>`,
    },
    {
      key: "benchmarks",
      label: "SCORES",
      desktopLabel: "Benchmarks",
      href: "/benchmarks",
      icon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20V10"/><path d="M10 20V4"/><path d="M16 20v-6"/><path d="M22 20H2"/></svg>`,
    },
    {
      key: "models",
      label: "MODELS",
      desktopLabel: "Models",
      href: "/models",
      icon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/></svg>`,
    },
    {
      key: "api",
      label: "API",
      desktopLabel: "API",
      href: "/api",
      desktopOnly: true,
      icon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m16 18 6-6-6-6"/><path d="m8 6-6 6 6 6"/></svg>`,
    },
    {
      key: "about",
      label: "ABOUT",
      desktopLabel: "About",
      href: "/about",
      desktopOnly: true,
      icon: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>`,
    },
  ];

  const reduceMotion =
    window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  function normPath(pathname) {
    return (pathname || "/").replace(/\/+$/, "") || "/";
  }

  function tabIndexForPath(pathname) {
    const p = normPath(pathname);
    if (p === "/detect") return 1;
    if (p === "/benchmarks") return 2;
    if (p === "/models") return 3;
    if (p === "/api") return 4;
    if (p === "/about") return 5;
    return 0;
  }

  // Keep dark/light theme synced globally
  function applyTheme(theme) {
    document.documentElement.setAttribute("data-theme", theme);
    document.querySelectorAll("#themeLabel").forEach((el) => {
      el.textContent = theme === "dark" ? "LIGHT" : "DARK";
    });
    try {
      localStorage.setItem("chinho-v2-theme", theme);
    } catch (_) {}
  }

  const savedTheme = (() => {
    try {
      return localStorage.getItem("chinho-v2-theme");
    } catch (_) {
      return null;
    }
  })();
  applyTheme(savedTheme === "light" ? "light" : "dark");

  // ── 1. Desktop Top Header Links + Sliding 2px Bottom Underline ─────────────
  const topbarInner = document.querySelector(".topbar-inner");
  let desktopNav = null;
  let desktopUnderline = null;
  let desktopLinks = [];

  if (topbarInner) {
    desktopNav = document.createElement("nav");
    desktopNav.className = "desktop-nav";
    desktopNav.setAttribute("aria-label", "Desktop navigation");

    desktopUnderline = document.createElement("span");
    desktopUnderline.className = "desktop-underline";
    desktopUnderline.setAttribute("aria-hidden", "true");
    desktopNav.appendChild(desktopUnderline);

    desktopLinks = TABS.map((t, idx) => {
      const a = document.createElement("a");
      a.className = "dnav-link";
      a.href = t.href;
      a.textContent = t.desktopLabel;
      a.dataset.tabIdx = String(idx);
      desktopNav.appendChild(a);
      return a;
    });

    const rightBox = topbarInner.querySelector(".topbar-right");
    if (rightBox) {
      // Remove legacy duplicate nav links inside topbar-right on desktop/mobile
      rightBox.querySelectorAll(".nav-link").forEach((el) => el.remove());

      // Add subtle INT8 · LOCAL dot badge on desktop
      if (!rightBox.querySelector(".desktop-status")) {
        const st = document.createElement("span");
        st.className = "desktop-status";
        st.innerHTML = `<span class="status-dot" aria-hidden="true"></span><span>INT8 · LOCAL</span>`;
        rightBox.insertBefore(st, rightBox.firstChild);
      }
      topbarInner.insertBefore(desktopNav, rightBox);
    }
  }

  // ── 2. Mobile Bottom Floating Pill Dock (< 960px only) ─────────────────────
  const dock = document.createElement("nav");
  dock.className = "floating-dock";
  dock.setAttribute("aria-label", "Mobile navigation");

  const indicator = document.createElement("span");
  indicator.className = "dock-indicator";
  indicator.setAttribute("aria-hidden", "true");
  dock.appendChild(indicator);

  const mobileTabs = TABS.filter((t) => !t.desktopOnly).map((t, idx) => {
    const a = document.createElement("a");
    a.className = "dock-tab";
    a.href = t.href;
    a.innerHTML = `${t.icon}<span class="dock-label">${t.label}</span>`;
    a.dataset.tabIdx = String(idx);
    a.addEventListener("pointerdown", () => {
      if (!reduceMotion) a.classList.add("is-pressed");
    });
    const rel = () => a.classList.remove("is-pressed");
    a.addEventListener("pointerup", rel);
    a.addEventListener("pointercancel", rel);
    a.addEventListener("pointerleave", rel);
    dock.appendChild(a);
    return a;
  });

  document.body.appendChild(dock);
  document.body.classList.add("has-floating-dock");

  // Shared GPU positioning
  function positionIndicators(idx, animate) {
    // Mobile pill
    if (idx < 0 || !mobileTabs[idx]) {
      indicator.style.opacity = "0";
    } else {
      const dr = dock.getBoundingClientRect();
      const tr = mobileTabs[idx].getBoundingClientRect();
      if (tr.width > 0) {
        indicator.style.transition = animate && !reduceMotion ? "" : "none";
        indicator.style.opacity = "1";
        indicator.style.transform = `translate3d(${tr.left - dr.left}px, 0, 0) scaleX(${tr.width / 100})`;
      }
    }

    // Desktop sliding 2px underline
    if (desktopUnderline && desktopNav) {
      if (idx < 0 || !desktopLinks[idx]) {
        desktopUnderline.style.opacity = "0";
      } else {
        const nr = desktopNav.getBoundingClientRect();
        const lr = desktopLinks[idx].getBoundingClientRect();
        if (lr.width > 0) {
          desktopUnderline.style.transition = animate && !reduceMotion ? "" : "none";
          desktopUnderline.style.opacity = "1";
          desktopUnderline.style.transform = `translate3d(${lr.left - nr.left}px, 0, 0) scaleX(${lr.width / 100})`;
        }
      }
    }
  }

  let activeIdx = tabIndexForPath(window.location.pathname);

  function setActiveNav(idx, animate) {
    activeIdx = idx;
    mobileTabs.forEach((a, i) => a.classList.toggle("is-active", i === idx));
    desktopLinks.forEach((a, i) => a.classList.toggle("is-active", i === idx));
    requestAnimationFrame(() => positionIndicators(idx, animate));
  }

  setActiveNav(activeIdx, false);
  window.addEventListener("resize", () => positionIndicators(activeIdx, false), { passive: true });

  // Theme toggle delegated so it always works
  document.addEventListener("click", (e) => {
    const btn = e.target.closest("#themeToggle");
    if (!btn) return;
    e.preventDefault();
    const cur = document.documentElement.getAttribute("data-theme") || "dark";
    applyTheme(cur === "dark" ? "light" : "dark");
  });

  // ── 3. Zero-Flash Smooth Client-Side SPA Router ────────────────────────────
  const SPA_ROUTES = new Set(["/", "/detect", "/benchmarks", "/models", "/api"]);
  const pageCache = new Map();
  let navToken = 0;

  function applyStagger(root) {
    if (!root || reduceMotion) return;
    const targets = root.querySelectorAll(
      ".panel, .kpi-card, .spec-cell, .arch-step, .guide-banner, .bundle-card"
    );
    targets.forEach((el, i) => {
      el.style.setProperty("--stagger-i", String(Math.min(i, 10)));
      el.classList.add("stagger-in");
    });
  }

  function runPageScripts(doc) {
    const scripts = [...doc.querySelectorAll("script[src]")];
    const pageScripts = scripts.filter((s) => {
      const src = s.getAttribute("src") || "";
      return !src.includes("motion.js");
    });
    for (const old of pageScripts) {
      const s = document.createElement("script");
      const src = old.getAttribute("src");
      s.src = src + (src.includes("?") ? "&" : "?") + "t=" + Date.now();
      s.defer = false;
      document.body.appendChild(s);
      s.onload = () => s.remove();
      s.onerror = () => s.remove();
    }
  }

  async function navigate(href, push) {
    const url = new URL(href, window.location.origin);
    const targetPath = normPath(url.pathname);
    if (!SPA_ROUTES.has(targetPath)) {
      window.location.href = href;
      return;
    }

    const currentPath = normPath(window.location.pathname);
    if (push && targetPath === currentPath) return;

    const myToken = ++navToken;
    const nextIdx = tabIndexForPath(targetPath);
    const dir =
      activeIdx >= 0 && nextIdx >= 0
        ? nextIdx > activeIdx
          ? "forward"
          : "backward"
        : "forward";

    setActiveNav(nextIdx, true);

    const main = document.querySelector("main");
    if (main && !reduceMotion) {
      main.classList.remove("page-enter-right", "page-enter-left", "page-enter-fade");
      main.classList.add(dir === "forward" ? "page-exit-left" : "page-exit-right");
    }

    try {
      let html = pageCache.get(targetPath);
      if (!html) {
        const resp = await fetch(targetPath, { headers: { "X-Chinho-SPA": "1" } });
        if (!resp.ok) {
          window.location.href = href;
          return;
        }
        html = await resp.text();
        pageCache.set(targetPath, html);
      }

      if (myToken !== navToken) return;

      const parsed = new DOMParser().parseFromString(html, "text/html");
      const newMain = parsed.querySelector("main");
      const newFooter = parsed.querySelector("footer");
      if (!newMain) {
        window.location.href = href;
        return;
      }

      if (push) {
        history.pushState({ path: targetPath }, "", targetPath);
      }

      document.title = parsed.title || document.title;

      const oldMain = document.querySelector("main");
      if (oldMain) {
        newMain.classList.add(
          reduceMotion
            ? "page-enter-fade"
            : dir === "forward"
              ? "page-enter-right"
              : "page-enter-left"
        );
        oldMain.replaceWith(newMain);
      }

      const oldFooter = document.querySelector("footer");
      if (oldFooter && newFooter) {
        oldFooter.replaceWith(newFooter);
      }

      window.scrollTo({ top: 0, behavior: "instant" });
      applyStagger(newMain);
      runPageScripts(parsed);
    } catch (_) {
      window.location.href = href;
    }
  }

  // Intercept all internal SPA links
  document.addEventListener("click", (e) => {
    if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if (e.button !== 0) return;
    const a = e.target.closest("a[href]");
    if (!a) return;
    if (a.hasAttribute("download") || a.getAttribute("target") === "_blank") return;
    const rawHref = a.getAttribute("href") || "";
    if (rawHref.startsWith("#") || rawHref.startsWith("mailto:") || rawHref.startsWith("tel:")) return;
    const url = new URL(a.href, window.location.origin);
    if (url.origin !== window.location.origin) return;
    const targetPath = normPath(url.pathname);
    if (!SPA_ROUTES.has(targetPath)) return;

    e.preventDefault();
    navigate(url.pathname + url.hash, true);
  });

  window.addEventListener("popstate", () => {
    navigate(window.location.pathname, false);
  });

  // Initial subtle stagger on first load
  applyStagger(document.querySelector("main"));
})();
