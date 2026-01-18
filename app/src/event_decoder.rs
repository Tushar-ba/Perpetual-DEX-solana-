use borsh::BorshDeserialize;
use sha2::{Sha256, Digest};
use solana_sdk::pubkey::Pubkey;
use log::{info, warn, debug};

#[derive(Debug, Clone)]
pub enum PerpDexEvent {
    Deposit(DepositEvent),
    Withdraw(WithdrawEvent),
    PositionOpened(PositionOpenedEvent),
    PositionClosed(PositionClosedEvent),
}

#[derive(Debug, Clone, BorshDeserialize)]
pub struct DepositEvent {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
}

#[derive(Debug, Clone, BorshDeserialize)]
pub struct WithdrawEvent {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
}

#[derive(Debug, Clone, BorshDeserialize)]
pub struct PositionOpenedEvent {
    pub position: Pubkey,
    pub vault: Pubkey,
    pub user: Pubkey,
    pub side: u8,
    pub size_usd: u64,
    pub entry_price: u64,
    pub collateral_locked: u64,
}

#[derive(Debug, Clone, BorshDeserialize)]
pub struct PositionClosedEvent {
    pub position: Pubkey,
    pub vault: Pubkey,
    pub user: Pubkey,
    pub pnl: i64,
    pub returned_amount: u64,
}

fn compute_discriminator(event_name: &str) -> [u8; 8] {
    let preimage = format!("event:{}", event_name);
    let hash = Sha256::digest(preimage.as_bytes());
    let mut discriminator = [0u8; 8];
    discriminator.copy_from_slice(&hash[..8]);
    discriminator
}

pub struct EventDecoder {
    deposit_discriminator: [u8; 8],
    withdraw_discriminator: [u8; 8],
    position_opened_discriminator: [u8; 8],
    position_closed_discriminator: [u8; 8],
}

impl EventDecoder {
    pub fn new() -> Self {
        let deposit_discriminator = compute_discriminator("DepositEvent");
        let withdraw_discriminator = compute_discriminator("WithdrawEvent");
        let position_opened_discriminator = compute_discriminator("PositionOpenedEvent");
        let position_closed_discriminator = compute_discriminator("PositionClosedEvent");

        debug!("Deposit discriminator: {:?}", deposit_discriminator);
        debug!("Withdraw discriminator: {:?}", withdraw_discriminator);
        debug!("PositionOpened discriminator: {:?}", position_opened_discriminator);
        debug!("PositionClosed discriminator: {:?}", position_closed_discriminator);

        Self {
            deposit_discriminator,
            withdraw_discriminator,
            position_opened_discriminator,
            position_closed_discriminator,
        }
    }

    pub fn try_decode_log(&self, log: &str) -> Option<PerpDexEvent> {
        if !log.starts_with("Program data: ") {
            return None;
        }

        let base64_data = log.strip_prefix("Program data: ")?;
        let data = match base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            base64_data.trim(),
        ) {
            Ok(d) => d,
            Err(e) => {
                warn!("Failed to decode base64 event data: {}", e);
                return None;
            }
        };

        if data.len() < 8 {
            return None;
        }

        let discriminator: [u8; 8] = data[..8].try_into().ok()?;
        let event_data = &data[8..];

        if discriminator == self.deposit_discriminator {
            match DepositEvent::try_from_slice(event_data) {
                Ok(event) => {
                    info!("Decoded DepositEvent: vault={}, user={}, amount={}", 
                        event.vault, event.user, event.amount);
                    return Some(PerpDexEvent::Deposit(event));
                }
                Err(e) => warn!("Failed to deserialize DepositEvent: {}", e),
            }
        } else if discriminator == self.withdraw_discriminator {
            match WithdrawEvent::try_from_slice(event_data) {
                Ok(event) => {
                    info!("Decoded WithdrawEvent: vault={}, user={}, amount={}", 
                        event.vault, event.user, event.amount);
                    return Some(PerpDexEvent::Withdraw(event));
                }
                Err(e) => warn!("Failed to deserialize WithdrawEvent: {}", e),
            }
        } else if discriminator == self.position_opened_discriminator {
            match PositionOpenedEvent::try_from_slice(event_data) {
                Ok(event) => {
                    info!("Decoded PositionOpenedEvent: position={}, user={}, size={}", 
                        event.position, event.user, event.size_usd);
                    return Some(PerpDexEvent::PositionOpened(event));
                }
                Err(e) => warn!("Failed to deserialize PositionOpenedEvent: {}", e),
            }
        } else if discriminator == self.position_closed_discriminator {
            match PositionClosedEvent::try_from_slice(event_data) {
                Ok(event) => {
                    info!("Decoded PositionClosedEvent: position={}, user={}, pnl={}", 
                        event.position, event.user, event.pnl);
                    return Some(PerpDexEvent::PositionClosed(event));
                }
                Err(e) => warn!("Failed to deserialize PositionClosedEvent: {}", e),
            }
        } else {
            debug!("Unknown event discriminator: {:?}", discriminator);
        }

        None
    }

    pub fn decode_logs(&self, logs: &[String]) -> Vec<PerpDexEvent> {
        logs.iter()
            .filter_map(|log| self.try_decode_log(log))
            .collect()
    }
}

impl Default for EventDecoder {
    fn default() -> Self {
        Self::new()
    }
}
