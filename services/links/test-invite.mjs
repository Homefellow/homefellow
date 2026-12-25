import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
const api = await import(pathToFileURL(process.argv[2]));
const code = "hf1-" + "a".repeat(32) + "-" + "b".repeat(32) + "-" + Buffer.from("https://mailbox.example.org").toString("hex");
const parsed = api.decodeInvite(code);
assert.equal(parsed.mailbox, "https://mailbox.example.org");
assert.equal(api.appLink(parsed), "riveras://join?invite=" + code);
assert.equal(api.webLink(parsed), "https://join.example.org/join/#" + code);
assert.deepEqual(api.extractInvite("#" + code.toUpperCase(), ""), parsed);
assert.deepEqual(api.extractInvite("", "?invite=" + code), parsed);
for (const [hash, search] of [["", ""], ["#bad", "?invite=" + code], ["#" + code, "?invite=" + code],
  ["", "?invite=" + code + "&%69nvite=" + code], ["#" + code + "0", ""], ["#" + code + "ff", ""],
  ["#" + code + "aa".repeat(256), ""]]) {
  assert.equal(api.extractInvite(hash, search), null);
}
