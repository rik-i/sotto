const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const LANG_KEYS = ["ru", "en", "uk", "auto"];
const UI_KEYS = ["en", "ru"];
const LANG_LABEL_KEYS = {
  ru: "language.ru",
  en: "language.en",
  uk: "language.uk",
  auto: "language.auto",
};
const UI_LABEL_KEYS = {
  en: "ui_language.en",
  ru: "ui_language.ru",
};
const THEME_KEYS = ["system", "light", "dark"];
const THEME_LABEL_KEYS = {
  system: "theme.system",
  light: "theme.light",
  dark: "theme.dark",
};

function applyCatalogLabels(c) {
  document.getElementById("label-input-device").textContent = c["settings.input_device"];
  document.getElementById("label-language").textContent = c["settings.language"];
  document.getElementById("label-ui-language").textContent = c["settings.ui_language"];
  document.getElementById("label-theme").textContent = c["settings.theme"];
  document.getElementById("btn-github-label").textContent = c["settings.github"];
  document.getElementById("btn-open-logs").title = c["settings.open_logs"];
  document.getElementById("btn-open-logs-label").textContent = c["settings.logs"];
  document.getElementById("btn-reset").title = c["settings.reset"];
  document.getElementById("btn-reset-label").textContent = c["settings.reset.button"];
  document.getElementById("btn-github").title = c["settings.open_github"];
  document.getElementById("label-append-space").textContent = c["settings.append_space"];
  document.getElementById("label-sound-feedback").textContent = c["settings.sound_feedback"];
  document.getElementById("label-overlay-enabled").textContent = c["settings.overlay_enabled"];
  document.getElementById("label-autostart").textContent = c["settings.autostart"];
  const refreshBtn = document.getElementById("btn-refresh-devices");
  refreshBtn.title = c["settings.input_device.refresh"];
  refreshBtn.setAttribute("aria-label", c["settings.input_device.refresh"]);
  document.getElementById("label-section-appearance").textContent =
    c["settings.section.appearance"];
  document.getElementById("label-section-behavior").textContent =
    c["settings.section.behavior"];
  document.getElementById("label-section-app").textContent =
    c["settings.section.app"];
  document.getElementById("label-updates").textContent = c["settings.updates"];
  document.getElementById("btn-save").textContent = c["settings.save"];
  document.getElementById("tab-general-label").textContent = c["settings.tab.general"];
  document.getElementById("tab-dictation-label").textContent = c["settings.tab.dictation"];
  document.getElementById("tab-shortcuts-label").textContent = c["settings.tab.shortcuts"];
  document.getElementById("label-shortcuts").textContent = c["settings.shortcuts"];
  document.getElementById("label-shortcut-ptt").textContent = c["settings.shortcut.ptt"];
  document.getElementById("label-shortcut-toggle").textContent = c["settings.shortcut.toggle"];
  document.getElementById("btn-capture-ptt").textContent = c["settings.shortcut.change"];
  document.getElementById("btn-capture-toggle").textContent = c["settings.shortcut.change"];
  document.getElementById("label-test-dictation").textContent = c["settings.test_dictation.title"];
  document.getElementById("test-dictation-hint").textContent = c["settings.test_dictation.hint"];
  document.getElementById("label-test-dictation-field").textContent =
    c["settings.test_dictation.field"];
  const defOpt = document.querySelector("#input-device option[value='']");
  if (defOpt) {
    defOpt.textContent = c["settings.input_device.default"];
  }
}

let capturing = null;
let activeTab = "general";
let catalogCache = {};
let testDictationActive = false;
let testDictationError = "";
let testDictationPartial = "";
const IS_MAC =
  typeof navigator !== "undefined" && /Mac|iPhone|iPad|iPod/.test(navigator.platform);

function modifierTokens(event) {
  const mods = [];
  const add = (name, key, loc) => {
    if (!key) return;
    const right = loc === 2;
    mods.push(right ? `Right ${name}` : name);
  };
  add("Ctrl", event.ctrlKey, event.location);
  add(IS_MAC ? "Option" : "Alt", event.altKey, event.location);
  if (!IS_MAC) {
    add("Option", event.altKey, event.location);
  }
  add("Shift", event.shiftKey, event.location);
  if (IS_MAC) {
    add("Cmd", event.metaKey, event.location);
  } else {
    add("Super", event.metaKey, event.location);
  }
  return [...new Set(mods)].filter(
    (m) => IS_MAC || m !== "Option" || !mods.includes("Alt"),
  );
}

function mainKeyToken(event) {
  if (event.key === " ") return "Space";
  if (event.key === "Control" || event.key === "Alt" || event.key === "Shift" || event.key === "Meta") {
    return null;
  }
  if (event.key.length === 1) return event.key.toUpperCase();
  if (event.key.startsWith("Arrow")) return event.key.replace("Arrow", "");
  return event.key;
}

function captureShortcut(event) {
  const mods = modifierTokens(event);
  const key = mainKeyToken(event);
  if (!key && mods.length === 1) {
    return mods[0];
  }
  if (!key || mods.length === 0) {
    return null;
  }
  return `${mods.join("+")}+${key}`;
}

function fillSelect(select, keys, catalog, labelKeys) {
  select.replaceChildren();
  for (const key of keys) {
    const opt = document.createElement("option");
    opt.value = key;
    opt.textContent = catalog[labelKeys[key]];
    select.appendChild(opt);
  }
}

function updateCaptureUi() {
  const hint = document.getElementById("shortcut-capture-hint");
  if (capturing) {
    hint.hidden = false;
    hint.textContent = catalogCache["settings.shortcut.capture"];
  } else {
    hint.hidden = true;
    hint.textContent = "";
  }
}

function showTab(name) {
  if (!document.querySelector(`.tab-panel[data-panel="${name}"]`)) {
    name = "general";
  }
  activeTab = name;
  for (const btn of document.querySelectorAll("#settings-tabs .tab")) {
    const selected = btn.dataset.tab === name;
    btn.setAttribute("aria-selected", selected ? "true" : "false");
    btn.tabIndex = selected ? 0 : -1;
  }
  for (const panel of document.querySelectorAll(".tab-panel")) {
    panel.hidden = panel.dataset.panel !== name;
  }
}

document.getElementById("settings-tabs").addEventListener("click", (event) => {
  const btn = event.target.closest(".tab");
  if (btn) showTab(btn.dataset.tab);
});

function showTestDictationStatus(c) {
  const status = document.getElementById("test-dictation-status");
  status.classList.toggle("recording", false);
  status.classList.toggle("error", false);
  if (testDictationActive) {
    status.hidden = false;
    status.classList.add("recording");
    const recording = c["settings.test_dictation.recording"] ?? "";
    status.textContent = testDictationPartial
      ? `${recording} ${testDictationPartial}`.trim()
      : recording;
  } else if (testDictationError) {
    status.hidden = false;
    status.classList.add("error");
    status.textContent = testDictationError;
  } else {
    status.hidden = true;
    status.textContent = "";
  }
}

function renderShortcut(el, shortcut) {
  el.replaceChildren();
  const parts = String(shortcut ?? "")
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  for (const part of parts) {
    const key = document.createElement("kbd");
    key.textContent = part;
    el.appendChild(key);
  }
}

let savedSnapshot = "";

function formState() {
  return JSON.stringify({
    language: document.getElementById("language").value,
    ui_language: document.getElementById("ui-language").value,
    theme: document.getElementById("theme").value,
    append_space: document.getElementById("append-space").checked,
    sound_feedback: document.getElementById("sound-feedback").checked,
    overlay_enabled: document.getElementById("overlay-enabled").checked,
    autostart: document.getElementById("autostart").checked,
    input_device: document.getElementById("input-device").value || "",
  });
}

function updateDirty() {
  const dirty = formState() !== savedSnapshot;
  const btn = document.getElementById("btn-save");
  btn.disabled = !dirty;
  btn.classList.toggle("dirty", dirty);
}

function fillDeviceSelect(view, selected) {
  const c = view.catalog;
  const deviceSelect = document.getElementById("input-device");
  deviceSelect.replaceChildren();
  const defOpt = document.createElement("option");
  defOpt.value = "";
  defOpt.textContent = c["settings.input_device.default"];
  deviceSelect.appendChild(defOpt);
  for (const dev of view.input_devices) {
    const opt = document.createElement("option");
    opt.value = dev.id;
    opt.textContent = dev.is_default ? `${dev.name} *` : dev.name;
    deviceSelect.appendChild(opt);
  }
  deviceSelect.value = selected ?? "";
  if (deviceSelect.value !== (selected ?? "")) {
    deviceSelect.value = "";
  }
  const note = document.getElementById("input-device-note");
  if (view.input_device_note) {
    note.hidden = false;
    note.textContent = view.input_device_note;
  } else {
    note.hidden = true;
    note.textContent = "";
  }
}

async function syncTestDictationUi(c = catalogCache) {
  testDictationActive = await invoke("settings_dictation_test_active");
  const btn = document.getElementById("btn-test-dictation");
  const labelKey = testDictationActive
    ? "settings.test_dictation.stop"
    : "settings.test_dictation.start";
  document.getElementById("btn-test-dictation-label").textContent =
    c[labelKey] ?? labelKey;
  btn.classList.toggle("recording", testDictationActive);
  showTestDictationStatus(c);
}

async function applyEditorView(view) {
  const c = view.catalog;
  catalogCache = c;
  document.documentElement.lang = view.ui_language;
  document.documentElement.dataset.theme = view.theme;
  applyCatalogLabels(c);
  fillDeviceSelect(view, view.input_device ?? "");

  renderShortcut(
    document.getElementById("shortcut-ptt-value"),
    view.push_to_talk_shortcut,
  );
  renderShortcut(
    document.getElementById("shortcut-toggle-value"),
    view.toggle_shortcut,
  );

  const langSelect = document.getElementById("language");
  const uiSelect = document.getElementById("ui-language");
  const themeSelect = document.getElementById("theme");
  fillSelect(langSelect, LANG_KEYS, c, LANG_LABEL_KEYS);
  fillSelect(uiSelect, UI_KEYS, c, UI_LABEL_KEYS);
  fillSelect(themeSelect, THEME_KEYS, c, THEME_LABEL_KEYS);
  langSelect.value = view.language;
  uiSelect.value = view.ui_language;
  themeSelect.value = view.theme;
  document.getElementById("append-space").checked = view.append_space;
  document.getElementById("sound-feedback").checked = view.sound_feedback;
  document.getElementById("overlay-enabled").checked = view.overlay_enabled;
  document.getElementById("autostart").checked = view.autostart;

  const saved = document.getElementById("saved-message");
  if (view.message) {
    saved.hidden = false;
    saved.textContent = view.message;
  } else {
    saved.hidden = true;
    saved.textContent = "";
  }
  updateCaptureUi();
  if (!updateBusy) setUpdatesUi(updateAvailable ? "available" : "idle", updateAvailable?.version ?? "");
  savedSnapshot = formState();
  updateDirty();
  await syncTestDictationUi(c);
}

async function refresh() {
  await applyEditorView(await invoke("get_settings_editor"));
}

document.getElementById("ui-language").addEventListener("change", async (event) => {
  const ui = event.target.value;
  document.documentElement.lang = ui;
  try {
    const c = await invoke("get_strings_catalog", { uiLanguage: ui });
    catalogCache = c;
    applyCatalogLabels(c);
    const langSelect = document.getElementById("language");
    const themeSelect = document.getElementById("theme");
    const language = langSelect.value;
    const theme = themeSelect.value;
    fillSelect(langSelect, LANG_KEYS, c, LANG_LABEL_KEYS);
    fillSelect(document.getElementById("ui-language"), UI_KEYS, c, UI_LABEL_KEYS);
    fillSelect(themeSelect, THEME_KEYS, c, THEME_LABEL_KEYS);
    langSelect.value = language;
    document.getElementById("ui-language").value = ui;
    themeSelect.value = theme;
    updateCaptureUi();
    setUpdatesUi(updateState, updateStateVersion);
  } catch (err) {
    console.error(err);
  }
  await syncTestDictationUi();
});

document.getElementById("btn-open-logs").addEventListener("click", () => {
  invoke("open_logs_folder").catch(console.error);
});

document.getElementById("btn-github").addEventListener("click", () => {
  invoke("open_project_page").catch(console.error);
});

document.getElementById("theme").addEventListener("change", (event) => {
  document.documentElement.dataset.theme = event.target.value;
  invoke("apply_theme", { theme: event.target.value }).catch(console.error);
});

document.getElementById("btn-test-dictation").addEventListener("click", async () => {
  const c = catalogCache;
  const out = document.getElementById("test-dictation-output");
  const wasActive = testDictationActive;
  testDictationError = "";
  if (!wasActive) {
    testDictationPartial = "";
  }
  try {
    if (wasActive) {
      const result = await invoke("finish_settings_dictation_test");
      if (result.text) {
        const sep =
          out.value.length > 0 && !out.value.endsWith(" ") ? " " : "";
        out.value = out.value + sep + result.text;
        out.focus();
        out.selectionStart = out.selectionEnd = out.value.length;
      }
    } else {
      const language = document.getElementById("language").value;
      await invoke("begin_settings_dictation_test", { language });
    }
    testDictationPartial = "";
  } catch (err) {
    testDictationError = String(err);
    testDictationPartial = "";
  }
  try {
    await syncTestDictationUi(c);
  } catch (err) {
    console.error(err);
  }
  if (wasActive) {
    scheduleMeterRestart();
  }
});

document.getElementById("btn-capture-ptt").addEventListener("click", async () => {
  capturing = "push_to_talk";
  await invoke("begin_shortcut_capture", { role: capturing });
  updateCaptureUi();
});

document.getElementById("btn-capture-toggle").addEventListener("click", async () => {
  capturing = "toggle";
  await invoke("begin_shortcut_capture", { role: capturing });
  updateCaptureUi();
});

document.getElementById("btn-save").addEventListener("click", async () => {
  const view = await invoke("save_settings", {
    patch: {
      language: document.getElementById("language").value,
      ui_language: document.getElementById("ui-language").value,
      theme: document.getElementById("theme").value,
      append_space: document.getElementById("append-space").checked,
      sound_feedback: document.getElementById("sound-feedback").checked,
      overlay_enabled: document.getElementById("overlay-enabled").checked,
      autostart: document.getElementById("autostart").checked,
      input_device: document.getElementById("input-device").value || null,
    },
  });
  await applyEditorView(view);
});

document.addEventListener("keydown", async (event) => {
  if (capturing) {
    if (event.key === "Escape") {
      event.preventDefault();
      capturing = null;
      await invoke("cancel_shortcut_capture");
      await refresh();
      return;
    }
    const shortcut = captureShortcut(event);
    if (!shortcut) return;
    event.preventDefault();
    try {
      await invoke("finish_shortcut_capture", {
        role: capturing,
        shortcut,
      });
      capturing = null;
      await refresh();
    } catch (err) {
      console.error(err);
      capturing = null;
      await refresh();
    }
    return;
  }
  if (event.key === "Escape") {
    invoke("cancel_recording_from_settings")
      .catch(() => {})
      .finally(() => {
        testDictationPartial = "";
        syncTestDictationUi().catch(() => {});
      });
  }
});

let meterRestartTimer = null;

function scheduleMeterRestart() {
  if (testDictationActive) return;
  clearTimeout(meterRestartTimer);
  meterRestartTimer = setTimeout(() => {
    restartMeter().catch(() => {});
  }, 200);
}

listen("settings-refresh", () => {
  refresh().catch(console.error);
});

listen("settings-test-partial", (event) => {
  testDictationPartial = typeof event.payload === "string" ? event.payload : "";
  showTestDictationStatus(catalogCache);
});

listen("shortcut-capture", () => {
  refresh().catch(console.error);
});

listen("input-level", (event) => {
  const bar = document.getElementById("level-bar");
  const level = Number(event.payload) || 0;
  bar.style.transform = `scaleX(${0.05 + level * 0.95})`;
});

async function restartMeter() {
  try {
    await invoke("stop_input_level_meter");
    await invoke("start_input_level_meter", {
      inputDevice: document.getElementById("input-device").value || null,
    });
  } catch {
    /* permission or no device */
  }
}

document.getElementById("input-device").addEventListener("change", () => {
  scheduleMeterRestart();
});

document.querySelector(".settings .content").addEventListener("input", updateDirty);
document.querySelector(".settings .content").addEventListener("change", updateDirty);

document.getElementById("btn-refresh-devices").addEventListener("click", async () => {
  try {
    const view = await invoke("get_settings_editor");
    fillDeviceSelect(view, document.getElementById("input-device").value);
    updateDirty();
    scheduleMeterRestart();
  } catch (err) {
    console.error(err);
  }
});

let resetArmed = false;
let resetTimer = null;

function disarmReset() {
  resetArmed = false;
  if (resetTimer) {
    clearTimeout(resetTimer);
    resetTimer = null;
  }
  const btn = document.getElementById("btn-reset");
  btn.classList.remove("danger");
  document.getElementById("btn-reset-label").textContent =
    catalogCache["settings.reset.button"] ?? "";
}

document.getElementById("btn-reset").addEventListener("click", async () => {
  const btn = document.getElementById("btn-reset");
  if (!resetArmed) {
    resetArmed = true;
    btn.classList.add("danger");
    document.getElementById("btn-reset-label").textContent =
      catalogCache["settings.reset.confirm_short"] ?? "";
    resetTimer = setTimeout(disarmReset, 4000);
    return;
  }
  disarmReset();
  try {
    const view = await invoke("reset_settings");
    await applyEditorView(view);
  } catch (err) {
    console.error(err);
  }
});

async function loadVersion() {
  const el = document.getElementById("app-version");
  if (!el) return;
  el.textContent = `v${await invoke("app_version")}`;
}

let updateAvailable = null;
let updateBusy = false;
let updateState = "idle";
let updateStateVersion = "";

function setUpdatesUi(state, version = "") {
  updateState = state;
  updateStateVersion = version;
  const c = catalogCache;
  const status = document.getElementById("update-status");
  const btn = document.getElementById("btn-update");
  status.classList.remove("update-error");
  btn.disabled = updateBusy;
  if (state === "checking") {
    status.textContent = c["settings.updates.checking"] ?? "";
    btn.textContent = c["settings.updates.check"] ?? "";
  } else if (state === "up_to_date") {
    status.textContent = c["settings.updates.up_to_date"] ?? "";
    btn.textContent = c["settings.updates.check"] ?? "";
  } else if (state === "available") {
    status.textContent = `${c["settings.updates.available"] ?? ""} ${version}`.trim();
    btn.textContent = c["settings.updates.install"] ?? "";
  } else if (state === "downloading") {
    status.textContent = c["settings.updates.downloading"] ?? "";
    btn.textContent = c["settings.updates.install"] ?? "";
  } else if (state === "installing") {
    status.textContent = c["settings.updates.installing"] ?? "";
    btn.textContent = c["settings.updates.install"] ?? "";
  } else if (state === "ready") {
    status.textContent = c["settings.updates.ready"] ?? "";
    btn.textContent = c["settings.updates.restart"] ?? "";
  } else if (state === "error") {
    status.classList.add("update-error");
    status.textContent = version || c["settings.updates.failed"] || "";
    btn.textContent = updateAvailable
      ? c["settings.updates.install"] ?? ""
      : c["settings.updates.check"] ?? "";
  } else {
    status.textContent = "";
    btn.textContent = c["settings.updates.check"] ?? "";
  }
}

async function checkUpdates() {
  if (updateBusy) return;
  const c = catalogCache;
  updateBusy = true;
  updateAvailable = null;
  setUpdatesUi("checking");
  try {
    const info = await invoke("check_update");
    updateBusy = false;
    if (info && info.version) {
      updateAvailable = info;
      setUpdatesUi("available", info.version);
    } else {
      setUpdatesUi("up_to_date");
    }
  } catch (err) {
    console.error(err);
    updateBusy = false;
    setUpdatesUi("error", c["settings.updates.check_failed"] ?? "");
  }
}

async function installUpdate() {
  if (updateBusy) return;
  if (!updateAvailable) {
    await checkUpdates();
    return;
  }
  const c = catalogCache;
  updateBusy = true;
  setUpdatesUi("downloading");
  try {
    await invoke("install_update");
    // On success the app restarts (or, on Windows, the installer closes it).
    setUpdatesUi("installing");
  } catch (err) {
    console.error(err);
    updateBusy = false;
    setUpdatesUi("error", c["settings.updates.failed"] ?? "");
  }
}

document.getElementById("btn-update").addEventListener("click", () => {
  if (updateAvailable) installUpdate();
  else checkUpdates();
});

listen("update-progress", () => {
  if (updateBusy) setUpdatesUi("downloading");
});

showTab(activeTab);

loadVersion().catch(console.error);
refresh().catch(console.error);

window.addEventListener("beforeunload", () => {
  invoke("stop_input_level_meter").catch(() => {});
});