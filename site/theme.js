// Dark by default for every reader. The theme button switches to light and remembers the
// choice in this browser only; nothing else is stored.
(() => {
  const root = document.documentElement;
  const key = "theme";
  const saved = () => {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  };
  const save = (value) => {
    try {
      localStorage.setItem(key, value);
    } catch {
      // Storage can be blocked; the switch still works for this page view.
    }
  };
  const isLight = () => root.dataset.theme === "light";
  const label = (button) => {
    button.textContent = isLight() ? "Dark" : "Light";
    button.setAttribute("aria-label", isLight() ? "Switch to the dark theme" : "Switch to the light theme");
  };

  if (saved() === "light") root.dataset.theme = "light";

  document.addEventListener("DOMContentLoaded", () => {
    const buttons = document.querySelectorAll("[data-theme-toggle]");
    for (const button of buttons) {
      label(button);
      button.addEventListener("click", () => {
        if (isLight()) delete root.dataset.theme;
        else root.dataset.theme = "light";
        save(isLight() ? "light" : "dark");
        buttons.forEach(label);
      });
    }
  });
})();
