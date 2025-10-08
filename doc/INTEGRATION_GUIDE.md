# Integration Guide

This guide provides step-by-step instructions for integrating the Star DAMM Fee Module into a production environment with real DAMM v2 and Streamflow programs.

## Overview

The module is currently implemented with mock interfaces for DAMM v2 and Streamflow. For production deployment, these mocks must be replaced with actual CPI calls to the respective programs.

## Production Integration Checklist

### Phase 1: Replace DAMM v2 Mock

#### 1.1 Update Dependencies

Add the DAMM v2 program dependency to `Cargo.toml`:

```toml
[dependencies]
anchor-lang = "0.30.0"
anchor-spl = "0.30.0"
# Add DAMM v2 program
damm-v2 = { git = "https://github.com/damm-finance/damm-v2-program", branch = "main" }
```

#### 1.2 Replace Mock in `damm_v2_mock.rs`

**Current Mock Implementation:**
```rust
// src/damm_v2_mock.rs
pub struct DammV2Mock;

impl DammV2Mock {
    pub fn claim_fees(
        position_pubkey: &Pubkey,
        pool_pubkey: &Pubkey,
    ) -> Result<(u64, u64)> {
        // Mock implementation
        let quote_fees = 100_000;
        let base_fees = 0;
        Ok((quote_fees, base_fees))
    }
}
```

**Production Implementation:**
```rust
// src/damm_v2_integration.rs
use anchor_lang::prelude::*;
use damm_v2::program::DammV2;
use damm_v2::cpi::accounts::ClaimFees;
use damm_v2::cpi::claim_fees;

pub struct DammV2Integration;

impl DammV2Integration {
    pub fn claim_fees<'info>(
        damm_program: &AccountInfo<'info>,
        position: &AccountInfo<'info>,
        position_owner: &AccountInfo<'info>,
        pool: &AccountInfo<'info>,
        token_vault_a: &AccountInfo<'info>,
        token_vault_b: &AccountInfo<'info>,
        position_token_account_a: &AccountInfo<'info>,
        position_token_account_b: &AccountInfo<'info>,
        token_program: &AccountInfo<'info>,
        signer_seeds: &[&[&[u8]]],
    ) -> Result<(u64, u64)> {
        let cpi_accounts = ClaimFees {
            position: position.to_account_info(),
            position_owner: position_owner.to_account_info(),
            pool: pool.to_account_info(),
            token_vault_a: token_vault_a.to_account_info(),
            token_vault_b: token_vault_b.to_account_info(),
            position_token_account_a: position_token_account_a.to_account_info(),
            position_token_account_b: position_token_account_b.to_account_info(),
            token_program: token_program.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(
            damm_program.to_account_info(),
            cpi_accounts,
            signer_seeds,
        );

        claim_fees(cpi_ctx)?;

        // Read balances to determine claimed amounts
        let balance_a = position_token_account_a.amount;
        let balance_b = position_token_account_b.amount;

        // Determine which is quote and which is base based on pool configuration
        let (quote_fees, base_fees) = determine_quote_base_fees(
            pool,
            balance_a,
            balance_b,
        )?;

        Ok((quote_fees, base_fees))
    }

    fn determine_quote_base_fees(
        pool: &AccountInfo,
        balance_a: u64,
        balance_b: u64,
    ) -> Result<(u64, u64)> {
        // Read pool state to determine token order
        let pool_data = pool.try_borrow_data()?;
        let pool_state = damm_v2::state::Pool::try_deserialize(&mut &pool_data[..])?;
        
        // If quote is token A
        if pool_state.quote_mint == pool_state.token_mint_a {
            Ok((balance_a, balance_b))
        } else {
            Ok((balance_b, balance_a))
        }
    }
}
```

#### 1.3 Update `crank_distribute.rs`

Replace the mock call:

```rust
// Before (Mock)
use crate::damm_v2_mock::DammV2Mock;
let (claimed_quote, claimed_base) = DammV2Mock::claim_fees(
    &honorary_position.position,
    &pool_key,
)?;

// After (Production)
use crate::damm_v2_integration::DammV2Integration;
let (claimed_quote, claimed_base) = DammV2Integration::claim_fees(
    &ctx.accounts.damm_program,
    &ctx.accounts.damm_position,
    &ctx.accounts.owner_pda,
    &ctx.accounts.pool,
    &ctx.accounts.fee_vault_a,
    &ctx.accounts.fee_vault_b,
    &ctx.accounts.program_quote_treasury,
    &program_base_treasury, // Add this account
    &ctx.accounts.token_program,
    signer_seeds,
)?;
```

### Phase 2: Update Streamflow Integration

#### 2.1 Add Streamflow Program Dependency

```toml
[dependencies]
streamflow = { git = "https://github.com/streamflow-finance/streamflow-program", branch = "main" }
```

#### 2.2 Validate Streamflow Accounts

The current implementation already reads Streamflow accounts correctly. Verify the account structure matches:

```rust
// src/streamflow_reader.rs - Already implemented correctly
pub struct StreamflowReader;

impl StreamflowReader {
    pub fn read_stream(account_info: &AccountInfo) -> Result<StreamflowStream> {
        let data = account_info.try_borrow_data()?;
        
        // Verify account owner is Streamflow program
        require!(
            account_info.owner == &STREAMFLOW_PROGRAM_ID,
            FeeModuleError::InvalidStreamflowData
        );
        
        // Deserialize stream data
        let mut slice = &data[8..]; // Skip discriminator
        StreamflowStream::deserialize(&mut slice)
            .map_err(|_| FeeModuleError::InvalidStreamflowData.into())
    }
}
```

### Phase 3: Initialize Honorary Position with Real DAMM v2

#### 3.1 Create Position via DAMM v2 CPI

Update `initialize_honorary_position.rs`:

```rust
// After validating configuration, create the actual DAMM v2 position
use damm_v2::cpi::accounts::InitializePosition;
use damm_v2::cpi::initialize_position;

let cpi_accounts = InitializePosition {
    position: ctx.accounts.damm_position.to_account_info(),
    position_owner: ctx.accounts.investor_fee_position_owner_pda.to_account_info(),
    pool: ctx.accounts.pool.to_account_info(),
    tick_array_lower: ctx.accounts.tick_array_lower.to_account_info(),
    tick_array_upper: ctx.accounts.tick_array_upper.to_account_info(),
    // ... other required accounts
};

let vault_key = ctx.accounts.vault.key();
let seeds = &[
    VAULT_SEED,
    vault_key.as_ref(),
    INVESTOR_FEE_POS_OWNER_SEED,
    &[owner_bump],
];
let signer_seeds = &[&seeds[..]];

let cpi_ctx = CpiContext::new_with_signer(
    ctx.accounts.damm_program.to_account_info(),
    cpi_accounts,
    signer_seeds,
);

initialize_position(
    cpi_ctx,
    tick_lower,
    tick_upper,
    0, // No initial liquidity
)?;

// Store the created position pubkey
honorary_position.position = ctx.accounts.damm_position.key();
```

### Phase 4: Update Constants

Replace mock program IDs with real ones:

```rust
// src/constants.rs
use anchor_lang::prelude::*;
use anchor_lang::solana_program::pubkey;

// Production Program IDs
pub const DAMM_V2_PROGRAM_ID: Pubkey = pubkey!("REAL_DAMM_V2_PROGRAM_ID_HERE");
pub const STREAMFLOW_PROGRAM_ID: Pubkey = pubkey!("REAL_STREAMFLOW_PROGRAM_ID_HERE");
```

### Phase 5: Add Required Accounts to Instructions

#### 5.1 Update `InitializeHonoraryPosition` Accounts

```rust
#[derive(Accounts)]
pub struct InitializeHonoraryPosition<'info> {
    // ... existing accounts ...
    
    /// CHECK: DAMM v2 position to be created
    #[account(mut)]
    pub damm_position: AccountInfo<'info>,
    
    /// CHECK: Tick array lower
    #[account(mut)]
    pub tick_array_lower: AccountInfo<'info>,
    
    /// CHECK: Tick array upper
    #[account(mut)]
    pub tick_array_upper: AccountInfo<'info>,
    
    // Add token vaults for the pool
    /// CHECK: Pool token vault A
    #[account(mut)]
    pub pool_token_vault_a: AccountInfo<'info>,
    
    /// CHECK: Pool token vault B
    #[account(mut)]
    pub pool_token_vault_b: AccountInfo<'info>,
}
```

#### 5.2 Update `CrankDistribute` Accounts

```rust
#[derive(Accounts)]
pub struct CrankDistribute<'info> {
    // ... existing accounts ...
    
    /// Base token treasury (for validation only - should remain empty)
    #[account(
        init_if_needed,
        payer = crank_caller,
        associated_token::mint = base_mint,
        associated_token::authority = owner_pda,
    )]
    pub program_base_treasury: Account<'info, TokenAccount>,
    
    /// CHECK: Base mint for validation
    pub base_mint: AccountInfo<'info>,
}
```

## Testing Production Integration

### Unit Tests with Real Programs

Create integration tests that use real program deployments:

```typescript
// tests/integration-prod.ts
describe("Production Integration Tests", () => {
    const DAMM_V2_PROGRAM_ID = new PublicKey("REAL_DAMM_V2_ID");
    const STREAMFLOW_PROGRAM_ID = new PublicKey("REAL_STREAMFLOW_ID");
    
    it("Creates real DAMM v2 position", async () => {
        // Test with actual DAMM v2 program
    });
    
    it("Reads real Streamflow streams", async () => {
        // Test with actual Streamflow streams
    });
    
    it("Executes full distribution with real data", async () => {
        // End-to-end test with real programs
    });
});
```

### Devnet Deployment Steps

1. **Build verifiable binary**:
   ```bash
   anchor build --verifiable
   ```

2. **Deploy to devnet**:
   ```bash
   anchor deploy --provider.cluster devnet
   ```

3. **Verify deployment**:
   ```bash
   solana program show <PROGRAM_ID> --url devnet
   ```

4. **Test on devnet**:
   ```bash
   anchor test --skip-build --provider.cluster devnet
   ```

## Configuration Examples

### Mainnet Configuration

```typescript
// config/mainnet.ts
export const MAINNET_CONFIG = {
    dammV2ProgramId: "YourMainnetDammV2ProgramId",
    streamflowProgramId: "strmRqUCoQUgGUan5YhzUZa6KqdzwX5L6FpUxfmKg5m",
    
    // Your deployed program
    feeModuleProgramId: "YourDeployedProgramId",
    
    // Pool configuration
    pool: "YourDammV2PoolAddress",
    quoteMint: "YourQuoteTokenMint",
    baseMint: "YourBaseTokenMint",
    
    // Policy settings
    investorFeeShareBps: 8000, // 80% max to investors
    dailyCapLamports: null, // No cap
    minPayoutLamports: 1000,
    
    // Position configuration
    tickLower: -100,
    tickUpper: 100,
};
```

## Monitoring and Maintenance

### Event Monitoring

Set up event listeners for critical events:

```typescript
// monitoring/events.ts
const connection = new Connection(RPC_URL);

// Listen for distribution events
program.addEventListener("distributionEvent", (event, slot) => {
    console.log(`Distribution at slot ${slot}:`);
    console.log(`- Day index: ${event.dayIndex}`);
    console.log(`- Total claimed: ${event.totalClaimed}`);
    console.log(`- Investor share: ${event.investorShare}`);
    console.log(`- Creator share: ${event.creatorShare}`);
    
    // Send to monitoring service
    sendToDatadog(event);
});
```

### Health Checks

Implement automated health checks:

```typescript
async function checkSystemHealth() {
    // Check if system is paused
    const policy = await program.account.policyAccount.fetch(policyPda);
    if (policy.paused) {
        alert("System is paused!");
    }
    
    // Check last distribution time
    const progress = await program.account.progressAccount.fetch(progressPda);
    const timeSinceLastDistribution = Date.now() / 1000 - progress.lastDistributionTs;
    
    if (timeSinceLastDistribution > 86400 * 2) {
        alert("Distribution hasn't run in 48 hours!");
    }
    
    // Check treasury balance
    const treasury = await getAccount(connection, programQuoteTreasury);
    console.log(`Treasury balance: ${treasury.amount}`);
}

// Run every hour
setInterval(checkSystemHealth, 3600000);
```

## Troubleshooting

### Common Integration Issues

#### Issue 1: Account Resolution Errors

**Symptom**: "Reached maximum depth for account resolution"

**Solution**: Ensure all PDA seeds are correctly defined and the `day_index` for progress PDA is provided or derivable.

#### Issue 2: Base Fees Detected

**Symptom**: Transaction fails with "BaseFeesDetected" error

**Solution**: Verify pool configuration and tick ranges ensure quote-only fee accrual.

#### Issue 3: Streamflow Read Errors

**Symptom**: "InvalidStreamflowData" error

**Solution**: 
- Verify Streamflow program ID is correct
- Check stream account ownership
- Ensure stream data structure matches expected format

## Support and Resources

- **DAMM v2 Documentation**: https://docs.meteora.ag/developer-guide/home
- **Streamflow Documentation**: https://docs.streamflow.finance
- **Anchor Framework**: https://www.anchor-lang.com
- **Solana Cookbook**: https://solanacookbook.com