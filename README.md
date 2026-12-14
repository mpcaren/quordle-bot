<img src="assets/robot.svg" width="64" height="64" alt="">

# QuordleBot

QuordleBot is a native Rust and GPUI desktop app for reviewing a four-board word puzzle. All computation happens on the device. It starts with an editable sample game and saves only the precision preference.

## Review a game

1. Choose **New game**. Enter one to nine guesses in order, then enter the four distinct solutions in reading order. A loss or an incomplete game is fine.
2. Type continuously or paste space-, comma- or line-separated words into each section. Click a word to replace it. Tab moves to the next word. Use **Analyze game**, Ctrl+Enter on Windows or Command+Return on macOS.
3. Click a guess to see its expected cost and results on each board. Cycle through the five bot picks with the down chevron. Choose **Feedback groups** to explore which words each possible color pattern leaves. The actual group appears first.
4. Use 1–9 or the left and right arrows to move between turns. Escape returns to the overview. **Bot’s game** replays an independent attempt on the left. **Copy results** puts an answer-free summary on the clipboard.

## Build

Use current stable Rust with Cargo. Run `cargo test --locked` for the solver and input tests.

### Windows

Install the Microsoft C++ build tools and Windows SDK. Run `cargo build --locked --release`, then open `target/release/quordle-bot.exe`. The word list and icon are embedded.

### macOS

Use an Apple Silicon or Intel Mac with the Apple command line tools and Rust installed through rustup. From the project directory run `bash macos/build.command`. For only the current Mac’s architecture use `bash macos/build.command native`.

The script runs the tests on the host, compiles the app, verifies the requested architectures, applies an ad hoc signature and creates a ZIP in `target/macos`. The universal build combines arm64 and x86_64. Open `target/macos/QuordleBot.app` or copy it to Applications. The app targets macOS 12 or later and uses Metal. The package has no Developer ID signature or Apple notarization, so macOS may block a downloaded build. A local build is also supported.

## How the analysis works

* Each board keeps all answers consistent with previous feedback. Exact matches consume letters before misplaced matches. A solved board retires immediately. **Left** totals candidate counts across the open boards. **Info** is the fraction removed from the initial sum of the four log₂ candidate counts. A known answer still costs one submission.
* The engine screens the dictionary by feedback partitions and solve probability. It simulates the best 16, up to three additional candidates from each board, and the played word. Everyone faces the same possible answer sets, without repeated solutions. Small endgames enumerate all sets. Larger positions use reproducible samples. The continuation policy submits known answers, then evaluates up to eight candidates per distinct pool. Simulations count the current guess and run until all four are solved, even beyond nine. The displayed bot replay has the usual nine-guess limit.
* **Skill** is 99 minus 60 points per extra expected guess versus the bot’s top tested move, rounded and bounded to 0–99. Overall skill excludes the opening move. **Luck** measures how often the same guess would have left more candidates, with half credit for ties. A dash indicates an invariant result or an unavailable average.
* **Precision** adjusts the number of simulated answer sets per tested move continuously from 64 to 65,536 on a logarithmic scale. The default is 2,048. Startup measurements calibrate the time estimate, which adapts after larger runs. The reported sampling uncertainty uses twice the standard error of paired differences. It does not capture dictionary, shortlisting or continuation-policy bias. Even exhaustive answer enumeration does not prove globally optimal play.
* The independent model uses [Donald Knuth’s Stanford GraphBase five-letter words](https://github.com/charlesreid1/five-letter-words) in their original order. It excludes most words ending in S except SS, IS and US, leaving 4,081 equally weighted candidates. Any additional solutions entered are included for that game, which can affect recommendations. Guesses need only be five ASCII letters. No official Quordle answer list, NYT ratings or other players’ results are used.
