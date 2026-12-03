// Dark by default for every reader. Runs before the page paints, so a reader who chose the
// light theme (with the switch in the header, wired by ink.js) never sees a dark flash.
// The choice lives in this browser only; nothing else is stored.
(() => {
  try {
    if (localStorage.getItem("theme") === "light") document.documentElement.dataset.theme = "light";
  } catch {
    // Storage is blocked: the page stays dark.
  }
})();
