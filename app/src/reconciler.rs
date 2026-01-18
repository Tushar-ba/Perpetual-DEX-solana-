use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::{pubkey::Pubkey, commitment_config::CommitmentConfig};
use crate::config::Config;
use crate::db::Db;
use crate::models::{Vault, VaultState};
use log::{info, error, warn};
use std::str::FromStr;

pub struct Reconciler {
    rpc_client: RpcClient,
    program_id: Pubkey,
    db: Db,
}

impl Reconciler {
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

    pub async fn start(&self, interval_seconds: u64) {
        info!("Starting reconciler (interval: {}s)...", interval_seconds);
        
        loop {
            match self.reconcile().await {
                Ok(_) => {
                    info!("Reconciliation completed successfully");
                }
                Err(e) => {
                    error!("Reconciliation error: {}", e);
                }
            }
            
            tokio::time::sleep(tokio::time::Duration::from_secs(interval_seconds)).await;
        }
    }

    async fn reconcile(&self) -> Result<(), anyhow::Error> {
        let mut cursor = self.db.vaults.find(None, None).await?;
        
        while cursor.advance().await? {
            let vault: Vault = cursor.deserialize_current()?;
            let vault_pubkey = Pubkey::from_str(&vault.id)?;
            
            match self.rpc_client.get_account_data(&vault_pubkey).await {
                Ok(account_data) => {
                    match self.decode_vault_account(&account_data).await {
                        Ok(blockchain_state) => {
                            let db_state = &vault.state;
                            
                            if blockchain_state.total_balance != db_state.total_balance
                                || blockchain_state.locked_balance != db_state.locked_balance
                                || blockchain_state.available_balance != db_state.available_balance
                            {
                                warn!(
                                    "Mismatch detected for vault {}:\n  DB: total={}, locked={}, available={}\n  Chain: total={}, locked={}, available={}",
                                    vault.id,
                                    db_state.total_balance,
                                    db_state.locked_balance,
                                    db_state.available_balance,
                                    blockchain_state.total_balance,
                                    blockchain_state.locked_balance,
                                    blockchain_state.available_balance,
                                );
                                
                                self.update_vault_state(&vault.id, blockchain_state).await?;
                                info!("Updated vault {} state from blockchain", vault.id);
                            }
                        }
                        Err(e) => {
                            warn!("Failed to decode vault account {}: {}", vault.id, e);
                        }
                    }
                }
                Err(e) => {
                    warn!("Failed to fetch vault account {}: {}", vault.id, e);
                }
            }
        }

        Ok(())
    }

    async fn decode_vault_account(&self, data: &[u8]) -> Result<VaultState, anyhow::Error> {
        if data.len() < 8 {
            return Err(anyhow::anyhow!("Account data too short"));
        }

        let account_data = &data[8..];

        if account_data.len() < 89 {
            return Err(anyhow::anyhow!("Account data incomplete"));
        }

        let total_balance = u64::from_le_bytes([
            account_data[64], account_data[65], account_data[66], account_data[67],
            account_data[68], account_data[69], account_data[70], account_data[71],
        ]);

        let locked_balance = u64::from_le_bytes([
            account_data[72], account_data[73], account_data[74], account_data[75],
            account_data[76], account_data[77], account_data[78], account_data[79],
        ]);

        let available_balance = u64::from_le_bytes([
            account_data[80], account_data[81], account_data[82], account_data[83],
            account_data[84], account_data[85], account_data[86], account_data[87],
        ]);

        let slot = self.rpc_client.get_slot().await?;

        Ok(VaultState {
            total_balance: total_balance.to_string(),
            locked_balance: locked_balance.to_string(),
            available_balance: available_balance.to_string(),
            last_updated_slot: slot,
        })
    }

    async fn update_vault_state(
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
