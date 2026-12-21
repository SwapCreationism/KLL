// node --test app/gui/tests/paste_line.test.mjs
// app.js is a page script, not a module: the pure functions are read out of it.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const src = readFileSync(new URL("../web/app.js", import.meta.url), "utf8");
const fn = (name) => {
  const m = src.match(new RegExp(`^function ${name}\\([\\s\\S]*?^}`, "m"));
  assert.ok(m, `app.js has no function ${name}`);
  return m[0];
};
const pasteLine = new Function(`${fn("luaStr")}\n${fn("pasteLine")}\nreturn pasteLine;`)();

test("a blank HWID and key clear what an earlier paste set in this game", () => {
  assert.equal(pasteLine({ loader: "https://x/1", key: "", hwid: "" }),
    'getgenv().script_key=nil; getgenv().script_hwid=nil; getgenv().KLL_LOADER="https://x/1"; loadstring(readfile("kll_capture.luau"))()');
});

test("filled fields are set as escaped strings", () => {
  assert.equal(pasteLine({ loader: "u", key: 'a"b', hwid: "h" }),
    'getgenv().script_key="a\\"b"; getgenv().script_hwid="h"; getgenv().KLL_LOADER="u"; loadstring(readfile("kll_capture.luau"))()');
});
