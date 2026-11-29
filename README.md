# Old James

Old James is a Windows card table for solitaire, Blackjack, and multiplayer
card games against computer opponents. Open **Old James** from Start and choose a game. Click
an eligible card, then a marked destination or an action. In trick-taking
games, click an eligible card to play it. **Rules** shows the selected variant.

[Download the Windows installer](https://github.com/ianrastall/old-james/releases)
or [report a problem](https://github.com/ianrastall/old-james/issues).

## Games

- **Poker** — Heads-up fixed-limit Texas Hold’em, Omaha Hi, Five-Card Draw,
  and Seven-Card Stud. All use play chips.
- **Blackjack** — Single-deck play against a built-in dealer using play chips.
- **Other multiplayer games** — Contract Bridge with raw duplicate scoring,
  Hearts, Spades, single-deck Pinochle, Euchre, Basic Rummy, Gin Rummy, and Cribbage.
- **Solitaire**
  - Klondike and Double Klondike (Draw One and Draw Three), and Westcliff.
  - Yukon, Russian Solitaire, Alaska, and Australian Patience.
  - Diplomat, Rows of Four, Lady Palk, Congress, Parliament, and Forty Thieves.
  - Pyramid and TriPeaks, both won by clearing the tableau.
  - Spider One Suit, Spider Two Suits, Grandfather’s Clock, and FreeCell.

The original Klondike and Double Klondike entries draw one card at a time.
Both Draw Three entries allow unlimited redeals. Rules for the individual
variants are available from **Rules** in the app.

Every game's rules page is written by the engine from the rules it plays, with
the ruleset's numbers filled in, so it always describes the game in front of
you. In solitaire, the trick games, Cribbage, Gin Rummy and Basic Rummy,
select a card that cannot be played, or a place the selected card cannot go,
and Old James names the rule that stops it. **Show rule** opens the rules page
at that rule. In Poker and Blackjack every choice is a button, and only legal
choices are offered.

In Basic Rummy the discards are turned over once when the stock runs out. If the
stock runs out again, the deal ends with no score.

In solitaire, select **Hint** or press **Ctrl+H** to see a suggested legal
move. The hint uses the visible table, leaves the move for you to play and says
why it was chosen: a foundation move first, then one that turns over a hidden
card, and so on down to drawing from the stock.

Open **Game → Deal number…** in solitaire to restart the current deal, play a
specific deal number, or copy the displayed number. Share the number along with
the game variant. For custom games, use the same ruleset file. Playing a
numbered deal replaces that game's saved table.

Variant references include [Yukon](https://pysolfc.sourceforge.io/doc/rules/yukon.html),
[Australian Patience](https://www.goodsol.com/pgshelp/australian_patience.htm),
[Rows of Four](https://www.goodsol.com/pgshelp/rows_of_four.htm),
[Parliament](https://pysolfc.sourceforge.io/doc/rules/parliament.html),
[Westcliff](https://www.bvssolitaire.com/rules/westcliff.htm),
[Pyramid](https://www.goodsol.com/pgshelp/pyramid_clear.htm),
[TriPeaks](https://pysolfc.sourceforge.io/doc/rules/threepeaks.html), and
[Cribbage](https://www.cribbage.org/NewSite/rules/).

Every multiplayer game has built-in opponents. Each seat decides from its
own hand, the cards it passed, the bidding, dummy, any meld shown and the cards
already played. In Hearts, Spades, Bridge and Pinochle, a seat chooses a card by dealing the
unseen cards many times in ways that fit what it has seen, playing each legal
card out to the end of the deal, and keeping the card with the best average
result. In Pinochle, a seat bids and names trump the same way: it deals the
other hands many times, makes the exchange, counts meld and plays each deal
out. Bridge seats bid a natural system: 1NT shows 15–17 balanced, 2NT 20–21,
one of a suit 12–21 with five-card majors, two and three of a suit are weak,
and later calls aim for game with 25 points and slam with 33. In the play, the
deals also fit what each seat's calls showed, and the declarer plays dummy.
In the Rummy games, Old James keeps the hand with the lowest expected
deadwood after the next draw and avoids discarding cards you have taken from
the discard pile or could lay off. In Cribbage, Old James lays away the two
cards that leave the best expected hand, counting the crib for or against it,
and pegs by playing each card out against many possible hands that fit what
you have played and any Go you have said. In Poker, Old James deals your
hidden cards many times. It weights each deal by how well it fits your checks,
calls and raises on each street. It plays out the rest of the hand to estimate
its chance of winning, then bets, calls or folds from that chance and the
price of the call. It bluffs now and then. Over a match it notices how often
you raise and how often you fold, and adjusts its reads and bluffs to match.
In Five-Card Draw it replaces the cards that win most often against those
deals. On your turn in these games, select
**Hint** or press **Ctrl+H** to see what the built-in player would do. The
suggested card or action is marked and left for you to play, with the reason
the built-in player chose it: the chance of winning and the price of a call in
poker, what a bid tells your partner in Bridge, or how each card fared when
played out against guesses at the hidden hands.

The **Settings** dialog sets the accent color.

Each game saves its table locally after every move, including solitaire undo
history. Select a game to return to its table. Reopening Old James returns to
the last game you opened. **New game** replaces the selected game's saved table.

### Add a game

Open **Game → Open ruleset folder**, place a version 1 JSON file there, then
select **Game → Reload games**. Use the [bundled rulesets](rulesets/) as
examples. The engine validates supported rules and fields when it loads each
file. The solitaire family lets rulesets configure deck composition, the
deal, column building, movable groups, stock, cells, and foundations.
Rulesets need no `summary`: the engine writes each game's rules page, and a
`summary`, if present, appears above it. If a file has a mistake, the message
names the setting.
Multiplayer files select a supported rules family and its parameters. A
mechanic outside those families needs a new engine primitive.

## Build and install

Build on Windows 11 24H2 or later with .NET SDK 10.0.113, Rust with the x64
MSVC build tools, and Inno Setup 6. Clone [Jupiter.UI](https://github.com/ianrastall/jupiter-ui)
into a `jupiter-ui` folder alongside `old-james`.
Run `pwsh -File build.ps1` to build `dist/Old-James-Setup.exe`. The installer
includes the app runtimes. Settings and custom rulesets are stored
under `%LOCALAPPDATA%\Old James Cards`, along with saved games.

Run `cargo test --locked --manifest-path core/Cargo.toml` for the rules engine
checks. The WinUI build runs the Jupiter style check automatically.

## Card artwork

Old James uses the approved **Standard** English-pattern SVG deck from the
sibling `playing-cards` repository at
`3db4b67955d66fc0800abbf72ea9c57a404b4284`. Each pack includes 52 suited faces
and the blue lattice back.

| Pack | SVG viewBox size |
| --- | --- |
| [Poker](assets/cards/standard/poker/) | 240 × 336 |
| [Bridge](assets/cards/standard/bridge/) | 216 × 336 |

Suited faces use `faces/<suit>/<rank>.svg` and the back is `backs/blue.svg`.
The bundled copies expand SVG symbols, references, and lattice tiles into
vector shapes for WinUI. The faces adapt Adrian Kennard's SVG playing cards.
The artwork's [CC0 license](assets/cards/standard/LICENSE) accompanies the files.
The app icon uses the Design 1 ace and back under their
[MIT license](assets/OldJames-icon.LICENSE).
