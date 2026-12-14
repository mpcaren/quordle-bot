import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const read = (path) => readFileSync(new URL("../" + path, import.meta.url), "utf8");
const extract = read("extension/extract.js");
const popup = read("extension/popup.js");
const manifest = JSON.parse(read("extension/manifest.json"));
const href = "https://www.merriam-webster.com/games/quordle/#/practice";
const guesses = "STARE POUND FLINT LIGHT GRAPE CHAIR BLOOM WHISK QUOTE".split(" ");
const missed = ["WALTZ", "AUGUR", "PLEAT", "SWELL"];

function page(solved, { banner = "labels", url = href } = {}) {
  const length = solved.includes(0) ? 9 : Math.max(...solved);
  const answers = solved.map((turn, i) => guesses[turn - 1] || missed[i]);
  const boards = solved.map((turn) => {
    const words = guesses.slice(0, turn || length);
    return {
      words,
      querySelectorAll: (s) => s !== ".quordle-guess-row" ? [] : words.map((word) => ({
        querySelectorAll: (s) => s !== ".quordle-box-content" ? [] :
          [...word].map((letter) => ({ textContent: letter.toLowerCase() })),
      })),
    };
  });
  const document = {
    querySelector: (s) => boards.find((_, i) => s === '[aria-label="Game Board ' + (i+1) + '"]'),
    querySelectorAll(s) {
      if (s === '[aria-label^="Answer is "]' && banner === "labels") {
        return answers.map((w, i) => ({ getAttribute: () => "Answer is " + w + " for game board " + (i+1) })).reverse();
      }
      if (s.includes("/dictionary/") && banner === "links") {
        return answers.map((textContent) => ({ textContent }));
      }
      return [];
    },
    getElementById(id) { return fields[id] ??= { hidden: true }; },
  };
  const fields = {};
  const location = new URL(url);
  return { document, location, fields, boards, expected: { source: "quordle", mode: "practice", guesses: guesses.slice(0, length), answers } };
}

test("extension ID and allowed origin agree with the native host", () => {
  const bytes = createHash("sha256").update(Buffer.from(manifest.key, "base64")).digest("hex");
  const id = [...bytes.slice(0, 32)].map((c) => String.fromCharCode(97 + parseInt(c, 16))).join("");
  const bridge = read("src/bridge.rs");
  assert.ok(bridge.includes('EXTENSION_ID: &str = "' + id + '"'));
  assert.ok(bridge.includes('HOST: &str = "com.quordlebot.importer"'));
  assert.deepEqual(manifest.permissions.sort(), ["activeTab", "nativeMessaging", "scripting"]);
  assert.equal(manifest.host_permissions, undefined);
});

const run = new Function("document", "location", extract + "\nreturn extractQuordleGame();");
test("all 5,509 Classic solve orders and losses preserve answers and stop on the final guess", () => {
  let checked = 0;
  function visit(turns) {
    if (turns.length === 4) {
      const p = page(turns);
      assert.deepEqual(run(p.document, p.location), { ok: true, game: p.expected });
      checked++;
      return;
    }
    for (let n = 0; n <= 9; n++) {
      if (!n || !turns.includes(n)) visit([...turns, n]);
    }
  }
  visit([]);
  assert.equal(checked, 5509);
});

test("dictionary links work and unfinished, inconsistent or unrelated pages fail", () => {
  const p = page([1, 2, 3, 0], { banner: "links" });
  assert.deepEqual(run(p.document, p.location).game, p.expected);
  p.boards[0].words[0] = "WRONG";
  assert.equal(run(p.document, p.location).ok, false);
  const cut = page([1, 2, 3, 0]);
  cut.boards[3].words.pop();
  assert.equal(run(cut.document, cut.location).ok, false);
  for (const options of [{ banner: "none" }, { url: "https://example.org/quordle" },
    { url: href.replace("practice", "sequence") }]) {
    const q = page([2, 1, 4, 3], options);
    assert.equal(run(q.document, q.location).ok, false);
  }
});

async function click(options, sendNativeMessage) {
  const p = page([4, 2, 6, 0], options);
  const chrome = {
    tabs: { query: async () => [{ id: 17 }] },
    scripting: { executeScript: async ({ target, func }) => {
      assert.equal(target.tabId, 17);
      return [{ result: func() }];
    } },
    runtime: { sendNativeMessage },
  };
  const navigator = { clipboard: { writeText: async (text) => { p.copied = text; } } };
  await vm.runInNewContext(extract + "\n" + popup, { ...p, chrome, navigator });
  return p;
}

test("popup sends one game and does not contact the host before completion", async () => {
  const sent = [];
  const send = async (host, message) => { sent.push([host, message]); return { ok: true }; };
  await click({ banner: "none" }, send);
  assert.equal(sent.length, 0);
  const p = await click({}, send);
  assert.deepEqual(JSON.parse(JSON.stringify(sent)), [["com.quordlebot.importer", { type: "import", game: p.expected }]]);
  assert.equal(p.fields.title.textContent, "Game sent");
  assert.equal(p.copied, undefined);
});

test("missing host offers clipboard fallback only after a click", async () => {
  const p = await click({}, async () => { throw Error("Host unavailable"); });
  assert.equal(p.copied, undefined);
  assert.equal(p.fields.copy.hidden, false);
  await p.fields.copy.onclick();
  assert.equal(p.copied, "QuordleBot game\nGuesses: " + guesses.join(" ") + "\nAnswers: LIGHT POUND CHAIR SWELL");
});
