const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

async function refresh() {
  const view = await invoke("get_status_view");
  document.getElementById("title").textContent = view.catalog["status.title"];
  document.getElementById("state").textContent = view.catalog[view.state_key];
  document.getElementById("state").className = `state state-${view.state}`;
  document.getElementById("language-label").textContent =
    view.catalog["status.language"];
  document.getElementById("language-value").textContent = view.language_label;
  document.getElementById("partial-label").textContent =
    view.catalog["status.partial"];
  document.getElementById("partial-text").textContent = view.partial_display;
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