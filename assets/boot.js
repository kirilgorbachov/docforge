/* docforge theme boot — runs synchronously before first paint. Keep tiny. */
(function () {
  "use strict";
  var root = document.documentElement;
  root.classList.add("js");
  var KEY = "docforge:theme";
  var modes = ["light", "dark", "system"];
  var mq = window.matchMedia ? window.matchMedia("(prefers-color-scheme: dark)") : null;
  var stored = null;
  try {
    stored = window.localStorage.getItem(KEY);
  } catch (e) {
    stored = null;
  }
  var fallback = root.dataset.themeDefault;
  if (modes.indexOf(fallback) === -1) fallback = "system";
  var preference = modes.indexOf(stored) !== -1 ? stored : fallback;
  function resolve(pref) {
    return pref === "system" ? (mq && mq.matches ? "dark" : "light") : pref;
  }
  function apply(pref) {
    root.dataset.themePreference = pref;
    root.dataset.theme = resolve(pref);
  }
  apply(preference);
  if (mq) {
    var onChange = function () {
      if (root.dataset.themePreference === "system") apply("system");
    };
    if (typeof mq.addEventListener === "function") mq.addEventListener("change", onChange);
    else if (typeof mq.addListener === "function") mq.addListener(onChange);
  }
})();
