// Runs in the Quordle tab when the toolbar button is clicked. It reads only the finished board.
// Keep this function self-contained: chrome.scripting serializes it into the page.
function extractQuordleGame() {
  const fail = (error) => ({ ok: false, error });
  const text = (el) => (el?.textContent || "").trim().toUpperCase();
  const isWord = (w) => /^[A-Z]{5}$/.test(w);
  if (!/^https:\/\/(www\.)?merriam-webster\.com\/games\/quordle(?:[/?#]|$)/i.test(location.href)) {
    return fail("Open a finished Quordle game, then click QuordleBot again.");
  }
  const boards = [1, 2, 3, 4].map(
    (n) =>
      document.querySelector(`[aria-label="Game Board ${n}"]`) ||
      document.querySelectorAll('[aria-label="Game Boards"] [aria-label^="Game Board "]')[n - 1],
  );
  if (boards.some((b) => !b)) return fail("QuordleBot couldn't find the four Quordle boards on this page.");

  // Rows that have been played contain five letters. Solved boards stop early, so the longest list is the game.
  const lists = boards.map((board) => {
    const words = [];
    for (const row of board.querySelectorAll(".quordle-guess-row")) {
      const w = [...row.querySelectorAll(".quordle-box-content")].map(text).join("");
      if (!isWord(w)) break;
      words.push(w);
    }
    return words;
  });
  const guesses = lists.reduce((a, b) => (b.length > a.length ? b : a), []);
  if (!guesses.length) return fail("Play this Quordle game first. No guesses were found.");
  if (lists.some((l) => l.some((w, i) => w !== guesses[i]))) {
    return fail("The four Quordle boards show different guesses. Reload the page and try again.");
  }

  const answers = [null, null, null, null];
  for (const el of document.querySelectorAll('[aria-label^="Answer is "]')) {
    const m = /^Answer is ([A-Za-z]{5}) for game board ([1-4])/i.exec(el.getAttribute("aria-label"));
    if (m) answers[Number(m[2]) - 1] = m[1].toUpperCase();
  }
  if (answers.some((a) => !a)) {
    const links = [...document.querySelectorAll('[aria-label="Game results and share banner"] a[href*="/dictionary/"]')]
      .map(text)
      .filter(isWord);
    if (links.length === 4) links.forEach((w, i) => (answers[i] ??= w));
  }
  if (answers.some((a) => !a)) {
    return fail("Finish this Quordle game first. QuordleBot imports the guesses and the four answers once the game is over.");
  }
  if (guesses.length > 9 || new Set(answers).size !== 4 || lists.some((l) => !l.length)) {
    return fail("Choose a finished Classic game with four different answers and up to nine guesses.");
  }
  const solved = answers.map((word) => guesses.indexOf(word) + 1);
  if (lists.some((l, i) => l.length !== (solved[i] || 9))) {
    return fail("Some rows are missing. Show all four finished boards and try again.");
  }
  const hash = location.hash.replace(/^#\/?/, "").split(/[/?]/)[0] || "daily";
  if (/chill|extreme|sequence|rescue|fools/i.test(hash)) {
    return fail("Choose a Classic game. This mode has different rules.");
  }
  return { ok: true, game: { source: "quordle", mode: hash, guesses, answers } };
}
