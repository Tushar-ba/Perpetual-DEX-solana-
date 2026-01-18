use solana_sdk::{
    pubkey::Pubkey,
    instruction::{Instruction, AccountMeta},
    compute_budget::ComputeBudgetInstruction,
    transaction::Transaction,
};
use spl_associated_token_account::get_associated_token_address;
use std::str::FromStr;

pub fn derive_vault_pda(program_id: &Pubkey, owner: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"vault", owner.as_ref()],
        program_id,
    )
}

pub fn get_vault_token_account(mint: &Pubkey, vault: &Pubkey) -> Pubkey {
    get_associated_token_address(vault, mint)
}

pub fn get_user_token_account(mint: &Pubkey, user: &Pubkey) -> Pubkey {
    get_associated_token_address(user, mint)
}

pub fn parse_pubkey(s: &str) -> Result<Pubkey, anyhow::Error> {
    Pubkey::from_str(s)
        .map_err(|e| anyhow::anyhow!("Invalid pubkey: {}", e))
}

pub fn parse_u64(s: &str) -> Result<u64, anyhow::Error> {
    s.parse::<u64>()
        .map_err(|e| anyhow::anyhow!("Invalid u64: {}", e))
}

pub fn add_compute_budget_instruction(transaction: &mut Transaction) {
    let compute_budget_ix = ComputeBudgetInstruction::set_compute_unit_limit(200_000);
    // Convert Instruction to CompiledInstruction
    let compiled = solana_sdk::instruction::CompiledInstruction {
        program_id_index: 0, // Will be set properly when transaction is finalized
        accounts: vec![],
        data: compute_budget_ix.data,
    };
    // Note: This is simplified - in practice, you'd add the instruction before signing
    // For now, we'll add it to the message's account_keys and instructions
    transaction.message.account_keys.push(compute_budget_ix.program_id);
    transaction.message.instructions.insert(0, compiled);
}

pub fn serialize_transaction(transaction: &Transaction) -> Result<String, anyhow::Error> {
    use bincode::serialize;
    let bytes = serialize(transaction)
        .map_err(|e| anyhow::anyhow!("Failed to serialize transaction: {}", e))?;
    Ok(base64::encode(bytes))
}
