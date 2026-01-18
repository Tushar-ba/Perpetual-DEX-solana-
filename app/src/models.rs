use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vault {
    #[serde(rename = "_id")]
    pub id: String, // Vault PDA Address
    pub owner: String, // User Wallet Public Key
    pub token_account: String, // Associated Token Account Address
    pub authority_address: Option<String>, // Trading Engine PDA Address (optional for now)
    pub state: VaultState,
    pub created_at: bson::DateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultState {
    pub total_balance: String, // u64 as string
    pub locked_balance: String, // u64 as string
    pub available_balance: String, // u64 as string
    pub last_updated_slot: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    #[serde(rename = "_id")]
    pub id: String, // Transaction Signature
    pub vault_address: String, // Reference to Vault
    pub user_address: String, // Owner
    #[serde(rename = "type")]
    pub tx_type: TransactionType,
    pub amount: String, // u64 as string
    pub status: TransactionStatus,
    pub block_time: bson::DateTime,
    pub slot: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TransactionType {
    Deposit,
    Withdraw,
    Lock,
    Unlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TransactionStatus {
    Confirmed,
    Failed,
}

// API Request/Response types
#[derive(Debug, Deserialize)]
pub struct DepositRequest {
    pub user: String, // Pubkey as string
    pub amount: String, // u64 as string
    pub mint: String, // Pubkey as string
}

#[derive(Debug, Deserialize)]
pub struct WithdrawRequest {
    pub user: String, // Pubkey as string
    pub amount: String, // u64 as string
}

#[derive(Debug, Serialize)]
pub struct TransactionResponse {
    pub transaction: String, // Base64 serialized Transaction
}
