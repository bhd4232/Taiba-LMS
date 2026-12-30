// Language tabs and the module repeater of the course form.
// Module order is the order of the cards in the page: the form submits
// repeated fields in document order.
(function () {
  const form = document.getElementById("course-form");
  if (!form) return;

  const list = document.getElementById("modules");
  const template = document.getElementById("module-template");
  const tabs = Array.from(form.querySelectorAll("[data-tab]"));
  let current = "ar";

  function show(lang) {
    current = lang;
    form.querySelectorAll("[data-lang]").forEach((el) => {
      el.hidden = el.dataset.lang !== lang;
    });
    tabs.forEach((tab) => {
      tab.setAttribute("aria-selected", String(tab.dataset.tab === lang));
    });
  }

  tabs.forEach((tab) => tab.addEventListener("click", () => show(tab.dataset.tab)));

  document.getElementById("add-module").addEventListener("click", () => {
    list.appendChild(template.content.cloneNode(true));
    show(current);
  });

  list.addEventListener("click", (event) => {
    const button = event.target.closest("button[data-action]");
    if (!button) return;
    const card = button.closest(".module");
    if (button.dataset.action === "remove") {
      card.remove();
    } else if (button.dataset.action === "up" && card.previousElementSibling) {
      list.insertBefore(card, card.previousElementSibling);
    } else if (button.dataset.action === "down" && card.nextElementSibling) {
      list.insertBefore(card.nextElementSibling, card);
    }
  });

  // A required field on a hidden tab cannot be focused by the browser:
  // switch to its tab so the validation message is visible.
  form.addEventListener(
    "invalid",
    (event) => {
      const pane = event.target.closest("[data-lang]");
      if (pane && pane.hidden) show(pane.dataset.lang);
    },
    true
  );

  show(current);
})();
