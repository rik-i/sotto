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

let capturing = null;
let catalogCache = {};

function modifierTokens(event) {
  const mods = [];
  const add = (name, key, loc) => {
    if (!key) return;
    const right = loc === 2;
    mods.push(right ? `Right ${name}` : name);
  };
  add("Ctrl", event.ctrlKey, event.location);
  add("Alt", event.altKey, event.location);
  add("Option", event.altKey, event.location);
  add("Shift", event.shiftKey, event.location);
  add("Cmd", event.metaKey, event.location);
  return [...new Set(mods)].filter(
    (m) => m !== "Option" || !mods.includes("Alt"),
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

async function refresh() {
  const view = await invoke("get_settings_editor");
  const c = view.catalog;
  catalogCache = c;
  document.getElementById("title").textContent = c["settings.title"];
  document.getElementById("label-input-device").textContent = c["settings.input_device"];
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
  document.getElementById("label-shortcut-ptt").textContent = c["settings.shortcut.ptt"];
  document.getElementById("label-shortcut-toggle").textContent = c["settings.shortcut.toggle"];
  document.getElementById("shortcut-ptt-value").textContent = view.push_to_talk_shortcut;
  document.getElementById("shortcut-toggle-value").textContent = view.toggle_shortcut;
  document.getElementById("btn-capture-ptt").textContent = c["settings.shortcut.change"];
  document.getElementById("btn-capture-toggle").textContent = c["settings.shortcut.change"];

  const langSelect = document.getElementById("language");
  const uiSelect = document.getElementById("ui-language");
  fillSelect(langSelect, LANG_KEYS, c, LANG_LABEL_KEYS);
  fillSelect(uiSelect, UI_KEYS, c, LANG_LABEL_KEYS);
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
}

document.getElementById("btn-open-logs").addEventListener("click", () => {
  invoke("open_logs_folder").catch(console.error);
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
  await invoke("save_settings", {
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
  await refresh();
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
    invoke("cancel_recording_from_settings").catch(() => {});
  }
});

listen("settings-refresh", () => {
  refresh().catch(console.error);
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

refresh()
  .then(() => restartMeter())
  .catch(console.error);

window.addEventListener("beforeunload", () => {
  invoke("stop_input_level_meter").catch(() => {});
});