(() => {
  "use strict";

  // Theme handled globally by motion.js

  function shortSha(sha) {
    if (!sha || sha.length < 16) return sha || "—";
    return `${sha.slice(0, 12)}…${sha.slice(-6)}`;
  }

  async function copyText(text, btn) {
    const prev = btn.textContent;
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = "COPIED";
    } catch (_) {
      btn.textContent = "FAILED";
    }
    setTimeout(() => (btn.textContent = prev), 1400);
  }

  const copyPyBtn = document.getElementById("copyPyBtn");
  const pyBox = document.getElementById("pyQuickStart");
  if (copyPyBtn && pyBox) {
    copyPyBtn.addEventListener("click", () => copyText(pyBox.textContent, copyPyBtn));
  }

  fetch("/api/model-info")
    .then((r) => r.json())
    .then((data) => {
      if (data.v4_bundle) {
        const v4 = data.v4_bundle;
        document.getElementById("v4BundleName").textContent = v4.name;
        document.getElementById("v4BundleSub").textContent =
          `${v4.description} (${v4.size_human} compressed / ~7.53 MB extracted)`;
        document.getElementById("v4BundleSha").textContent = shortSha(v4.sha256);
        document.getElementById("v4BundleShaRow").hidden = false;
        document
          .getElementById("v4BundleCopyBtn")
          .addEventListener("click", (e) => copyText(v4.sha256, e.currentTarget));
      }

      if (data.bundle) {
        const b = data.bundle;
        document.getElementById("bundleName").textContent = b.name;
        document.getElementById("bundleSub").textContent =
          `${b.description} (${b.size_human} compressed / ~8.02 MB extracted)`;
        document.getElementById("bundleSha").textContent = shortSha(b.sha256);
        document.getElementById("bundleShaRow").hidden = false;
        document
          .getElementById("bundleCopyBtn")
          .addEventListener("click", (e) => copyText(b.sha256, e.currentTarget));
      }

      if (data.ultra_lite_bundle) {
        const v3 = data.ultra_lite_bundle;
        document.getElementById("v3BundleName").textContent = v3.name;
        document.getElementById("v3BundleSub").textContent =
          `${v3.description} (${v3.size_human} compressed / 4.94 MB extracted)`;
        document.getElementById("v3BundleSha").textContent = shortSha(v3.sha256);
        document.getElementById("v3BundleShaRow").hidden = false;
        document
          .getElementById("v3BundleCopyBtn")
          .addEventListener("click", (e) => copyText(v3.sha256, e.currentTarget));
      }

      const files = data.files || [];
      document.getElementById("fileCountTag").textContent = `${files.length} FILES`;
      const tbody = document.getElementById("artifactBody");
      tbody.innerHTML = files
        .map(
          (f) => `
            <tr>
              <td><code class="mono">${f.name}</code></td>
              <td class="mono">${f.size_human}</td>
              <td>${f.description}</td>
              <td>
                <div class="sha-inline">
                  <code class="sha-text" title="${f.sha256}">${shortSha(f.sha256)}</code>
                  <button type="button" class="sample-pill sha-copy" data-sha="${f.sha256}">COPY</button>
                </div>
              </td>
              <td><a href="${f.download_url}" class="sample-pill cta-link" download>DOWNLOAD ↓</a></td>
            </tr>
          `
        )
        .join("");

      tbody.querySelectorAll("[data-sha]").forEach((btn) => {
        btn.addEventListener("click", () => copyText(btn.dataset.sha, btn));
      });
    })
    .catch((err) => {
      console.error("Failed to fetch /api/model-info", err);
    });
})();
