// The theme a viewer chose: "auto", "dark", or "light". It runs in the page's head, so the
// choice applies before the first paint.
(function () {
  const KEY = "heelr.report.theme";
  const root = document.documentElement;

  function stored() {
    try {
      const theme = localStorage.getItem(KEY);
      return theme === "dark" || theme === "light" ? theme : "auto";
    } catch (error) {
      return "auto";
    }
  }

  function apply(theme) {
    if (theme === "auto") {
      root.removeAttribute("data-theme");
    } else {
      root.setAttribute("data-theme", theme);
    }
    const buttons = document.querySelectorAll(".themes button");
    for (let i = 0; i < buttons.length; i++) {
      const pressed = buttons[i].getAttribute("data-set-theme") === theme;
      buttons[i].setAttribute("aria-pressed", String(pressed));
    }
  }

  apply(stored());

  document.addEventListener("DOMContentLoaded", function () {
    apply(stored());
    const buttons = document.querySelectorAll(".themes button");
    for (let i = 0; i < buttons.length; i++) {
      buttons[i].addEventListener("click", function () {
        const theme = this.getAttribute("data-set-theme");
        try {
          localStorage.setItem(KEY, theme);
        } catch (error) {
          // The choice lasts for this page view only.
        }
        apply(theme);
      });
    }
  });
})();
