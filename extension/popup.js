const host = "com.quordlebot.importer";

function show(title, detail) {
  document.getElementById("title").textContent = title;
  document.getElementById("detail").textContent = detail;
}

function offerCopy(game, reason) {
  show("Copy to QuordleBot", reason);
  const button = document.getElementById("copy");
  button.hidden = false;
  const text = [
    "QuordleBot game",
    "Guesses: " + game.guesses.join(" "),
    "Answers: " + game.answers.join(" "),
  ].join("\n");
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(text);
      show("Game copied", "Open QuordleBot and choose Paste to start the analysis.");
      button.textContent = "Copy again";
    } catch {
      const field = document.getElementById("manual");
      field.value = text;
      field.hidden = false;
      field.select();
      button.hidden = true;
      show("Copy the selected text", "Paste it into the desktop app. This text includes the answers.");
    }
  };
}

async function sendGame() {
  let result;
  try {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    const [frame] = await chrome.scripting.executeScript({
      target: { tabId: tab.id },
      func: extractQuordleGame,
    });
    result = frame.result;
  } catch {
    // Browser settings, extension pages and other restricted tabs cannot run scripts.
  }
  if (!result?.ok) {
    show("Game unavailable", result?.error || "Open a finished Quordle game on Merriam-Webster and click QuordleBot again.");
    return;
  }
  const { game } = result;
  show("Opening QuordleBot…", "Sending your finished game to the desktop app.");
  try {
    const reply = await chrome.runtime.sendNativeMessage(host, { type: "import", game });
    if (reply?.ok) {
      show("Game sent", game.guesses.length + " guesses and four answers sent to QuordleBot.");
      return;
    }
    if (reply?.error) return offerCopy(game, reply.error);
  } catch {
    // The user can still import the complete game without installing a native host.
  }
  offerCopy(game, "In the desktop app, choose New game → Connect browser, then try again. You can also copy this game and paste it into QuordleBot.");
}

sendGame();
