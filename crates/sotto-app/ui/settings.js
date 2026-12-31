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

function applyCatalogLabels(c) {
  document.getElementById("label-input-device").textContent = c["settings.input_device"];
  document.getElementById("label-language").textContent = c["settings.language"];
  document.getElementById("label-ui-language").textContent = c["settings.ui_language"];
  document.getElementById("label-append-space").textContent = c["settings.append_space"];
  document.getElementById("label-sound-feedback").textContent = c["settings.sound_feedback"];
  document.getElementById("label-overlay-enabled").textContent = c["settings.overlay_enabled"];
  document.getElementById("label-autostart").textContent = c["settings.autostart"];
  document.getElementById("btn-open-logs").textContent = c["settings.open_logs"];
  document.getElementById("label-replacements").textContent = c["settings.replacements"];
  document.getElementById("btn-add-replacement").textContent = c["settings.add_replacement"];
  document.getElementById("btn-save").textContent = c["settings.save"];
  document.getElementById("tab-general").textContent = c["settings.tab.general"];
  document.getElementById("tab-dictation").textContent = c["settings.tab.dictation"];
  document.getElementById("tab-shortcuts").textContent = c["settings.tab.shortcuts"];
  document.getElementById("tab-replacements").textContent = c["settings.tab.replacements"];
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

function replacementRow(catalog, row = { from: "", to: "" }) {
  const wrap = document.createElement("div");
  wrap.className = "replacement-row";

  const fromLabel = document.createElement("span");
  fromLabel.className = "label";
  fromLabel.textContent = catalog["settings.replacement_from"];

  const fromInput = document.createElement("input");
  fromInput.type = "text";
  fromInput.value = row.from;
  fromInput.dataset.field = "from";

  const toLabel = document.createElement("span");
  toLabel.className = "label";
  toLabel.textContent = catalog["settings.replacement_to"];

  const toInput = document.createElement("input");
  toInput.type = "text";
  toInput.value = row.to;
  toInput.dataset.field = "to";

  const remove = document.createElement("button");
  remove.type = "button";
  remove.className = "secondary";
  remove.textContent = catalog["settings.remove_replacement"];
  remove.addEventListener("click", () => wrap.remove());

  wrap.append(fromLabel, fromInput, toLabel, toInput, remove);
  return wrap;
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
  if (testDictationActive) {
    status.hidden = false;
    const recording = c["settings.test_dictation.recording"] ?? "";
    status.textContent = testDictationPartial
      ? `${recording} ${testDictationPartial}`.trim()
      : recording;
  } else if (testDictationError) {
    status.hidden = false;
    status.textContent = testDictationError;
  } else {
    status.hidden = true;
    status.textContent = "";
  }
}

async function syncTestDictationUi(c = catalogCache) {
  testDictationActive = await invoke("settings_dictation_test_active");
  const btn = document.getElementById("btn-test-dictation");
  const labelKey = testDictationActive
    ? "settings.test_dictation.stop"
    : "settings.test_dictation.start";
  btn.textContent = c[labelKey] ?? labelKey;
  btn.classList.toggle("recording", testDictationActive);
  showTestDictationStatus(c);
}

async function applyEditorView(view) {
  const c = view.catalog;
  catalogCache = c;
  document.documentElement.lang = view.ui_language;
  applyCatalogLabels(c);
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
  deviceSelect.value = view.input_device ?? "";
  const note = document.getElementById("input-device-note");
  if (view.input_device_note) {
    note.hidden = false;
    note.textContent = view.input_device_note;
  } else {
    note.hidden = true;
    note.textContent = "";
  }

  document.getElementById("shortcut-ptt-value").textContent = view.push_to_talk_shortcut;
  document.getElementById("shortcut-toggle-value").textContent = view.toggle_shortcut;

  const langSelect = document.getElementById("language");
  const uiSelect = document.getElementById("ui-language");
  fillSelect(langSelect, LANG_KEYS, c, LANG_LABEL_KEYS);
  fillSelect(uiSelect, UI_KEYS, c, UI_LABEL_KEYS);
  langSelect.value = view.language;
  uiSelect.value = view.ui_language;
  document.getElementById("append-space").checked = view.append_space;
  document.getElementById("sound-feedback").checked = view.sound_feedback;
  document.getElementById("overlay-enabled").checked = view.overlay_enabled;
  document.getElementById("autostart").checked = view.autostart;

  const list = document.getElementById("replacements");
  list.replaceChildren();
  for (const row of view.replacements) {
    list.appendChild(replacementRow(c, row));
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
    fillSelect(document.getElementById("language"), LANG_KEYS, c, LANG_LABEL_KEYS);
    fillSelect(document.getElementById("ui-language"), UI_KEYS, c, UI_LABEL_KEYS);
    document.getElementById("ui-language").value = ui;
    updateCaptureUi();
  } catch (err) {
    console.error(err);
  }
  await syncTestDictationUi();
});

document.getElementById("btn-open-logs").addEventListener("click", () => {
  invoke("open_logs_folder").catch(console.error);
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
    restartMeter();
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

document.getElementById("btn-add-replacement").addEventListener("click", async () => {
  const view = await invoke("get_settings_editor");
  document
    .getElementById("replacements")
    .appendChild(replacementRow(view.catalog));
});

document.getElementById("btn-save").addEventListener("click", async () => {
  const replacements = [...document.querySelectorAll(".replacement-row")].map((row) => {
    const from = row.querySelector('[data-field="from"]').value;
    const to = row.querySelector('[data-field="to"]').value;
    return { from, to };
  });
  const view = await invoke("save_settings", {
    patch: {
      language: document.getElementById("language").value,
      ui_language: document.getElementById("ui-language").value,
      append_space: document.getElementById("append-space").checked,
      sound_feedback: document.getElementById("sound-feedback").checked,
      overlay_enabled: document.getElementById("overlay-enabled").checked,
      autostart: document.getElementById("autostart").checked,
      input_device: document.getElementById("input-device").value || null,
      replacements,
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

listen("settings-refresh", () => {
  refresh()
    .then(() => {
      if (!testDictationActive) restartMeter();
    })
    .catch(console.error);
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
  restartMeter();
});

showTab(activeTab);

refresh()
  .then(() => restartMeter())
  .catch(console.error);

window.addEventListener("beforeunload", () => {
  invoke("stop_input_level_meter").catch(() => {});
});