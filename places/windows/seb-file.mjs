// Writes a configuration of Safe Exam Browser as Provatia does: a property
// list, gzip compressed, after `plnd`, gzip compressed again.
// node seb-file.mjs <settings.json> <file.seb>
import { readFileSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const escaped = (text) =>
  text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
function element(value) {
  if (typeof value === "boolean") return value ? "<true/>" : "<false/>";
  if (typeof value === "number") return `<integer>${value}</integer>`;
  if (typeof value === "string") return `<string>${escaped(value)}</string>`;
  if (Array.isArray(value)) return `<array>${value.map(element).join("")}</array>`;
  const members = Object.entries(value).map(([key, member]) => `<key>${escaped(key)}</key>${element(member)}`);
  return `<dict>${members.join("")}</dict>`;
}
const [settings, file] = process.argv.slice(2);
const list =
  '<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0">' +
  element(JSON.parse(readFileSync(settings, "utf8"))) +
  "</plist>";
writeFileSync(file, gzipSync(Buffer.concat([Buffer.from("plnd"), gzipSync(list)])));
