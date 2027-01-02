const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const UI_KEYS = ["en", "ru"];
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
  document.getElementById("label-log-transcript").textContent = c["settings.log_transcript"];
  document.getElementById("log-transcript-hint").textContent = c["settings.log_transcript.hint"];
  document.getElementById("btn-update-manual").textContent = c["settings.updates.manual"];
  applyPermissionRows(c);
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

let permAccessibilityMissing = false;
let permMicrophoneMissing = false;

function applyPermissionRows(c) {
  const setRow = (rowId, labelId, btnId, missing, labelKey, btnKey) => {
    const row = document.getElementById(rowId);
    row.hidden = !missing;
    if (!missing) return;
    document.getElementById(labelId).textContent = c[labelKey] ?? "";
    document.getElementById(btnId).textContent = c[btnKey] ?? "";
  };
  setRow(
    "perm-accessibility-row",
    "perm-accessibility-label",
    "btn-perm-accessibility",
    permAccessibilityMissing,
    "status.accessibility.denied",
    "status.open_accessibility_settings",
  );
  setRow(
    "perm-microphone-row",
    "perm-microphone-label",
    "btn-perm-microphone",
    permMicrophoneMissing,
    "status.microphone.denied",
    "status.open_microphone_settings",
  );
}

let capturing = null;
let activeTab = "general";
let catalogCache = {};
let testDictationActive = false;
let testDictationError = "";
let testDictationPartial = "";
const IS_MAC =
  typeof navigator !== "undefined" && /Mac|iPhone|iPad|iPod/.test(navigator.platform);

// Recognition languages offered by the backend: [{ code, installed }] and the recent codes.
let languageOptions = [];
let recentLanguageCodes = [];
let savedLanguage = "ru";
// A language whose pack is downloading: the select shows it, the switch happens on success.
let pendingLanguage = null;
let activeDownload = null;
let downloadErrorLanguage = null;
let downloadErrorTimer = null;

function languageLabel(c, code) {
  return c[`language.${code}`] ?? code;
}

function fillLanguageSelect(c, selected) {
  const select = document.getElementById("language");
  select.replaceChildren();
  const auto = document.createElement("option");
  auto.value = "auto";
  auto.textContent = c["language.auto"];
  select.appendChild(auto);

  const optionFor = (code) => {
    const opt = document.createElement("option");
    opt.value = code;
    opt.textContent = languageLabel(c, code);
    return opt;
  };
  const group = (title, codes) => {
    if (!codes.length) return;
    const g = document.createElement("optgroup");
    g.label = title;
    for (const code of codes) g.appendChild(optionFor(code));
    select.appendChild(g);
  };
  const collator = new Intl.Collator(document.documentElement.lang || "en", { sensitivity: "base" });
  const sortCodes = (codes) =>
    [...codes].sort((a, b) => collator.compare(languageLabel(c, a), languageLabel(c, b)));
  const known = new Set(languageOptions.map((l) => l.code));
  const recent = recentLanguageCodes.filter((code) => known.has(code));
  group(c["language.recent"], recent);
  const installed = sortCodes(
    languageOptions.filter((l) => l.installed).map((l) => l.code),
  );
  group(c["language.installed"], installed);
  const other = sortCodes(
    languageOptions.filter((l) => !l.installed).map((l) => l.code),
  );
  group(c["language.other"], other);
  select.value = selected;
  if (select.value !== selected) select.value = "auto";
}

function renderDownload() {
  const box = document.getElementById("language-download");
  if (!box) return;
  const c = catalogCache;
  const title = document.getElementById("language-download-title");
  const percent = document.getElementById("language-download-percent");
  const bar = document.getElementById("language-download-bar");
  const size = document.getElementById("language-download-size");
  const hint = document.getElementById("language-download-hint");
  const cancel = document.getElementById("language-download-cancel");
  if (activeDownload) {
    const code = activeDownload.language;
    const total = activeDownload.total || 0;
    const done = activeDownload.done || 0;
    const fraction = total > 0 ? Math.max(0, Math.min(1, done / total)) : 0;
    box.hidden = false;
    box.classList.remove("error");
    title.textContent = `${languageLabel(c, code)} \u2014 ${c["settings.language.downloading"] ?? ""}`;
    percent.textContent = total > 0 ? `${Math.round(fraction * 100)}%` : "";
    bar.style.transform = `scaleX(${total > 0 ? fraction : 0.02})`;
    if (total > 0) {
      const fmt = (n) =>
        (n / 1e6).toLocaleString(document.documentElement.lang || "en", {
          minimumFractionDigits: 1,
          maximumFractionDigits: 1,
        });
      size.textContent = (c["settings.language.download_size"] ?? "{done} / {total} MB")
        .replace("{done}", fmt(done))
        .replace("{total}", fmt(total));
    } else {
      size.textContent = "";
    }
    hint.textContent = c["settings.language.download_hint"] ?? "";
    cancel.hidden = false;
    cancel.disabled = false;
    cancel.textContent = c["language.download_cancel"] ?? "";
    return;
  }
  cancel.hidden = true;
  if (downloadErrorLanguage) {
    box.hidden = false;
    box.classList.add("error");
    title.textContent = `${languageLabel(c, downloadErrorLanguage)} \u2014 ${c["settings.language.download_failed"] ?? ""}`;
    percent.textContent = "";
    bar.style.transform = "scaleX(0)";
    size.textContent = "";
    hint.textContent = "";
    return;
  }
  box.hidden = true;
}

function clearDownloadError() {
  if (downloadErrorTimer) {
    clearTimeout(downloadErrorTimer);
    downloadErrorTimer = null;
  }
  downloadErrorLanguage = null;
}

function showDownloadError(code) {
  downloadErrorLanguage = code;
  if (downloadErrorTimer) clearTimeout(downloadErrorTimer);
  downloadErrorTimer = setTimeout(() => {
    downloadErrorTimer = null;
    downloadErrorLanguage = null;
    renderDownload();
  }, 8000);
  renderDownload();
}

function startLanguageDownload(code) {
  pendingLanguage = code;
  activeDownload = { language: code, phase: "downloading", done: 0, total: 0 };
  renderDownload();
  updateDirty();
  invoke("download_language_pack", { language: code }).catch((err) => {
    console.error(err);
    if (pendingLanguage === code) pendingLanguage = null;
    if (activeDownload && activeDownload.language === code) activeDownload = null;
    const select = document.getElementById("language");
    if (select.value === code) select.value = savedLanguage;
    showDownloadError(code);
    updateDirty();
  });
}

document.getElementById("language-download-cancel").addEventListener("click", (event) => {
  if (!activeDownload) return;
  const button = event.currentTarget;
  button.disabled = true;
  invoke("cancel_language_pack_download", { language: activeDownload.language }).catch((err) => {
    console.error(err);
    button.disabled = false;
  });
});

document.getElementById("language").addEventListener("change", (event) => {
  const value = event.target.value;
  clearDownloadError();
  if (value === "auto") {
    pendingLanguage = null;
    renderDownload();
    updateDirty();
    return;
  }
  const info = languageOptions.find((l) => l.code === value);
  if (!info || info.installed) {
    pendingLanguage = null;
    renderDownload();
    updateDirty();
    return;
  }
  startLanguageDownload(value);
});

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
    language: pendingLanguage ? savedLanguage : document.getElementById("language").value,
    ui_language: document.getElementById("ui-language").value,
    theme: document.getElementById("theme").value,
    append_space: document.getElementById("append-space").checked,
    sound_feedback: document.getElementById("sound-feedback").checked,
    overlay_enabled: document.getElementById("overlay-enabled").checked,
    autostart: document.getElementById("autostart").checked,
    log_transcript: document.getElementById("log-transcript").checked,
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

  languageOptions = view.languages ?? [];
  recentLanguageCodes = view.recent_languages ?? [];
  savedLanguage = view.language;
  const uiSelect = document.getElementById("ui-language");
  const themeSelect = document.getElementById("theme");
  fillLanguageSelect(c, pendingLanguage ?? view.language);
  fillSelect(uiSelect, UI_KEYS, c, UI_LABEL_KEYS);
  fillSelect(themeSelect, THEME_KEYS, c, THEME_LABEL_KEYS);
  uiSelect.value = view.ui_language;
  themeSelect.value = view.theme;
  renderDownload();
  document.getElementById("append-space").checked = view.append_space;
  document.getElementById("sound-feedback").checked = view.sound_feedback;
  document.getElementById("overlay-enabled").checked = view.overlay_enabled;
  document.getElementById("autostart").checked = view.autostart;
  document.getElementById("log-transcript").checked = view.log_transcript !== false;

  permAccessibilityMissing = view.accessibility_granted === false;
  permMicrophoneMissing = view.microphone_granted === false;
  applyPermissionRows(c);
  const pasteNote = document.getElementById("paste-tools-note");
  if (view.paste_tools_note) {
    pasteNote.hidden = false;
    pasteNote.textContent = view.paste_tools_note;
  } else {
    pasteNote.hidden = true;
    pasteNote.textContent = "";
  }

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
    const language = pendingLanguage ?? langSelect.value;
    const theme = themeSelect.value;
    fillLanguageSelect(c, language);
    fillSelect(document.getElementById("ui-language"), UI_KEYS, c, UI_LABEL_KEYS);
    fillSelect(themeSelect, THEME_KEYS, c, THEME_LABEL_KEYS);
    document.getElementById("ui-language").value = ui;
    themeSelect.value = theme;
    renderDownload();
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

document.getElementById("btn-perm-accessibility").addEventListener("click", () => {
  invoke("open_accessibility_settings").catch(console.error);
});

document.getElementById("btn-perm-microphone").addEventListener("click", () => {
  invoke("open_microphone_settings").catch(console.error);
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
      const language = pendingLanguage
        ? savedLanguage
        : document.getElementById("language").value;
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
      language: pendingLanguage ? savedLanguage : document.getElementById("language").value,
      ui_language: document.getElementById("ui-language").value,
      theme: document.getElementById("theme").value,
      append_space: document.getElementById("append-space").checked,
      sound_feedback: document.getElementById("sound-feedback").checked,
      overlay_enabled: document.getElementById("overlay-enabled").checked,
      autostart: document.getElementById("autostart").checked,
      log_transcript: document.getElementById("log-transcript").checked,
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
let updatePercent = null;
let updateErrorKind = "";
let updateErrorMessage = "";

function updateErrorText(c, kind, message) {
  const key = `settings.updates.error.${kind || "other"}`;
  return (
    c[key] ??
    c["settings.updates.error.other"] ??
    c["settings.updates.failed"] ??
    message ??
    ""
  );
}

function setUpdatesUi(state, version = "") {
  updateState = state;
  updateStateVersion = version;
  const c = catalogCache;
  const status = document.getElementById("update-status");
  const btn = document.getElementById("btn-update");
  const manual = document.getElementById("btn-update-manual");
  const progress = document.getElementById("update-progress");
  const bar = document.getElementById("update-progress-bar");
  status.classList.remove("update-error");
  btn.disabled = updateBusy;
  const downloading = state === "downloading";
  progress.hidden = !downloading;
  if (downloading) {
    const pct = updatePercent == null ? null : Math.round(updatePercent);
    bar.style.width = `${pct ?? 0}%`;
    if (pct == null) progress.removeAttribute("aria-valuenow");
    else progress.setAttribute("aria-valuenow", String(pct));
  }
  manual.hidden = state !== "error";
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
    const pct = updatePercent == null ? null : Math.round(updatePercent);
    status.textContent =
      pct == null
        ? c["settings.updates.downloading"] ?? ""
        : (c["settings.updates.downloading_percent"] ?? "{percent}%").replace(
            "{percent}",
            String(pct),
          );
    btn.textContent = c["settings.updates.install"] ?? "";
  } else if (state === "installing") {
    status.textContent = c["settings.updates.installing"] ?? "";
    btn.textContent = c["settings.updates.install"] ?? "";
  } else if (state === "ready") {
    status.textContent = c["settings.updates.ready"] ?? "";
    btn.textContent = c["settings.updates.restart"] ?? "";
  } else if (state === "error") {
    status.classList.add("update-error");
    status.textContent = updateErrorText(c, updateErrorKind, updateErrorMessage);
    btn.textContent = updateAvailable
      ? c["settings.updates.install"] ?? ""
      : c["settings.updates.check"] ?? "";
  } else {
    status.textContent = "";
    btn.textContent = c["settings.updates.check"] ?? "";
  }
}

function updateErrorDetails(err) {
  if (err && typeof err === "object") {
    return {
      kind: typeof err.kind === "string" ? err.kind : "",
      message: typeof err.message === "string" ? err.message : "",
    };
  }
  return { kind: "", message: err == null ? "" : String(err) };
}

async function checkUpdates() {
  if (updateBusy) return;
  updateBusy = true;
  updateAvailable = null;
  updatePercent = null;
  updateErrorKind = "";
  updateErrorMessage = "";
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
    const details = updateErrorDetails(err);
    updateErrorKind = details.kind || "network";
    updateErrorMessage = details.message;
    setUpdatesUi("error");
  }
}

async function installUpdate() {
  if (updateBusy) return;
  if (!updateAvailable) {
    await checkUpdates();
    return;
  }
  updateBusy = true;
  updatePercent = 0;
  updateErrorKind = "";
  updateErrorMessage = "";
  setUpdatesUi("downloading", updateAvailable.version);
  try {
    await invoke("install_update");
    // On success the app restarts (or, on Windows, the installer closes it).
    setUpdatesUi("installing");
  } catch (err) {
    console.error(err);
    updateBusy = false;
    const details = updateErrorDetails(err);
    updateErrorKind = details.kind || "other";
    updateErrorMessage = details.message;
    setUpdatesUi("error");
  }
}

document.getElementById("btn-update").addEventListener("click", () => {
  if (updateAvailable) installUpdate();
  else checkUpdates();
});

document.getElementById("btn-update-manual").addEventListener("click", () => {
  invoke("open_update_download_page").catch(console.error);
});

listen("update-progress", (event) => {
  if (!updateBusy) return;
  const percent = event?.payload?.percent;
  if (typeof percent === "number") updatePercent = percent;
  setUpdatesUi("downloading", updateAvailable?.version ?? "");
});

showTab(activeTab);

loadVersion().catch(console.error);
refresh().catch(console.error);

window.addEventListener("beforeunload", () => {
  invoke("stop_input_level_meter").catch(() => {});
});