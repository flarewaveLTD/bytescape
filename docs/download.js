// Picks the build for this computer and lets the visitor switch systems.
(function () {
  "use strict";

  const BASE = "https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.1/";
  const BUILDS = {
    mac: {
      label: "macOS",
      file: "Bytescape-2.0.1-arm64.dmg",
      size: "5 MB",
      alt: { name: ".zip", file: "Bytescape-2.0.1-arm64-mac.zip" },
      note: "For Macs with Apple Silicon, signed and notarized by Apple. Version 2.0.1, free and open source."
    },
    windows: {
      label: "Windows",
      file: "Bytescape-2.0.1.exe",
      size: "15 MB",
      alt: null,
      note: "For 64-bit Windows. A single portable file, nothing to install. Version 2.0.1, free and open source."
    },
    linux: {
      label: "Linux",
      file: "Bytescape-2.0.1.AppImage",
      size: "81 MB",
      alt: { name: ".deb", file: "Bytescape-2.0.1-amd64.deb" },
      note: "For 64-bit Linux. Version 2.0.1, free and open source."
    }
  };

  function detect() {
    const ua = navigator.userAgent.toLowerCase();
    if (/iphone|ipad|ipod|android/.test(ua)) return null;
    const platform = ((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "").toLowerCase();
    if (platform.includes("mac") || ua.includes("mac os")) return "mac";
    if (platform.includes("win") || ua.includes("windows")) return "windows";
    if (platform.includes("linux") || ua.includes("linux") || ua.includes("x11")) return "linux";
    return null;
  }

  const button = document.getElementById("get-button");
  const fileLine = document.getElementById("get-file");
  const note = document.getElementById("get-note");
  const signed = document.getElementById("get-signed");
  const radios = document.querySelectorAll('.platforms input[name="os"]');
  const legend = document.querySelector(".platforms legend");
  const detected = detect();

  function select(os) {
    const build = BUILDS[os];
    button.href = BASE + build.file;
    button.textContent = "Download for " + build.label;

    fileLine.textContent = build.file + ", " + build.size + ".";
    if (build.alt) {
      fileLine.append(" Also as ");
      const link = document.createElement("a");
      link.href = BASE + build.alt.file;
      link.textContent = build.alt.name;
      fileLine.append(link, ".");
    }

    note.textContent = build.note;
    signed.hidden = os !== "mac";

    radios.forEach((radio) => {
      radio.checked = radio.value === os;
    });
    document.querySelectorAll(".files tr[data-os]").forEach((row) => {
      row.classList.toggle("is-you", row.dataset.os === detected);
    });
  }

  radios.forEach((radio) => {
    radio.addEventListener("change", () => {
      if (radio.checked) select(radio.value);
    });
  });

  const copy = document.getElementById("verify-copy");
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(document.getElementById("verify-command").textContent);
      copy.textContent = "Copied";
    } catch {
      getSelection().selectAllChildren(document.getElementById("verify-command"));
      copy.textContent = "Selected";
    }
    setTimeout(() => (copy.textContent = "Copy"), 2000);
  });

  if (detected) legend.textContent = "Your system: " + BUILDS[detected].label + ". Pick another if you need it.";
  select(detected || "mac");
})();
