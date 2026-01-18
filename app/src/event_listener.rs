use solana_pubsub_client::pubsub_client::PubsubClient;
use solana_sdk::pubkey::Pubkey;
use solana_client::rpc_config::{RpcTransactionLogsConfig, RpcTransactionLogsFilter};
use solana_sdk::commitment_config::CommitmentConfig;
use std::str::FromStr;
use log::{info, error, warn};

use crate::config::Config;
use crate::db::Db;
use crate::event_decoder::{EventDecoder, PerpDexEvent};
use crate::models::{Transaction, TransactionType, TransactionStatus};
use bson::DateTime as BsonDateTime;

pub struct EventListener {
    ws_url: String,
    program_id: Pubkey,
    db: Db,
    decoder: EventDecoder,
}

impl EventListener {
    pub fn new(config: &Config, db: Db) -> Result<Self, anyhow::Error> {
        let ws_url = config.solana_rpc_url
            .replace("http://", "ws://")
            .replace("https://", "wss://")
            .replace(":8899", ":8900");

        let program_id = Pubkey::from_str(&config.program_id)?;

        info!("EventListener configured with WS URL: {}", ws_url);

        Ok(Self {
            ws_url,
            program_id,
            db,
            decoder: EventDecoder::new(),
        })
    }

    pub async fn start(&self) {
        info!("Starting WebSocket event listener for program: {}", self.program_id);
        
        loop {
            match self.subscribe_and_listen().await {
                Ok(_) => {
                    info!("WebSocket subscription ended, reconnecting...");
                }
                Err(e) => {
                    error!("WebSocket error: {}, reconnecting in 5s...", e);
                }
            }
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
        }
    }

    async fn subscribe_and_listen(&self) -> Result<(), anyhow::Error> {
        let ws_url = self.ws_url.clone();
        let program_id = self.program_id;
        let decoder = EventDecoder::new();
        let db = self.db.clone();

        tokio::task::spawn_blocking(move || {
            info!("Connecting to WebSocket: {}", ws_url);
            
            let filter = RpcTransactionLogsFilter::Mentions(vec![program_id.to_string()]);
            let config = RpcTransactionLogsConfig {
                commitment: Some(CommitmentConfig::confirmed()),
            };

            match PubsubClient::logs_subscribe(&ws_url, filter, config) {
                Ok((subscription, receiver)) => {
                    info!("WebSocket connected! Listening for events...");
                    
                    loop {
                        match receiver.recv() {
                            Ok(log_response) => {
                                let signature = &log_response.value.signature;
                                let logs = &log_response.value.logs;
                                
                                let events = decoder.decode_logs(logs);
                                
                                if !events.is_empty() {
                                    info!("Transaction {}: {} events decoded", signature, events.len());
                                    
                                    let rt = tokio::runtime::Handle::current();
                                    for event in events {
                                        let db_clone = db.clone();
                                        let sig = signature.clone();
                                        rt.spawn(async move {
                                            if let Err(e) = process_event(&db_clone, &sig, event).await {
                                                error!("Failed to process event: {}", e);
                                            }
                                        });
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("WebSocket receive error: {}", e);
                                break;
                            }
                        }
                    }
                    
                    drop(subscription);
                }
                Err(e) => {
                    error!("Failed to subscribe to logs: {}", e);
                }
            }
        }).await?;

        Ok(())
    }
}

async fn process_event(db: &Db, signature: &str, event: PerpDexEvent) -> Result<(), anyhow::Error> {
    match event {
        PerpDexEvent::Deposit(e) => {
            let transaction = Transaction {
                id: signature.to_string(),
                vault_address: e.vault.to_string(),
                user_address: e.user.to_string(),
                tx_type: TransactionType::Deposit,
                amount: e.amount.to_string(),
                status: TransactionStatus::Confirmed,
                block_time: BsonDateTime::now(),
                slot: 0,
            };
            if upsert_transaction(db, transaction).await? {
                info!("Stored DepositEvent: {} deposited {} to vault {}", 
                    e.user, e.amount, e.vault);
                update_vault_balance(db, &e.vault.to_string(), e.new_balance).await?;
            }
        }
        PerpDexEvent::Withdraw(e) => {
            let transaction = Transaction {
                id: signature.to_string(),
                vault_address: e.vault.to_string(),
                user_address: e.user.to_string(),
                tx_type: TransactionType::Withdraw,
                amount: e.amount.to_string(),
                status: TransactionStatus::Confirmed,
                block_time: BsonDateTime::now(),
                slot: 0,
            };
            if upsert_transaction(db, transaction).await? {
                info!("Stored WithdrawEvent: {} withdrew {} from vault {}", 
                    e.user, e.amount, e.vault);
                update_vault_balance(db, &e.vault.to_string(), e.new_balance).await?;
            }
        }
        PerpDexEvent::PositionOpened(e) => {
            let transaction = Transaction {
                id: signature.to_string(),
                vault_address: e.vault.to_string(),
                user_address: e.user.to_string(),
                tx_type: TransactionType::Lock,
                amount: e.collateral_locked.to_string(),
                status: TransactionStatus::Confirmed,
                block_time: BsonDateTime::now(),
                slot: 0,
            };
            if upsert_transaction(db, transaction).await? {
                info!("Stored PositionOpenedEvent: {} opened position, locked {} collateral", 
                    e.user, e.collateral_locked);
            }
        }
        PerpDexEvent::PositionClosed(e) => {
            let transaction = Transaction {
                id: signature.to_string(),
                vault_address: e.vault.to_string(),
                user_address: e.user.to_string(),
                tx_type: TransactionType::Unlock,
                amount: e.returned_amount.to_string(),
                status: TransactionStatus::Confirmed,
                block_time: BsonDateTime::now(),
                slot: 0,
            };
            if upsert_transaction(db, transaction).await? {
                info!("Stored PositionClosedEvent: {} closed position, PnL={}, returned {}", 
                    e.user, e.pnl, e.returned_amount);
            }
        }
    }
    Ok(())
}

async fn upsert_transaction(db: &Db, transaction: Transaction) -> Result<bool, anyhow::Error> {
    use mongodb::options::UpdateOptions;
    
    let filter = mongodb::bson::doc! { "_id": &transaction.id };
    let update = mongodb::bson::doc! {
        "$setOnInsert": {
            "_id": &transaction.id,
            "vault_address": &transaction.vault_address,
            "user_address": &transaction.user_address,
            "type": mongodb::bson::to_bson(&transaction.tx_type)?,
            "amount": &transaction.amount,
            "status": mongodb::bson::to_bson(&transaction.status)?,
            "block_time": transaction.block_time,
            "slot": transaction.slot as i64,
        }
    };
    
    let options = UpdateOptions::builder().upsert(true).build();
    let result = db.transactions.update_one(filter, update, options).await?;
    
    Ok(result.upserted_id.is_some())
}

async fn update_vault_balance(db: &Db, vault_address: &str, new_balance: u64) -> Result<(), anyhow::Error> {
    let filter = mongodb::bson::doc! { "_id": vault_address };
    let update = mongodb::bson::doc! {
        "$set": {
            "state.total_balance": new_balance.to_string(),
            "state.available_balance": new_balance.to_string(),
        }
    };
    
    db.vaults.update_one(filter, update, None).await?;
    Ok(())
}
