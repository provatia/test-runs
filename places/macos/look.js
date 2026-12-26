#!/usr/bin/osascript -l JavaScript
// Looks at the windows of macOS, and presses what stands in them.
// look.js windows                  every window with its texts and buttons
// look.js press <text> [process]   the first button, link, or item of that text
// look.js type <text>, look.js key <code> [command,shift,option,control]
function run([command, ...rest]) {
  const events = Application("System Events");
  const each = (act) => {
    for (const process of events.processes()) {
      let windows = [];
      try {
        windows = process.windows();
      } catch {
        continue;
      }
      for (const window of windows) {
        let elements = [];
        try {
          elements = window.entireContents();
        } catch {
          // Some windows give nothing to others.
        }
        if (act(process.name(), window, elements) === true) return true;
      }
    }
    return false;
  };
  const words = (element) =>
    ["title", "name", "value", "description"]
      .map((member) => {
        try {
          return element[member]();
        } catch {
          return null;
        }
      })
      .filter((word, index, all) => word !== null && word !== "" && all.indexOf(word) === index)
      .map((word) => String(word).slice(0, 400));
  if (command === "windows") {
    const lines = [];
    each((process, window, elements) => {
      let title = "";
      try {
        title = `${window.name()} at ${window.position()} of ${window.size()}`;
      } catch {
        title = "that tells nothing";
      }
      lines.push(`${process}: ${title}`);
      for (const element of elements.slice(0, 150)) {
        try {
          const role = element.role();
          if (/StaticText|Button|TextField|TextArea|CheckBox|Link|Heading|MenuItem/.test(role)) lines.push(`  ${role} ${words(element).join(" | ")}`);
        } catch {
          // It went away meanwhile.
        }
      }
    });
    return lines.join("\n");
  }
  if (command === "press") {
    const wanted = new RegExp(rest[0]);
    let pressed = "";
    each((process, _window, elements) => {
      if (rest[1] && process !== rest[1]) return false;
      for (const element of elements) {
        try {
          if (/Button|Link|MenuItem|CheckBox/.test(element.role()) && words(element).some((word) => wanted.test(word))) {
            element.actions.byName("AXPress").perform();
            pressed = `${process}: ${words(element).join(" | ")}`;
            return true;
          }
        } catch {
          // It went away meanwhile.
        }
      }
      return false;
    });
    return pressed === "" ? `nothing named ${rest[0]}` : `pressed ${pressed}`;
  }
  if (command === "type") events.keystroke(rest[0]);
  if (command === "key") events.keyCode(Number(rest[0]), { using: (rest[1] ?? "").split(",").filter(Boolean).map((name) => `${name} down`) });
  return "";
}
