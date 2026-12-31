const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

async function refresh() {
  const view = await invoke("get_status_view");
  document.documentElement.dataset.theme = view.theme;
  document.getElementById("title").textContent = view.catalog["status.title"];
  document.getElementById("state").textContent = view.catalog[view.state_key];
  document.getElementById("state").className = `state state-${view.state}`;
  document.getElementById("language-label").textContent =
    view.catalog["status.language"];
  document.getElementById("language-value").textContent = view.language_label;
  document.getElementById("partial-label").textContent =
    view.catalog["status.partial"];
  const partialEl = document.getElementById("partial-text");
  partialEl.textContent = view.partial_display;
  partialEl.classList.toggle(
    "muted",
    view.partial_display === view.catalog["status.partial.empty"],
  );
  document.getElementById("btn-settings").textContent =
    view.catalog["status.settings"];
  document.getElementById("btn-quit").textContent = view.catalog["status.quit"];

  const retryBtn = document.getElementById("btn-retry");
  if (view.show_retry) {
    retryBtn.hidden = false;
    retryBtn.textContent = view.catalog["status.retry"];
  } else {
    retryBtn.hidden = true;
  }

  const a11yRow = document.getElementById("accessibility-row");
  if (view.accessibility_granted === false) {
    a11yRow.hidden = false;
    document.getElementById("accessibility-label").textContent =
      view.catalog["status.accessibility"];
    document.getElementById("accessibility-value").textContent =
      view.catalog["status.accessibility.denied"];
    document.getElementById("btn-accessibility").textContent =
      view.catalog["status.open_accessibility_settings"];
  } else if (view.accessibility_granted === true) {
    a11yRow.hidden = false;
    document.getElementById("accessibility-label").textContent =
      view.catalog["status.accessibility"];
    document.getElementById("accessibility-value").textContent =
      view.catalog["status.accessibility.granted"];
    document.getElementById("btn-accessibility").hidden = true;
  } else {
    a11yRow.hidden = true;
    document.getElementById("btn-accessibility").hidden = false;
  }

  const micRow = document.getElementById("microphone-row");
  if (view.microphone_granted === false) {
    micRow.hidden = false;
    document.getElementById("microphone-label").textContent =
      view.catalog["status.microphone"];
    document.getElementById("microphone-value").textContent =
      view.catalog["status.microphone.denied"];
    document.getElementById("btn-microphone").textContent =
      view.catalog["status.open_microphone_settings"];
  } else {
    micRow.hidden = true;
  }

  const noticeEl = document.getElementById("notice-text");
  if (view.notice) {
    noticeEl.hidden = false;
    noticeEl.textContent = view.notice;
  } else {
    noticeEl.hidden = true;
    noticeEl.textContent = "";
  }

  const errorEl = document.getElementById("error-text");
  if (view.error) {
    errorEl.hidden = false;
    errorEl.textContent = view.error;
  } else {
    errorEl.hidden = true;
    errorEl.textContent = "";
  }
}

document.getElementById("btn-retry").addEventListener("click", () => {
  invoke("retry_models");
});

document.getElementById("btn-accessibility").addEventListener("click", () => {
  invoke("open_accessibility_settings").catch(console.error);
});

document.getElementById("btn-microphone").addEventListener("click", () => {
  invoke("open_microphone_settings").catch(console.error);
});

document.getElementById("btn-settings").addEventListener("click", () => {
  invoke("open_settings");
});

document.getElementById("btn-quit").addEventListener("click", () => {
  invoke("quit_app");
});

listen("status-refresh", () => {
  refresh().catch(console.error);
});

refresh().catch(console.error);