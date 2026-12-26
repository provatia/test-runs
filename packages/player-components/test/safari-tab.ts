/**
 * Has Tab reach every control in WebKit on a Mac, as Safari does once
 * the person has set it to: until then it passes over buttons, and Option
 * with Tab reaches them.
 */
import { server, userEvent } from "vitest/browser";

if (server.browser === "webkit" && server.platform === "darwin") {
  const press = userEvent.keyboard.bind(userEvent);
  userEvent.keyboard = (text) =>
    press(text.replaceAll("{Tab}", "{Alt>}{Tab}{/Alt}"));
  userEvent.tab = ({ shift = false } = {}) =>
    userEvent.keyboard(shift ? "{Shift>}{Tab}{/Shift}" : "{Tab}");
}
