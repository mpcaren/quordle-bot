<img src="assets/robot.svg" width="64" height="64" alt="">

# QuordleBot

QuordleBot is a native Rust and GPUI desktop app for reviewing a four-board word puzzle. It starts with an editable sample game. The solver and screenshot recognition run locally.

## Download

**[macOS 12+ · Apple Silicon and Intel](https://github.com/mpcaren/quordle-bot/releases/latest/download/QuordleBot-macOS-universal.zip)** · **[Windows x64](https://github.com/mpcaren/quordle-bot/releases/latest/download/QuordleBot-Windows.zip)** · [Release notes](https://github.com/mpcaren/quordle-bot/releases/latest)

Extract the ZIP before opening QuordleBot. Both downloads include the optional Chrome and Edge extension. The Mac app is ad hoc signed and has no Apple notarization, so macOS may block it. You can also [build from source](#build).

## Import a finished Classic game

### One click from Chrome or Edge

1. Extract the Windows package to a permanent folder or copy the Mac app to Applications. Keep the extracted `extension` folder. Launch QuordleBot 0.2.0 or later and choose **New game → Connect browser**. Repeat this step if you move the app.
2. Open `chrome://extensions` or `edge://extensions`. Enable **Developer mode**, choose **Load unpacked**, and select the `extension` folder containing `manifest.json`. Pin QuordleBot to the toolbar.
3. Finish a Classic game on Merriam-Webster, including a practice game or a loss. With the results showing, click the QuordleBot toolbar icon. The desktop app opens the analysis automatically.

If the browser can’t reach the app, click **Copy game** in the popup, then **Paste** in QuordleBot. This puts the guesses and answers on the clipboard. If the button is missing, check that the game is over and all four boards have loaded. Changes to the game page can affect extraction.

**Privacy and setup.** The extension uses `activeTab` and `scripting` on click to read the finished boards and answer labels, and `nativeMessaging` to send the game to this computer. It has no background monitor or remote service. Connect browser registers the current executable for the current user in Chrome and Edge. The local host accepts only this extension’s ID. A pending game is stored in `QuordleBot/inbox.txt` under AppData/Roaming on Windows or Library/Application Support on macOS until the app picks it up. The app also stores its precision preference, connection information and process lock files. Remove the extension from the browser to stop using the connection.

### Paste or drop a screenshot

Capture all four finished boards with their letters and colors visible. Dismiss anything covering the tiles. Use **Paste**, Ctrl+V on Windows or Command+V on macOS, drop the file onto the window, or choose **New game → Open image**. PNG and JPEG work well. The color-only Share card cannot supply the guess letters.

Check the words and choose **Analyze game**. Gold marks uncertain or corrected words and inferred solutions. On a missed board, the app suggests an answer only if one dictionary entry matches the colors. The dictionary can omit valid words.

**For a loss**, capture the results panel with all four underlined answers as well. Paste the two screenshots in either order, or select both files together. QuordleBot checks the answers against every visible guess and tile color before combining them. If you only see the results panel, scroll up to capture the boards. The panel alone lacks the guess history.

If recognition fails, use the original resolution, crop out unrelated content, or edit the fields manually. Screenshots stay on the device.

## Review a game

1. Choose **New game**. Enter one to nine guesses in order, then enter the four distinct solutions in reading order. A loss or an incomplete game is fine.
2. Type continuously or paste space-, comma- or line-separated words into each section. Click a word to replace it. Tab moves to the next word. Use **Analyze game**, Ctrl+Enter on Windows or Command+Return on macOS.
3. Click a guess to see its expected cost and results on each board. Cycle through the five bot picks with the down chevron. Choose **Feedback groups** to explore which words each possible color pattern leaves. The actual group appears first.
4. Use 1–9 or the left and right arrows to move between turns. Escape returns to the overview. **Bot’s game** replays an independent attempt on the left. **Copy results** puts an answer-free summary on the clipboard.

## Build

Use current stable Rust with Cargo. Run `cargo test --locked` for solver, input, native message and screenshot tests. Run `node --test tests/extension.test.mjs` with Node 20 or later for extension tests. They use simulated pages and require no browser or account. The optional Rust test `real_screenshots` expects a local `QB_SHOTS` directory of paired `boards_ID.png` files and `game_ID.json` results from the extractor. Add matching `shot_ID.png` results panels to test pairing. Run it with `cargo test --locked --release real_screenshots -- --ignored`.

### Windows

Install the Microsoft C++ build tools and Windows SDK. With Python 3 installed, run `python windows/build.py` to test the release and package the app with the extension in `target/packages/QuordleBot-Windows.zip`. For the executable alone, run `cargo build --locked --release`, then open `target/release/quordle-bot.exe`. The word list, letter templates and icon are embedded.

### macOS

Use an Apple Silicon or Intel Mac with the Apple command line tools and Rust installed through rustup. From the project directory run `bash macos/build.command`. For only the current Mac’s architecture use `bash macos/build.command native`.

The script runs the tests on the host, compiles the app, verifies the requested architectures, applies an ad hoc signature and creates a ZIP in `target/macos`. The universal build combines arm64 and x86_64. Open `target/macos/QuordleBot.app` or copy it to Applications. The app targets macOS 12 or later and uses Metal. The package has no Developer ID signature or Apple notarization, so macOS may block a downloaded build. A local build is also supported.

## How the analysis works

* Each board keeps all answers consistent with previous feedback. Exact matches consume letters before misplaced matches. A solved board retires immediately. **Left** totals candidate counts across the open boards. **Info** is the fraction removed from the initial sum of the four log₂ candidate counts. A known answer still costs one submission.
* The engine screens the dictionary by feedback partitions and solve probability. It simulates the best 16, up to three additional candidates from each board, and the played word. Everyone faces the same possible answer sets, without repeated solutions. Small endgames enumerate all sets. Larger positions use reproducible samples. The continuation policy submits known answers, then evaluates up to eight candidates per distinct pool. Simulations count the current guess and run until all four are solved, even beyond nine. The displayed bot replay has the usual nine-guess limit.
* **Skill** is 99 minus 60 points per extra expected guess versus the bot’s top tested move, rounded and bounded to 0–99. Overall skill excludes the opening move. **Luck** measures how often the same guess would have left more candidates, with half credit for ties. A dash indicates an invariant result or an unavailable average.
* **Precision** adjusts the number of simulated answer sets per tested move continuously from 64 to 65,536 on a logarithmic scale. The default is 2,048. Startup measurements calibrate the time estimate, which adapts after larger runs. The reported sampling uncertainty uses twice the standard error of paired differences. It does not capture dictionary, shortlisting or continuation-policy bias. Even exhaustive answer enumeration does not prove globally optimal play.
* The independent model uses [Donald Knuth’s Stanford GraphBase five-letter words](https://github.com/charlesreid1/five-letter-words) in their original order. It excludes most words ending in S except SS, IS and US, leaving 4,081 equally weighted candidates. Any additional solutions entered are included for that game, which can affect recommendations. Guesses need only be five ASCII letters. No official Quordle answer list, NYT ratings or other players’ results are used.
