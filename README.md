# Perp DEX

A perpetual futures decentralized exchange built on Solana using the Anchor framework. This project implements a collateral vault system with leveraged position trading.

## Architecture

```
perp-dex/
├── programs/perp-dex/    # Solana program (smart contract)
├── app/                  # Rust backend (event indexer, API)
├── tests/                # TypeScript integration tests
└── migrations/           # Anchor migrations
```

## Core Components

### 1. Collateral Vault

Each user has a personal vault (PDA) that holds their collateral. The vault tracks:

- `total_balance` - Total equity in the vault
- `locked_balance` - Collateral locked in open positions
- `available_balance` - Withdrawable balance (total - locked)

### 2. Positions

Leveraged long/short positions with the following parameters:

- `side` - Long or Short
- `size_usd` - Position size in USD
- `entry_price` - Price at position entry
- `collateral_locked` - Margin held for this position

## Formulas

### Margin Calculation

```
Required Margin = Position Size / Leverage
```

Example: Opening a $10,000 position with 10x leverage requires $1,000 margin.

### PnL Calculation

For Long positions:
```
PnL = ((Exit Price - Entry Price) / Entry Price) * Position Size
```

For Short positions:
```
PnL = ((Entry Price - Exit Price) / Entry Price) * Position Size
```

### Settlement

When closing a position:
```
Returned Amount = Locked Collateral + PnL
```

If `Returned Amount < 0`, the position is liquidated (returns 0).

## Instructions

| Instruction | Description |
|-------------|-------------|
| `initialize_vault` | Create a new collateral vault for a user |
| `deposit` | Deposit tokens into the vault |
| `withdraw` | Withdraw available balance from the vault |
| `open_position` | Open a leveraged position, locking collateral |
| `close_position` | Close a position, calculate PnL, settle balance |

## Events

The program emits the following events for backend indexing:

| Event | Fields |
|-------|--------|
| `DepositEvent` | vault, user, amount, new_balance |
| `WithdrawEvent` | vault, user, amount, new_balance |
| `PositionOpenedEvent` | position, vault, user, side, size_usd, entry_price, collateral_locked |
| `PositionClosedEvent` | position, vault, user, pnl, returned_amount |

## Backend

The `app/` directory contains a Rust backend that:

- Listens for program events via WebSocket (`logsSubscribe`)
- Decodes Anchor events using discriminators
- Stores transaction history in MongoDB
- Provides REST API for transaction building

See [app/README.md](app/README.md) for backend documentation.

## Development

### Prerequisites

- Rust 1.70+
- Solana CLI 1.18+
- Anchor CLI 0.30+
- Node.js 18+
- MongoDB

### Setup

```bash
# Install dependencies
yarn install

# Build the program
anchor build

# Start local validator
solana-test-validator

# Deploy
anchor deploy

# Run tests
anchor test --skip-local-validator

# Start backend
cd app && cargo run
```

### Environment Variables

Create `app/.env`:
```
MONGODB_URI=mongodb://localhost:27017
SOLANA_RPC_URL=http://localhost:8899
PROGRAM_ID=8kCBqVDdXSAAVfxhx2ZsCKHCzgLkHvY5GkyeqUMh8pkT
API_PORT=8080
RECONCILER_INTERVAL_SECONDS=300
```

## Program ID

```
8kCBqVDdXSAAVfxhx2ZsCKHCzgLkHvY5GkyeqUMh8pkT
```

## License

MIT
