// Overlay: paints the whole screen with the chosen tint.
// The window itself is click-through, so pointer events never reach this page.
const tauri = window.__TAURI__;
const invoke = tauri ? tauri.core.invoke : null;
const listen = tauri ? tauri.event.listen : null;

function toRgba(hex, alpha) {
  const value = hex.replace("#", "");
  const full =
    value.length === 3
      ? value
          .split("")
          .map((c) => c + c)
          .join("")
      : value;
  const int = Number.parseInt(full, 16);
  const r = (int >> 16) & 255;
  const g = (int >> 8) & 255;
  const b = int & 255;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function paint(settings) {
  if (!settings || !settings.enabled) {
    document.body.style.background = "transparent";
    return;
  }
  document.body.style.background = toRgba(
    settings.tint.hex,
    settings.tint.alpha,
  );
}

(async function init() {
  if (!invoke || !listen) return;
  paint(await invoke("get_settings"));
  await listen("tint", (event) => paint(event.payload));
})();
