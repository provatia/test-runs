// What stands in the document that Safari has open: its state, its language,
// and the words of every shadow root, with what of them is laid out.
(() => {
  const elements = function* (root) {
    for (const element of root.querySelectorAll("*")) {
      yield element;
      if (element.shadowRoot) yield* elements(element.shadowRoot);
    }
  };
  const all = [...elements(document)];
  const words = (list) =>
    list
      .map((element) => [...element.childNodes].filter((node) => node.nodeType === 3).map((node) => node.data.trim()).join(" ").trim())
      .filter(Boolean)
      .join(" | ")
      .slice(0, 500);
  const drawn = all.filter((element) => !["STYLE", "SCRIPT", "TITLE", "OPTION"].includes(element.tagName));
  const main = drawn.find((element) => element.localName === "main");
  const box = main?.getBoundingClientRect();
  return JSON.stringify({
    title: document.title,
    language: document.documentElement.lang,
    ready: document.readyState,
    visibility: document.visibilityState,
    focus: document.hasFocus(),
    active: document.activeElement?.localName,
    window: `${innerWidth}x${innerHeight}`,
    elements: all.length,
    words: words(drawn),
    shown: words(drawn.filter((element) => element.checkVisibility({ opacityProperty: true, visibilityProperty: true }))),
    main: box && `${Math.round(box.x)},${Math.round(box.y)} ${Math.round(box.width)}x${Math.round(box.height)}`,
    colour: getComputedStyle(document.body).backgroundColor,
    fonts: document.fonts.status,
    sheets: document.styleSheets.length,
  }, undefined, 1);
})();
