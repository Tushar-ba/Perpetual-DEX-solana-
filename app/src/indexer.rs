use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::{pubkey::Pubkey, signature::Signature, commitment_config::CommitmentConfig};
use solana_transaction_status::UiTransactionEncoding;
use crate::config::Config;
use crate::db::Db;
use crate::models::{Transaction, TransactionType, TransactionStatus, VaultState};
use std::str::FromStr;
use log::{info, error, warn};
use bson::DateTime as BsonDateTime;

pub struct Indexer {
    rpc_client: RpcClient,
    program_id: Pubkey,
    db: Db,
}

impl Indexer {
    pub fn new(config: &Config, db: Db) -> Result<Self, anyhow::Error> {
        let rpc_client = RpcClient::new_with_commitment(
            config.solana_rpc_url.clone(),
            CommitmentConfig::confirmed(),
        );
        let program_id = Pubkey::from_str(&config.program_id)?;

        Ok(Self {
            rpc_client,
            program_id,
            db,
        })
    }

    pub async fn start(&self) {
        info!("Starting event indexer...");
        
        loop {
            match self.index_events().await {
                Ok(_) => {
                    tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                }
                Err(e) => {
                    error!("Error indexing events: {}", e);
                    tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
                }
            }
        }
    }

    async fn index_events(&self) -> Result<(), anyhow::Error> {
        let signatures = self.rpc_client.get_signatures_for_address(&self.program_id).await?;
        
        for sig_info in signatures.iter().take(100) {
            let existing = self.db.transactions
                .find_one(
                    mongodb::bson::doc! { "_id": sig_info.signature.to_string() },
                    None,
                )
                .await?;

            if existing.is_some() {
                continue;
            }

            let signature = Signature::from_str(&sig_info.signature.to_string()).unwrap();
            match self.rpc_client.get_transaction(
                &signature,
                UiTransactionEncoding::JsonParsed,
            ).await {
                Ok(tx) => {
                    if let Err(e) = self.process_transaction(&tx, &sig_info.signature).await {
                        warn!("Failed to process transaction {}: {}", sig_info.signature, e);
                    }
                }
                Err(e) => {
                    warn!("Failed to get transaction {}: {}", sig_info.signature, e);
                }
            }
        }

        Ok(())
    }

    async fn process_transaction(
        &self,
        tx: &solana_transaction_status::EncodedConfirmedTransactionWithStatusMeta,
        signature: &str,
    ) -> Result<(), anyhow::Error> {
        if let Some(_meta) = &tx.transaction.meta {
            self.handle_deposit_event(tx, signature).await?;
        }

        Ok(())
    }

    async fn handle_deposit_event(
        &self,
        tx: &solana_transaction_status::EncodedConfirmedTransactionWithStatusMeta,
        signature: &str,
    ) -> Result<(), anyhow::Error> {
        let transaction = Transaction {
            id: signature.to_string(),
            vault_address: "unknown".to_string(),
            user_address: "unknown".to_string(),
            tx_type: TransactionType::Deposit,
            amount: "0".to_string(),
            status: TransactionStatus::Confirmed,
            block_time: BsonDateTime::now(),
            slot: tx.slot,
        };

        self.db.transactions.insert_one(transaction, None).await?;
        info!("Indexed deposit transaction: {}", signature);

        Ok(())
    }

    async fn handle_withdraw_event(
        &self,
        tx: &solana_transaction_status::EncodedConfirmedTransactionWithStatusMeta,
        signature: &str,
    ) -> Result<(), anyhow::Error> {
        let transaction = Transaction {
            id: signature.to_string(),
            vault_address: "unknown".to_string(),
            user_address: "unknown".to_string(),
            tx_type: TransactionType::Withdraw,
            amount: "0".to_string(),
            status: TransactionStatus::Confirmed,
            block_time: BsonDateTime::now(),
            slot: tx.slot,
        };

        self.db.transactions.insert_one(transaction, None).await?;
        info!("Indexed withdraw transaction: {}", signature);

        Ok(())
    }

    pub async fn update_vault_state(
        &self,
        vault_address: &str,
        state: VaultState,
    ) -> Result<(), anyhow::Error> {
        let filter = mongodb::bson::doc! { "_id": vault_address };
        let update = mongodb::bson::doc! {
            "$set": {
                "state": mongodb::bson::to_bson(&state)?,
            }
        };

        self.db.vaults.update_one(filter, update, None).await?;
        Ok(())
    }
}
