use actix_web::{web, HttpResponse, Result as ActixResult};
use solana_sdk::{
    pubkey::Pubkey,
    instruction::{Instruction, AccountMeta},
    transaction::Transaction,
};
use crate::models::{DepositRequest, WithdrawRequest, TransactionResponse};
use crate::utils::{
    derive_vault_pda, get_vault_token_account, get_user_token_account,
    parse_pubkey, parse_u64, add_compute_budget_instruction, serialize_transaction,
};
use crate::config::Config;
use std::str::FromStr;

const TOKEN_PROGRAM_ID_STR: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";

pub async fn build_deposit_transaction(
    req: web::Json<DepositRequest>,
    config: web::Data<Config>,
) -> ActixResult<HttpResponse> {
    let user = parse_pubkey(&req.user)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid user pubkey: {}", e)))?;
    let mint = parse_pubkey(&req.mint)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid mint pubkey: {}", e)))?;
    let amount = parse_u64(&req.amount)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid amount: {}", e)))?;

    let program_id = Pubkey::from_str(&config.program_id)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid program ID: {}", e)))?;

    let (vault_pda, _bump) = derive_vault_pda(&program_id, &user);
    let vault_token_account = get_vault_token_account(&mint, &vault_pda);
    let user_token_account = get_user_token_account(&mint, &user);

    let token_program_id = Pubkey::from_str(TOKEN_PROGRAM_ID_STR)
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("Invalid token program ID: {}", e)))?;

    let accounts = vec![
        AccountMeta::new(user, true),
        AccountMeta::new(vault_pda, false),
        AccountMeta::new(user_token_account, false),
        AccountMeta::new(vault_token_account, false),
        AccountMeta::new_readonly(token_program_id, false),
    ];

    let mut instruction_data = vec![0x33, 0xe6, 0x8c, 0x53, 0x2c, 0x1f, 0x5e, 0x9c];
    instruction_data.extend_from_slice(&amount.to_le_bytes());

    let instruction = Instruction {
        program_id,
        accounts,
        data: instruction_data,
    };

    let mut transaction = Transaction::new_with_payer(
        &[instruction],
        Some(&user),
    );

    add_compute_budget_instruction(&mut transaction);

    let serialized = serialize_transaction(&transaction)
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("Serialization error: {}", e)))?;

    Ok(HttpResponse::Ok().json(TransactionResponse {
        transaction: serialized,
    }))
}

pub async fn build_withdraw_transaction(
    req: web::Json<WithdrawRequest>,
    config: web::Data<Config>,
) -> ActixResult<HttpResponse> {
    let user = parse_pubkey(&req.user)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid user pubkey: {}", e)))?;
    let amount = parse_u64(&req.amount)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid amount: {}", e)))?;

    let program_id = Pubkey::from_str(&config.program_id)
        .map_err(|e| actix_web::error::ErrorBadRequest(format!("Invalid program ID: {}", e)))?;

    let (vault_pda, _bump) = derive_vault_pda(&program_id, &user);

    let mint = Pubkey::from_str("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v")
        .map_err(|_e| actix_web::error::ErrorInternalServerError("Could not determine mint"))?;

    let vault_token_account = get_vault_token_account(&mint, &vault_pda);
    let user_token_account = get_user_token_account(&mint, &user);

    let token_program_id = Pubkey::from_str(TOKEN_PROGRAM_ID_STR)
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("Invalid token program ID: {}", e)))?;

    let accounts = vec![
        AccountMeta::new(user, true),
        AccountMeta::new(vault_pda, false),
        AccountMeta::new(user_token_account, false),
        AccountMeta::new(vault_token_account, false),
        AccountMeta::new_readonly(token_program_id, false),
    ];

    let mut instruction_data = vec![0x2a, 0xbf, 0x38, 0x6a, 0x4b, 0x81, 0x3f, 0xa4];
    instruction_data.extend_from_slice(&amount.to_le_bytes());

    let instruction = Instruction {
        program_id,
        accounts,
        data: instruction_data,
    };

    let mut transaction = Transaction::new_with_payer(
        &[instruction],
        Some(&user),
    );

    add_compute_budget_instruction(&mut transaction);

    let serialized = serialize_transaction(&transaction)
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("Serialization error: {}", e)))?;

    Ok(HttpResponse::Ok().json(TransactionResponse {
        transaction: serialized,
    }))
}
