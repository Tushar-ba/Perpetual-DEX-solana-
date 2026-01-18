use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Token, TokenAccount, Transfer, Mint},
};

declare_id!("8kCBqVDdXSAAVfxhx2ZsCKHCzgLkHvY5GkyeqUMh8pkT");

#[program]
pub mod perp_dex {
    use super::*;

    pub fn initialize_vault(ctx: Context<InitializeVault>) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        vault.owner = ctx.accounts.authority.key();
        vault.token_account = ctx.accounts.vault_token_account.key();
        vault.bump = ctx.bumps.vault;
        msg!("Vault Initialized");
        Ok(())
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        require!(amount > 0, ErrorCode::InvalidAmount);

        let cpi_accounts = Transfer {
            from: ctx.accounts.user_token_account.to_account_info(),
            to: ctx.accounts.vault_token_account.to_account_info(),
            authority: ctx.accounts.authority.to_account_info(),
        };
        let cpi_ctx = CpiContext::new(ctx.accounts.token_program.to_account_info(), cpi_accounts);
        anchor_spl::token::transfer(cpi_ctx, amount)?;

        let vault = &mut ctx.accounts.vault;
        vault.total_balance = vault.total_balance.checked_add(amount).unwrap();
        vault.available_balance = vault.available_balance.checked_add(amount).unwrap();
        
        emit!(DepositEvent {
            vault: vault.key(),
            user: ctx.accounts.authority.key(),
            amount,
            new_balance: vault.total_balance,
        });
        
        Ok(())
    }

    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        require!(ctx.accounts.vault.available_balance >= amount, ErrorCode::InsufficientAvailableBalance);

        let seeds = &[
            b"vault",
            ctx.accounts.vault.owner.as_ref(),
            &[ctx.accounts.vault.bump],
        ];
        let signer = &[&seeds[..]];

        let cpi_accounts = Transfer {
            from: ctx.accounts.vault_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.vault.to_account_info(),
        };
        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(), 
            cpi_accounts, 
            signer
        );
        anchor_spl::token::transfer(cpi_ctx, amount)?;

        let vault = &mut ctx.accounts.vault;
        vault.total_balance = vault.total_balance.checked_sub(amount).unwrap();
        vault.available_balance = vault.available_balance.checked_sub(amount).unwrap();

        emit!(WithdrawEvent {
            vault: vault.key(),
            user: ctx.accounts.authority.key(),
            amount,
            new_balance: vault.total_balance,
        });

        Ok(())
    }

    pub fn open_position(
        ctx: Context<OpenPosition>, 
        side: PositionSide, 
        size_usd: u64,
        entry_price: u64,
        leverage: u64
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let position = &mut ctx.accounts.position;

        let required_margin = size_usd.checked_div(leverage).ok_or(ErrorCode::MathError)?;

        require!(vault.available_balance >= required_margin, ErrorCode::InsufficientAvailableBalance);
        
        vault.available_balance = vault.available_balance.checked_sub(required_margin).unwrap();
        vault.locked_balance = vault.locked_balance.checked_add(required_margin).unwrap();

        position.owner = ctx.accounts.authority.key();
        position.side = side;
        position.size_usd = size_usd;
        position.entry_price = entry_price;
        position.collateral_locked = required_margin;
        position.is_open = true;

        emit!(PositionOpenedEvent {
            position: position.key(),
            vault: vault.key(),
            user: ctx.accounts.authority.key(),
            side,
            size_usd,
            entry_price,
            collateral_locked: required_margin,
        });

        msg!("Position Opened: {} Size at ${}", size_usd, entry_price);
        Ok(())
    }

    pub fn close_position(ctx: Context<ClosePosition>, current_price: u64) -> Result<()> {
        let position = &mut ctx.accounts.position;
        let vault = &mut ctx.accounts.vault;

        require!(position.is_open, ErrorCode::PositionClosed);

        let entry_price = position.entry_price as i128;
        let current_price = current_price as i128;
        let size = position.size_usd as i128;

        let price_diff = match position.side {
            PositionSide::Long => current_price.checked_sub(entry_price).unwrap(),
            PositionSide::Short => entry_price.checked_sub(current_price).unwrap(),
        };

        let pnl = price_diff.checked_mul(size).unwrap().checked_div(entry_price).unwrap();

        msg!("PnL Calculated: {}", pnl);

        let locked_amount = position.collateral_locked;

        vault.locked_balance = vault.locked_balance.checked_sub(locked_amount).unwrap();
        
        let final_return_amount = (locked_amount as i128).checked_add(pnl).unwrap();

        let safe_return_amount = if final_return_amount < 0 {
            0
        } else {
            final_return_amount as u64
        };

        vault.available_balance = vault.available_balance.checked_add(safe_return_amount).unwrap();
        
        if pnl > 0 {
            vault.total_balance = vault.total_balance.checked_add(pnl as u64).unwrap();
        } else {
            let loss = pnl.abs() as u64;
            vault.total_balance = vault.total_balance.checked_sub(loss).unwrap();
        }

        position.is_open = false;
        position.size_usd = 0;
        position.collateral_locked = 0;

        emit!(PositionClosedEvent {
            position: position.key(),
            vault: vault.key(),
            user: ctx.accounts.authority.key(),
            pnl: pnl as i64,
            returned_amount: safe_return_amount,
        });

        msg!("Position Closed. Returned to vault: {}", safe_return_amount);
        Ok(())
    }
}

#[account]
#[derive(InitSpace)]
pub struct CollateralVault {
    pub owner: Pubkey,
    pub token_account: Pubkey,
    pub total_balance: u64,
    pub locked_balance: u64,
    pub available_balance: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Position {
    pub owner: Pubkey,
    pub side: PositionSide,
    pub size_usd: u64,
    pub entry_price: u64,
    pub collateral_locked: u64,
    pub is_open: bool,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, InitSpace)]
pub enum PositionSide {
    Long,
    Short,
}

#[derive(Accounts)]
pub struct InitializeVault<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = authority,
        space = 8 + CollateralVault::INIT_SPACE,
        seeds = [b"vault", authority.key().as_ref()],
        bump
    )]
    pub vault: Account<'info, CollateralVault>,
    pub usdt_mint: Account<'info, Mint>,
    #[account(
        init,
        payer = authority,
        associated_token::mint = usdt_mint,
        associated_token::authority = vault,
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(mut, seeds = [b"vault", authority.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, CollateralVault>,
    #[account(mut)]
    pub user_token_account: Account<'info, TokenAccount>,
    #[account(mut, constraint = vault_token_account.key() == vault.token_account)]
    pub vault_token_account: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(mut, seeds = [b"vault", authority.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, CollateralVault>,
    #[account(mut)]
    pub user_token_account: Account<'info, TokenAccount>,
    #[account(mut, constraint = vault_token_account.key() == vault.token_account)]
    pub vault_token_account: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct OpenPosition<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(mut, seeds = [b"vault", authority.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, CollateralVault>,
    #[account(
        init,
        payer = authority,
        space = 8 + Position::INIT_SPACE,
        seeds = [b"position", authority.key().as_ref(), vault.locked_balance.to_le_bytes().as_ref()],
        bump
    )]
    pub position: Account<'info, Position>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ClosePosition<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(mut, constraint = vault.owner == authority.key())]
    pub vault: Account<'info, CollateralVault>,
    #[account(
        mut, 
        constraint = position.owner == authority.key(),
        close = authority 
    )]
    pub position: Account<'info, Position>,
}

#[error_code]
pub enum ErrorCode {
    #[msg("Invalid Amount")]
    InvalidAmount,
    #[msg("Insufficient Available Balance")]
    InsufficientAvailableBalance,
    #[msg("Math Error")]
    MathError,
    #[msg("Position Already Closed")]
    PositionClosed,
}

#[event]
pub struct DepositEvent {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
}

#[event]
pub struct WithdrawEvent {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
}

#[event]
pub struct PositionOpenedEvent {
    pub position: Pubkey,
    pub vault: Pubkey,
    pub user: Pubkey,
    pub side: PositionSide,
    pub size_usd: u64,
    pub entry_price: u64,
    pub collateral_locked: u64,
}

#[event]
pub struct PositionClosedEvent {
    pub position: Pubkey,
    pub vault: Pubkey,
    pub user: Pubkey,
    pub pnl: i64,
    pub returned_amount: u64,
}