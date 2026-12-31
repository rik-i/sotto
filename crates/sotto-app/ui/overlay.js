const { listen } = window.__TAURI__.event;

const pill = document.getElementById("pill");
const barsEl = document.getElementById("bars");
const wordsEl = document.getElementById("words");

let bars = [];

function ensureBars(count) {
  if (bars.length === count) {
    return;
  }
  barsEl.replaceChildren();
  bars = Array.from({ length: count }, () => {
    const el = document.createElement("div");
    el.className = "bar";
    barsEl.appendChild(el);
    return el;
  });
}

function render(view) {
  if (!view.visible) {
    pill.classList.add("hidden", "fade-out");
    return;
  }
  const appearing = pill.classList.contains("hidden");
  pill.classList.toggle("fade-out", view.fade);
  pill.classList.toggle("processing", view.phase === "processing");

  ensureBars(view.levels.length);
  view.levels.forEach((level, i) => {
    const v = Math.sqrt(Math.max(0, Math.min(1, level)));
    const h = 3 + v * 18;
    bars[i].style.transform = `scaleY(${h / 22})`;
  });
  wordsEl.textContent = view.words || "…";

  if (appearing && !view.fade) {
    requestAnimationFrame(() => {
      pill.classList.remove("hidden", "fade-out");
    });
  } else if (!view.fade) {
    pill.classList.remove("hidden");
  }
}

listen("overlay-state", (event) => {
  render(event.payload);
});

render({ visible: false, levels: [], words: "", phase: "hidden", fade: false });
