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

async function refresh() {
  const view = await invoke("get_settings_editor");
  const c = view.catalog;
  document.getElementById("title").textContent = c["settings.title"];
  document.getElementById("label-language").textContent = c["settings.language"];
  document.getElementById("label-ui-language").textContent = c["settings.ui_language"];
  document.getElementById("label-append-space").textContent = c["settings.append_space"];
  document.getElementById("label-replacements").textContent = c["settings.replacements"];
  document.getElementById("btn-add-replacement").textContent = c["settings.add_replacement"];
  document.getElementById("btn-save").textContent = c["settings.save"];

  const langSelect = document.getElementById("language");
  const uiSelect = document.getElementById("ui-language");
  fillSelect(langSelect, LANG_KEYS, c, LANG_LABEL_KEYS);
  fillSelect(uiSelect, UI_KEYS, c, LANG_LABEL_KEYS);
  langSelect.value = view.language;
  uiSelect.value = view.ui_language;
  document.getElementById("append-space").checked = view.append_space;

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
}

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
      replacements,
    },
  });
  await refresh();
});

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    invoke("cancel_recording_from_settings").catch(() => {});
  }
});

listen("settings-refresh", () => {
  refresh().catch(console.error);
});

refresh().catch(console.error);