// ColorEase picker. Runs with `withGlobalTauri`, so no bundler is needed.
const tauri = window.__TAURI__;
const invoke = tauri ? tauri.core.invoke : null;

const els = {
  presets: document.getElementById("presets"),
  recent: document.getElementById("recent"),
  alpha: document.getElementById("alpha"),
  alphaValue: document.getElementById("alpha-value"),
  toggle: document.getElementById("toggle"),
  edit: document.getElementById("edit"),
  editbar: document.getElementById("editbar"),
  add: document.getElementById("add"),
  reset: document.getElementById("reset"),
  colorInput: document.getElementById("colorInput"),
};

let settings = {
  tint: { hex: "#FBF3C0", alpha: 0.28 },
  enabled: true,
  recent: [],
  palette: [],
};
let selected = null;
let editing = false;
let resetArmed = false;
let resetTimer = null;

function toHex(value) {
  return String(value || "").trim().toUpperCase();
}

function swatchButton(color, onPick) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "swatch";
  button.style.background = color.hex;
  button.title = color.name === color.hex ? color.name : `${color.name} ${color.hex}`;
  button.setAttribute("aria-label", button.title);
  if (selected === color.hex) button.classList.add("active");
  button.addEventListener("click", () => onPick(color));
  return button;
}

function cell(color, index, onPick) {
  const wrapper = document.createElement("div");
  wrapper.className = "cell";
  wrapper.append(swatchButton(color, onPick));

  if (editing && index !== null) {
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "remove";
    remove.textContent = "\u00d7";
    remove.title = `Remove ${color.name}`;
    remove.setAttribute("aria-label", remove.title);
    remove.addEventListener("click", (event) => {
      event.stopPropagation();
      removeColor(index);
    });
    wrapper.append(remove);
  }

  return wrapper;
}

function renderPalette() {
  if (settings.palette.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty";
    empty.textContent = "No colours left. Press Reset to default.";
    els.presets.replaceChildren(empty);
    return;
  }

  const groups = new Map();
  settings.palette.forEach((color, index) => {
    const key = color.group || "Custom";
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push({ color, index });
  });

  els.presets.replaceChildren(
    ...[...groups.entries()].map(([title, items]) => {
      const wrapper = document.createElement("div");
      wrapper.className = "group";

      const heading = document.createElement("h2");
      heading.textContent = title;

      const grid = document.createElement("div");
      grid.className = "grid";
      grid.append(...items.map(({ color, index }) => cell(color, index, pick)));

      wrapper.append(heading, grid);
      return wrapper;
    }),
  );
}

function render() {
  renderPalette();

  if (settings.recent.length === 0) {
    const empty = document.createElement("span");
    empty.className = "empty";
    empty.textContent = "No tints used yet";
    els.recent.replaceChildren(empty);
  } else {
    els.recent.replaceChildren(
      ...settings.recent.map((hex) => swatchButton({ name: hex, hex }, pick)),
    );
  }

  els.toggle.textContent = settings.enabled ? "On" : "Off";
  els.toggle.classList.toggle("off", !settings.enabled);
  els.toggle.title = settings.enabled
    ? "Overlay is on. Click to see the original screen."
    : "Overlay is off. Click to tint the screen.";

  els.edit.textContent = editing ? "Done" : "Edit colours";
  els.edit.classList.toggle("active", editing);
  els.editbar.hidden = !editing;
}

async function pick(color) {
  selected = color.hex;
  const alpha = Number(els.alpha.value) / 100;
  if (!invoke) {
    render();
    return;
  }
  settings = { ...settings, ...(await invoke("apply_tint", { hex: color.hex, alpha })) };
  render();
}

async function toggle() {
  if (!invoke) return;
  settings = { ...settings, ...(await invoke("set_enabled", { enabled: !settings.enabled })) };
  render();
}

async function savePalette(palette) {
  if (!invoke) return;
  settings = { ...settings, ...(await invoke("set_palette", { palette })) };
  render();
}

function removeColor(index) {
  const palette = settings.palette.slice();
  palette.splice(index, 1);
  savePalette(palette);
}

function disarmReset() {
  resetArmed = false;
  clearTimeout(resetTimer);
  els.reset.textContent = "Reset to default";
  els.reset.classList.remove("armed");
}

async function resetPalette() {
  if (!invoke) return;
  if (!resetArmed) {
    resetArmed = true;
    els.reset.textContent = "Click again to reset";
    els.reset.classList.add("armed");
    resetTimer = setTimeout(disarmReset, 4000);
    return;
  }
  disarmReset();
  settings = { ...settings, ...(await invoke("reset_palette")) };
  render();
}

function toggleEdit() {
  editing = !editing;
  if (!editing) disarmReset();
  render();
}

async function addColor() {
  const hex = toHex(els.colorInput.value);
  if (!/^#[0-9A-F]{6}$/.test(hex)) return;
  const exists = settings.palette.some((c) => toHex(c.hex) === hex);
  if (exists) return;
  await savePalette([...settings.palette, { name: hex, hex, group: "Custom" }]);
}

els.alpha.addEventListener("input", () => {
  els.alphaValue.textContent = `${els.alpha.value}%`;
});

els.alpha.addEventListener("change", () => {
  if (settings.tint) pick({ hex: settings.tint.hex, name: "current" });
});

els.toggle.addEventListener("click", toggle);
els.edit.addEventListener("click", toggleEdit);
els.reset.addEventListener("click", resetPalette);
els.add.addEventListener("click", () => els.colorInput.click());
els.colorInput.addEventListener("input", addColor);

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && invoke) invoke("hide_picker");
});

(async function init() {
  if (!invoke) {
    document.body.classList.add("no-tauri");
    return;
  }
  settings = await invoke("get_settings");
  els.alpha.value = Math.round(settings.tint.alpha * 100);
  els.alphaValue.textContent = `${els.alpha.value}%`;
  selected = settings.tint.hex;
  render();
})();
