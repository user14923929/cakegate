// CakeGate widget.
//
// Talks to the backend at /api/challenge and /api/verify, solves the
// proof-of-work puzzle in the browser, and renders a baking animation
// while it works. No dependencies, plain browser APIs only.

const API_BASE = ""; // same-origin; change if backend is hosted elsewhere

const startBtn = document.getElementById("start-btn");
const statusText = document.getElementById("status-text");
const cakeProgress = document.getElementById("cake-progress");
const bakedCake = document.getElementById("baked-cake");
const ovenWindow = document.querySelector(".oven-window");
const resultBox = document.getElementById("result");
const honeypotInput = document.getElementById("honeypot-input");
const langSelect = document.getElementById("lang-select");

let translations = {};
let currentLang = "en";

async function loadLocale(lang) {
  const res = await fetch(`locales/${lang}.json`);
  translations = await res.json();
  currentLang = lang;
  document.documentElement.lang = lang;
  applyTranslations();
}

function applyTranslations() {
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (translations[key]) {
      el.textContent = translations[key];
    }
  });
}

function t(key, fallback) {
  return translations[key] || fallback || key;
}

async function sha256Hex(message) {
  const data = new TextEncoder().encode(message);
  const hashBuffer = await crypto.subtle.digest("SHA-256", data);
  return Array.from(new Uint8Array(hashBuffer))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

/**
 * Mines a nonce such that sha256(challenge + nonce) starts with
 * `difficulty` zero hex characters. Yields to the event loop
 * periodically so the UI (and the progress bar) can update.
 */
async function minePow(challenge, difficulty, onProgress) {
  const prefix = "0".repeat(difficulty);
  let nonce = 0;

  while (true) {
    const candidate = String(nonce);
    const digest = await sha256Hex(challenge + candidate);
    if (digest.startsWith(prefix)) {
      return candidate;
    }
    nonce += 1;
    if (nonce % 200 === 0) {
      onProgress(nonce);
      // Yield so the browser stays responsive and the bar visibly animates.
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
  }
}

function setProgress(percent) {
  cakeProgress.style.height = `${Math.min(percent, 100)}%`;
}

async function runGate() {
  startBtn.disabled = true;
  resultBox.hidden = true;
  bakedCake.hidden = true;
  ovenWindow.hidden = false;
  setProgress(0);
  statusText.textContent = t("status_fetching", "Preheating the oven...");

  const challengeRes = await fetch(`${API_BASE}/api/challenge`);
  const challengeData = await challengeRes.json();
  const startTime = performance.now();

  statusText.textContent = t("status_baking", "Baking... (solving a small puzzle)");

  // Rough estimate of expected attempts for progress-bar feel only.
  const expectedAttempts = Math.pow(16, challengeData.pow_difficulty) / 2;

  const nonce = await minePow(
    challengeData.pow_challenge,
    challengeData.pow_difficulty,
    (attempts) => setProgress((attempts / expectedAttempts) * 90)
  );

  setProgress(95);
  statusText.textContent = t("status_frosting", "Adding the frosting...");

  const elapsedMs = Math.round(performance.now() - startTime);
  // Respect the minimum baking time even if PoW resolved instantly,
  // so the animation (and the timing check) both feel honest.
  const remaining = challengeData.min_elapsed_ms - elapsedMs;
  if (remaining > 0) {
    await new Promise((resolve) => setTimeout(resolve, remaining));
  }

  const verifyRes = await fetch(`${API_BASE}/api/verify`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      session_id: challengeData.session_id,
      pow_nonce: nonce,
      honeypot_value: honeypotInput.value,
      elapsed_ms: Math.max(elapsedMs, challengeData.min_elapsed_ms),
    }),
  });
  const verifyData = await verifyRes.json();

  if (verifyData.success) {
    setProgress(100);
    statusText.textContent = t("status_done", "Done!");
    const cakeRes = await fetch(`${API_BASE}/api/cake?token=${verifyData.cake_token}`);
    const cakeData = await cakeRes.json();
    ovenWindow.hidden = true;
    bakedCake.hidden = false;
    resultBox.hidden = false;
    resultBox.textContent = `${cakeData.cake_emoji} ${t("result_success", "Here's your cake.")}`;
  } else {
    statusText.textContent = t("status_failed", "The gate didn't open.");
    resultBox.hidden = false;
    resultBox.textContent = t("result_failed", "Verification failed. Try again?");
  }

  startBtn.disabled = false;
}

startBtn.addEventListener("click", runGate);
langSelect.addEventListener("change", (e) => loadLocale(e.target.value));

loadLocale("en");
