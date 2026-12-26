// What the player would do otherwise, tried on the page as it is served: the
// region of a question takes the focus once the item in it is complete, and
// is named by an attribute of its own.
(() => {
  const give = HTMLElement.prototype.focus;
  HTMLElement.prototype.focus = function (...given) {
    if (this.getAttribute("part") !== "item") return give.apply(this, given);
    this.setAttribute("aria-label", this.getRootNode().getElementById("item-label").textContent.trim());
    this.removeAttribute("aria-labelledby");
    const complete = this.querySelector("provatia-item")?.updateComplete ?? Promise.resolve();
    complete.catch(() => undefined).then(() => give.apply(this, given));
  };
})();
