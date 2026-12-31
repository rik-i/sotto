const { listen } = window.__TAURI__.event;

const pill = document.getElementById("pill");
const barsEl = document.getElementById("bars");
const wordsEl = document.getElementById("words");
const badgeEl = document.getElementById("badge");

const bars = Array.from({ length: 5 }, () => {
  const el = document.createElement("div");
  el.className = "bar";
  barsEl.appendChild(el);
  return el;
});

function render(view) {
  if (!view.visible) {
    pill.classList.add("hidden", "fade-out");
    return;
  }
  const appearing = pill.classList.contains("hidden");
  pill.classList.toggle("fade-out", view.fade);
  pill.classList.toggle("processing", view.phase === "processing");

  view.levels.forEach((level, i) => {
    const h = 3 + level * 18;
    bars[i].style.transform = `scaleY(${h / 22})`;
  });
  wordsEl.textContent = view.words || "…";
  if (view.language_badge) {
    badgeEl.hidden = false;
    badgeEl.textContent = view.language_badge;
  } else {
    badgeEl.hidden = true;
  }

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

render({ visible: false, levels: [0, 0, 0, 0, 0], words: "", phase: "hidden", fade: false });
