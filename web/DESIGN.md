# Rustload UI design notes

The brand itself (name, logo, voice) is described in [`docs/brand`](../docs/brand/README.md). These
notes cover the interface; the site (`site/`) follows them too.

## The idea

**A column of colour feeds the list.** The solid rail on the left is where downloads come from: each
one on the move is a row of the same colour growing out of it, cut exactly where the progress is. A
download is never described next to a small bar: the row _is_ the bar.

That colour (`--flow`) therefore means one thing, _moving_. While everything is paused, or the server
is unreachable, `.at-rest` turns the rail and the rows to steel together: the state of Rustload is
visible from across the room.

## Principles

1. **One page.** The list is the whole application: what moves, what failed, what comes next, what is
   done. The rail filters it, a click opens the details beside it. Settings are the only other place.
2. **One field.** It takes links (added at once) and words (they filter the list). Pasting and dropping
   work anywhere. There is no "add" dialog and no command palette.
3. **Nothing to press that Rustload can do.** Links are checked, dead ones and duplicates left out,
   pages searched, accounts and the installation tested, settings saved: all by themselves. A button
   exists only when the answer is the user's. Before adding one, find out why it cannot be automatic.
4. **Plain words.** "Being prepared", "Tries again in 2 min", "Nothing here right now". No jargon in
   the list; precise terms belong to _Fine-tune_ and _Advanced_, which stay folded.
5. **Flat.** No cards, no shadows except on what floats, no gradients. Groups are tinted blocks
   (`Panel`); the list has no boxes at all. Hierarchy comes from size and weight.
6. **Solid, hatched, grey.** Solid colour: bytes arriving here. Hatched: work done elsewhere (a debrid
   service). Grey fill: local work once the bytes are here (verifying, unpacking).

## Six looks

`data-variant` on the root picks one, `.dark` follows; the user has a light and a dark favourite and
_Follow the system_ switches between them (`lib/themes.ts`, `lib/stores/theme.svelte.ts`,
`public/theme-init.js` for the first paint).

|       |                   |                    |                       |
| ----- | ----------------- | ------------------ | --------------------- |
| Light | `rust` `#bf4417`  | `cobalt` `#2348c5` | `verdigris` `#0b6a58` |
| Dark  | `ember` `#ab3f16` | `abyss` `#0c6d7c`  | `violet` `#6040c4`    |

Each one defines the same tokens in `src/app.css`, with greys tinted by its own colour. White text
must stay readable on `flow` (4.5:1), and the pages never name a colour: `bg-flow`, `text-on-flow`,
`bg-panel`, `bg-sunken`, `text-fg-muted`, `border-line`, `text-bad`... Adding a look is one block of
tokens, one line in `themes.ts` and one in `src/settings.rs`.

`bad` is a crimson, never close to a `flow`: a failed download has no fill at all, only its reason in
words and _Retry_.

## Type

**Mona Sans** variable (width and weight axes), self-hosted, for everything; logs and paths use the
system monospace. Figures that matter (speed, percentages) use `readout`: 78 % width, 600 weight. Use
the default figures, not the tabular ones, whose zero is slashed. The wordmark stays in Archivo.

A title is always larger than what it announces: page 1.5rem and up, section of a page or of the list
1.125rem, text 1rem or 0.9375rem, notes 0.875rem and never less. A label smaller than its content is
only for the name of a field.

## Space

- **Large screens are used**: the root font size grows with the window (`app.css`), so sizes are in `rem`;
  a page with a maximum width is centred, never left against the rail.
- **Nothing scrolls sideways**, at any width: what does not fit wraps, folds, or goes into a menu. The
  list of the rail is the only part of it that scrolls, the logo and the status stay.
- Settings have two columns when there is room, the title and its sentence on the left, the controls on
  the right (`Panel`), and one column otherwise. Lines of text stay under 75 characters or so.
- On a phone, the rail is a band with three tabs and a native menu for the rest (`PhoneBar`).

## Building blocks

- `layout/`: `FallingMark` (the arrow of the sign-in page, and of the site), `Rail` and `PhoneBar`,
  `RailStatus`, `SpeedLine`, `LimitMenu`.
- `downloads/`: `Omnibox`, `AddPanel` (what was pasted, checked as it stands there), `FlowRow` and
  `Fill` (a row that is its own progress: its content is drawn twice and cut by a `clip-path`),
  `ListRow`, `Inspector`, `Blockers` (what holds the queue back), `FirstSteps`.
- `settings/`: one file per panel; `ThemePicker` draws the looks.
- `ui/`: the controls. Shared class recipes live in `ui/styles.ts`, status colours in
  `lib/utils/status.ts`, package rules (moving, paused, progress) in `lib/utils/packages.ts`, and all
  formatting in `lib/utils/format.ts`.

Motion is limited to the fills (they glide for the second between two updates), the panel of pasted
links and the details; `prefers-reduced-motion` turns it off.
