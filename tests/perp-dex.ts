import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { PerpDex } from "../target/types/perp_dex";
import {
  PublicKey,
  SystemProgram,
  Keypair
} from "@solana/web3.js";
import {
  createMint,
  getOrCreateAssociatedTokenAccount,
  getAssociatedTokenAddressSync,
  mintTo,
  TOKEN_PROGRAM_ID,
} from "@solana/spl-token";
import { ASSOCIATED_PROGRAM_ID } from "@coral-xyz/anchor/dist/cjs/utils/token";

describe("perp-dex", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.perpDex as Program<PerpDex>;
  const user = provider.wallet as anchor.Wallet;

  const [vaultPDA, bump] = PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), user.publicKey.toBuffer()],
    program.programId
  )

  let usdtMint: PublicKey;
  let userTokenAccount: PublicKey;
  let vaultTokenAccount: PublicKey;

  before(async () => {
    const usdtMintKeypair = Keypair.generate();
    usdtMint = await createMint(
      provider.connection,
      provider.wallet.payer,
      user.publicKey,
      null,
      6,
      usdtMintKeypair
    );

    const userTokenAccountData = await getOrCreateAssociatedTokenAccount(
      provider.connection,
      provider.wallet.payer,
      usdtMint,
      user.publicKey
    );
    userTokenAccount = userTokenAccountData.address;

    vaultTokenAccount = getAssociatedTokenAddressSync(usdtMint, vaultPDA, true);
  });

  it("Initializes vault", async () => {
    const tx = await program.methods.initializeVault().accounts({
      authority: user.publicKey,
      // @ts-ignore
      vault: vaultPDA,
      usdtMint: usdtMint,
      vaultTokenAccount: vaultTokenAccount,
      systemProgram: SystemProgram.programId,
      tokenProgram: TOKEN_PROGRAM_ID,
      associatedTokenProgram: ASSOCIATED_PROGRAM_ID,
    }).rpc();
    console.log("Vault initialized, tx:", tx);
  });

  it("Deposits tokens to vault", async () => {
    const depositAmount = 1000 * 10 ** 6;
    await mintTo(
      provider.connection,
      provider.wallet.payer,
      usdtMint,
      userTokenAccount,
      user.publicKey,
      depositAmount
    );

    const vaultAccount = await program.account.collateralVault.fetch(vaultPDA);

    const tx = await program.methods.deposit(new anchor.BN(depositAmount)).accounts({
      authority: user.publicKey,
      // @ts-ignore
      vault: vaultPDA,
      userTokenAccount: userTokenAccount,
      vaultTokenAccount: vaultTokenAccount,
      tokenProgram: TOKEN_PROGRAM_ID,
    }).rpc();
    console.log("Deposit tx:", tx);

    const vaultAfter = await program.account.collateralVault.fetch(vaultPDA);
    console.log("Vault total balance:", vaultAfter.totalBalance.toString());
    console.log("Vault available balance:", vaultAfter.availableBalance.toString());
  });

  it("Opens a long position", async () => {
    const vaultAccountBefore = await program.account.collateralVault.fetch(vaultPDA);
    const lockedBalanceBefore = vaultAccountBefore.lockedBalance;

    const positionSeeds = [
      Buffer.from("position"),
      user.publicKey.toBuffer(),
      Buffer.from(lockedBalanceBefore.toArray("le", 8)),
    ];
    const [positionPDA] = PublicKey.findProgramAddressSync(positionSeeds, program.programId);

    const side = { long: {} };
    const sizeUsd = new anchor.BN(10000 * 10 ** 6);
    const entryPrice = new anchor.BN(50000 * 10 ** 6);
    const leverage = new anchor.BN(10);

    const tx = await program.methods
      .openPosition(side, sizeUsd, entryPrice, leverage)
      .accounts({
        authority: user.publicKey,
        // @ts-ignore
        vault: vaultPDA,
        // @ts-ignore
        position: positionPDA,
        systemProgram: SystemProgram.programId,
      })
      .rpc();
    console.log("Open position tx:", tx);

    const position = await program.account.position.fetch(positionPDA);
    console.log("Position side:", position.side);
    console.log("Position size:", position.sizeUsd.toString());
    console.log("Position entry price:", position.entryPrice.toString());
    console.log("Position collateral locked:", position.collateralLocked.toString());
  });

  it("Closes a position with profit", async () => {
    const vaultAccount = await program.account.collateralVault.fetch(vaultPDA);

    const lockedBalanceBefore = new anchor.BN(0);
    const positionSeeds = [
      Buffer.from("position"),
      user.publicKey.toBuffer(),
      Buffer.from(lockedBalanceBefore.toArray("le", 8)),
    ];
    const [positionPDA] = PublicKey.findProgramAddressSync(positionSeeds, program.programId);

    const currentPrice = new anchor.BN(55000 * 10 ** 6);

    const tx = await program.methods.closePosition(currentPrice).accounts({
      authority: user.publicKey,
      // @ts-ignore
      vault: vaultPDA,
      // @ts-ignore
      position: positionPDA,
    }).rpc();
    console.log("Close position tx:", tx);

    const vaultAfter = await program.account.collateralVault.fetch(vaultPDA);
    console.log("Vault total balance after close:", vaultAfter.totalBalance.toString());
    console.log("Vault available balance after close:", vaultAfter.availableBalance.toString());
    console.log("Vault locked balance after close:", vaultAfter.lockedBalance.toString());
  });

  it("Opens and closes a short position", async () => {
    const vaultAccountBefore = await program.account.collateralVault.fetch(vaultPDA);
    const lockedBalanceBefore = vaultAccountBefore.lockedBalance;

    const positionSeeds = [
      Buffer.from("position"),
      user.publicKey.toBuffer(),
      Buffer.from(lockedBalanceBefore.toArray("le", 8)),
    ];
    const [positionPDA] = PublicKey.findProgramAddressSync(positionSeeds, program.programId);

    const side = { short: {} };
    const sizeUsd = new anchor.BN(5000 * 10 ** 6);
    const entryPrice = new anchor.BN(50000 * 10 ** 6);
    const leverage = new anchor.BN(5);

    const openTx = await program.methods
      .openPosition(side, sizeUsd, entryPrice, leverage)
      .accounts({
        authority: user.publicKey,
        // @ts-ignore
        vault: vaultPDA,
        // @ts-ignore
        position: positionPDA,
        systemProgram: SystemProgram.programId,
      })
      .rpc();
    console.log("Open short position tx:", openTx);

    const currentPrice = new anchor.BN(45000 * 10 ** 6);

    const closeTx = await program.methods.closePosition(currentPrice).accounts({
      authority: user.publicKey,
      // @ts-ignore
      vault: vaultPDA,
      // @ts-ignore
      position: positionPDA,
    }).rpc();
    console.log("Close short position tx:", closeTx);

    const vaultAfter = await program.account.collateralVault.fetch(vaultPDA);
    console.log("Vault total balance after close:", vaultAfter.totalBalance.toString());
    console.log("Vault available balance after close:", vaultAfter.availableBalance.toString());
  });

  it("Withdraws tokens from vault", async () => {
    const vaultAccount = await program.account.collateralVault.fetch(vaultPDA);
    const withdrawAmount = new anchor.BN(500 * 10 ** 6);

    if (vaultAccount.availableBalance.lt(withdrawAmount)) {
      console.log("Insufficient balance for withdrawal test");
      return;
    }

    const tx = await program.methods.withdraw(withdrawAmount).accounts({
      authority: user.publicKey,
      // @ts-ignore
      vault: vaultPDA,
      userTokenAccount: userTokenAccount,
      vaultTokenAccount: vaultTokenAccount,
      tokenProgram: TOKEN_PROGRAM_ID,
    }).rpc();
    console.log("Withdraw tx:", tx);

    const vaultAfter = await program.account.collateralVault.fetch(vaultPDA);
    console.log("Vault total balance after withdraw:", vaultAfter.totalBalance.toString());
    console.log("Vault available balance after withdraw:", vaultAfter.availableBalance.toString());
  });
});
