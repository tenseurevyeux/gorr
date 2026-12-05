# Gorr

Gorr is a desktop, peer-to-peer Go client written in Rust. Two players can start a game directly from the application: one player hosts and shares an Iroh endpoint ticket, while the other pastes that ticket to join. No dedicated game server or account is required.

The current client plays on a 13×13 board and supports placing stones, passing, and resigning.

## Why Gorr

The project is small by design, but the game layer is built around a few solid ideas:

- **Direct peer-to-peer games.** Players connect through Iroh using a shareable endpoint ticket instead of relying on a central game service.
- **Moves can be verified.** Every network move is signed by its player and linked to the preceding move. The receiver checks the sequence, chain link, signature, turn order, move legality, and resulting state hash before accepting it.
- **Clear separation of concerns.** The workspace separates Go rules, networking, and the desktop application, making each part easier to understand and evolve.
- **Built for more than one board size.** The rules engine supports 9×9, 13×13, and 19×19 boards. The current GUI intentionally uses 13×13.

## Getting started

### Prerequisites

Install the current stable [Rust toolchain](https://www.rust-lang.org/tools/install), including Cargo.

### Run the application

From the repository root:

```sh
cargo run -p gui --bin gors
```

Cargo will download and compile the required dependencies on the first run.

### Start a game

1. On the first computer, select **Host game**.
2. Copy the endpoint ticket displayed by the app and send it to the other player.
3. On the second computer, select **Connect to game**, paste the ticket, and choose **Connect**.
4. The host plays Black; the joining player plays White.

Once connected, select an empty intersection to play. Use **Pass** or **Resign** when needed.

## Workspace layout

| Crate | Purpose |
| --- | --- |
| [`ker`](ker) | The Go rules engine: board representation, captures, move validation, superko tracking, game state, and state hashing. |
| [`api`](api) | Multiplayer protocol and session layer: signed move blocks, chain validation, synchronization messages, and Iroh transport. |
| [`gui`](gui) | The Iced desktop client: host/join flow, ticket sharing, connection status, and the interactive board. |

## Current scope

Gorr is focused on a clean head-to-head game flow. It does not yet include scoring, persistent games, account management, or a polished competitive-client interface. If a connection drops, the app reports the error and ends the active connection; it does not currently offer a way to resume the game from the existing history.

## Planned features

The following work is ordered by priority:

1. **Improve the GUI appearance** — refine layout, typography, visual feedback, and the overall board experience.
2. **Highlight the last move** — make the most recent move immediately visible on the board.
3. **Add score counting** — calculate and display the final result after both players pass.
4. **Add 9×9 and 19×19 board options** — expose the board sizes already supported by the rules engine in the host flow and adapt the board view to each size.
5. **Add reconnection** — let players restore a dropped session and synchronize their move history.
6. **Add a revenge / replay feature** — make it easy to start another game with the same opponent after a result.
7. **Add a moves sidebar** — show the chronological move list alongside the board.
8. **Add emotions** — allow lightweight player reactions during a game.
