# Perp DEX Backend

Rust backend service for the Perp DEX Solana program. Provides real-time event indexing and REST API for transaction building.

## Features

- WebSocket event listener using Solana `logsSubscribe`
- Anchor event decoding with discriminator matching
- MongoDB storage for transactions and vault states
- REST API for building deposit/withdraw transactions
- Periodic reconciliation with on-chain state

## Architecture

```
app/
├── src/
│   ├── main.rs           # Application entry point
│   ├── config.rs         # Environment configuration
│   ├── db.rs             # MongoDB connection
│   ├── event_listener.rs # WebSocket event listener
│   ├── event_decoder.rs  # Anchor event decoder
│   ├── reconciler.rs     # On-chain state reconciliation
│   ├── handlers.rs       # HTTP request handlers
│   ├── models.rs         # Data models
│   └── utils.rs          # Utility functions
├── Cargo.toml
└── .env
```

## Event Decoding

Anchor events are logged as base64-encoded data with the format:

```
Program data: <base64>
```

The decoder:
1. Extracts the base64 data from log lines
2. Computes discriminator: `sha256("event:EventName")[0..8]`
3. Matches discriminator to event type
4. Deserializes remaining bytes using Borsh

### Supported Events

| Event | Discriminator Formula |
|-------|----------------------|
| DepositEvent | `sha256("event:DepositEvent")[0..8]` |
| WithdrawEvent | `sha256("event:WithdrawEvent")[0..8]` |
| PositionOpenedEvent | `sha256("event:PositionOpenedEvent")[0..8]` |
| PositionClosedEvent | `sha256("event:PositionClosedEvent")[0..8]` |

## API Endpoints

### Health Check
```
GET /health
```

Response:
```json
{ "status": "ok", "service": "perp-dex-backend" }
```

### Build Deposit Transaction
```
POST /tx/deposit
Content-Type: application/json

{
  "user": "<pubkey>",
  "amount": "1000000000",
  "mint": "<token_mint_pubkey>"
}
```

### Build Withdraw Transaction
```
POST /tx/withdraw
Content-Type: application/json

{
  "user": "<pubkey>",
  "amount": "1000000000"
}
```

## Database Schema

### transactions collection
```json
{
  "_id": "<signature>",
  "vault_address": "<pubkey>",
  "user_address": "<pubkey>",
  "type": "DEPOSIT | WITHDRAW | LOCK | UNLOCK",
  "amount": "1000000000",
  "status": "CONFIRMED",
  "block_time": "<datetime>",
  "slot": 12345
}
```

### vaults collection
```json
{
  "_id": "<vault_pubkey>",
  "owner": "<user_pubkey>",
  "token_account": "<ata_pubkey>",
  "state": {
    "total_balance": "1000000000",
    "locked_balance": "0",
    "available_balance": "1000000000",
    "last_updated_slot": 12345
  },
  "created_at": "<datetime>"
}
```

## Configuration

Environment variables (`.env`):

| Variable | Description | Default |
|----------|-------------|---------|
| `MONGODB_URI` | MongoDB connection string | required |
| `SOLANA_RPC_URL` | Solana RPC endpoint | `http://localhost:8899` |
| `PROGRAM_ID` | Deployed program ID | required |
| `API_PORT` | HTTP server port | `8080` |
| `RECONCILER_INTERVAL_SECONDS` | State sync interval | `300` |

## Running

```bash
# Development
cargo run

# Production
cargo build --release
./target/release/app
```

## Dependencies

- `actix-web` - HTTP server
- `solana-pubsub-client` - WebSocket subscriptions
- `solana-client` - RPC client
- `mongodb` - Database driver
- `borsh` - Event deserialization
- `sha2` - Discriminator computation
