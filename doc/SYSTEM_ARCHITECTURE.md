# System Architecture

## Overview

The Star DAMM Fee Module is a Solana program built with the Anchor framework that manages quote-only fee distribution from DAMM v2 LP positions to investors based on their locked token balances from Streamflow vesting schedules.

## High-Level Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Star DAMM Fee Module                     │
│                                                             │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐       │
│  │ Initialize   │  │  Crank       │  │   Policy     │       │
│  │ Position     │  │  Distribute  │  │  Management  │       │
│  └──────────────┘  └──────────────┘  └──────────────┘       │
│         │                  │                  │             │
│         └──────────────────┴──────────────────┘             │
│                            │                                │
└────────────────────────────┼────────────────────────────────┘
                             │
        ┌────────────────────┼────────────────────┐
        │                    │                    │
        ▼                    ▼                    ▼
┌───────────────┐   ┌───────────────┐   ┌───────────────┐
│   DAMM v2     │   │  Streamflow   │   │   SPL Token   │
│   Program     │   │   Program     │   │   Program     │
└───────────────┘   └───────────────┘   └───────────────┘
```

## Component Breakdown

### 1. State Accounts

#### HonoraryPositionAccount

```rust
pub struct HonoraryPositionAccount {
    pub pool: Pubkey,              // DAMM v2 pool
    pub position: Pubkey,          // DAMM v2 position
    pub owner_pda: Pubkey,         // Program-owned PDA
    pub quote_mint: Pubkey,        // Quote token mint
    pub base_mint: Pubkey,         // Base token mint  
    pub accrues_quote_only: bool,  // Validation flag
    pub bump: u8,                  // PDA bump
}
```

**Size**: 162 bytes  
**Rent**: ~0.0014 SOL  
**PDA Seeds**: `["honorary_pos", pool, position_index]`

#### PolicyAccount

```rust
pub struct PolicyAccount {
    pub creator: Pubkey,                    // Creator wallet
    pub creator_quote_ata: Pubkey,          // Creator ATA
    pub investor_fee_share_bps: u16,        // Max investor %
    pub daily_cap_lamports: Option<u64>,    // Optional cap
    pub min_payout_lamports: u64,           // Dust threshold
    pub last_honorary_position: Pubkey,     // Latest position
    pub bump: u8,
    pub paused: bool,                       // Emergency pause
}
```

**Size**: 117 bytes  
**Rent**: ~0.001 SOL  
**PDA Seeds**: `["policy", vault]`

#### ProgressAccount

```rust
pub struct ProgressAccount {
    pub last_distribution_ts: i64,          // Last run time
    pub day_index: u32,                     // Daily counter
    pub cumulative_distributed: u64,        // Daily total
    pub carry_over: u64,                    // Dust carryover
    pub pagination_cursor: Vec<u8>,         // Page state
    pub investors_processed: Vec<Pubkey>,   // Processed list
    pub investors_count: u8,
    pub current_page_hash: [u8; 32],        // Page validation
    pub page_number: u16,
    pub total_pages: u16,
    pub is_last_page: bool,
    pub bump: u8,
}
```

**Size**: ~1700 bytes (supports up to 50 investors per page)  
**Rent**: ~0.013 SOL  
**PDA Seeds**: `["progress", vault, day_index]`

### 2. PDA Architecture

```
Program Owned PDAs:

┌─────────────────────────────────────────┐
│ InvestorFeePositionOwnerPda             │
│ Seeds: ["vault", vault, "investor_..."] │
│ Purpose: Owns honorary position         │
│ Signs: Fee claims, distributions        │
└─────────────────────────────────────────┘
            │
            ├─── Owns ───┐
            │            │
            ▼            ▼
┌───────────────────┐  ┌──────────────────┐
│ DAMM v2 Position  │  │ Quote Treasury   │
│ (External)        │  │ ATA              │
└───────────────────┘  └──────────────────┘

┌─────────────────────────────────────────┐
│ PolicyAccount                           │
│ Seeds: ["policy", vault]                │
│ Purpose: Store distribution rules       │
└─────────────────────────────────────────┘

┌─────────────────────────────────────────┐
│ ProgressAccount                         │
│ Seeds: ["progress", vault, day_index]   │
│ Purpose: Track daily distribution state │
│ Lifecycle: New PDA each day             │
└─────────────────────────────────────────┘
```

### 3. Instruction Flow

#### Initialize Honorary Position

```
User → InitializeHonoraryPosition
  │
  ├─→ Validate tick configuration
  │
  ├─→ Derive PDAs:
  │   ├─ InvestorFeePositionOwnerPda
  │   ├─ HonoraryPositionAccount
  │   ├─ PolicyAccount
  │   └─ ProgramQuoteTreasury (ATA)
  │
  ├─→ Create accounts (init_if_needed)
  │
  ├─→ [Production] CPI to DAMM v2:
  │   └─ create_position(tick_lower, tick_upper, 0)
  │
  └─→ Emit PositionInitializedEvent
```

#### Crank Distribution

```
Any Caller → CrankDistribute(y0, is_last_page, investors)
  │
  ├─→ Validate 24h window
  │   └─ Check: now >= last_distribution_ts + 86400
  │
  ├─→ Validate pagination
  │   └─ Hash investor list, check against progress
  │
  ├─→ Claim fees from DAMM v2 position
  │   ├─ [Mock] Return simulated quote fees
  │   └─ [Prod] CPI: claim_fees() → (quote, base)
  │
  ├─→ Enforce quote-only
  │   └─ require!(base_fees == 0)
  │
  ├─→ Calculate distribution:
  │   ├─ Read locked amounts from Streamflow
  │   ├─ f_locked = locked_total / Y0
  │   ├─ eligible_share = min(fee_share_bps, f_locked * 10000)
  │   ├─ investor_fee = claimed * eligible_share / 10000
  │   └─ creator_share = claimed - investor_fee
  │
  ├─→ Distribute to investors:
  │   ├─ For each investor:
  │   │   ├─ weight = locked_i / locked_total
  │   │   ├─ payout = investor_fee * weight
  │   │   ├─ if payout >= min_payout:
  │   │   │   └─ Transfer quote tokens
  │   │   └─ Mark as processed
  │   └─ Apply daily cap constraints
  │
  ├─→ If last page:
  │   └─→ Transfer creator_share to creator ATA
  │
  ├─→ Update progress account
  │   ├─ Increment cumulative_distributed
  │   └─ If last_page: reset for next day
  │
  └─→ Emit DistributionEvent
```

### 4. Data Flow

```
Distribution Flow:

DAMM v2 Pool
    │
    │ (Fee Accrual)
    ▼
Honorary Position
    │
    │ (Claim)
    ▼
Program Quote Treasury (PDA-owned ATA)
    │
    ├──────────────────────┬──────────────────────┐
    │                      │                      │
    │ (Pro-rata based      │ (Remainder after     │
    │  on locked tokens)   │  all pages)          │
    ▼                      ▼                      ▼
Investor 1 ATA      Investor N ATA        Creator ATA
```

### 5. Security Architecture

#### Access Control Matrix

| Action | Creator Only | Permissionless | Checks |
|--------|--------------|----------------|--------|
| Initialize Position | ✅ | ❌ | - |
| Update Policy | ✅ | ❌ | Signer must be policy.creator |
| Set Pause State | ✅ | ❌ | Signer must be policy.creator |
| Crank Distribute | ❌ | ✅ | 24h window, not paused |

#### Validation Layers

```
Request
  │
  ├─→ Layer 1: Account Validation
  │   ├─ PDA derivation matches
  │   ├─ Account ownership correct
  │   └─ Token mints match expected
  │
  ├─→ Layer 2: State Validation
  │   ├─ System not paused
  │   ├─ Time window elapsed
  │   └─ Pagination consistency
  │
  ├─→ Layer 3: Business Logic Validation
  │   ├─ Quote-only enforcement
  │   ├─ Dust threshold checks
  │   └─ Daily cap enforcement
  │
  └─→ Layer 4: Math Safety
      ├─ Overflow protection
      ├─ Division by zero checks
      └─ Precision handling
```

### 6. State Machine

```
Honorary Position Lifecycle:

[UNINITIALIZED]
      │
      │ initialize_honorary_position()
      ▼
[INITIALIZED]
      │
      │ First crank_distribute()
      ▼
[ACTIVE]
      │
      ├──→ (Daily) crank_distribute()
      │         │
      │         ├─→ Claim fees
      │         ├─→ Distribute
      │         └─→ Reset for next day
      │
      └──→ set_pause_state(true)
            │
            ▼
      [PAUSED]
            │
            │ set_pause_state(false)
            └──→ [ACTIVE]
```

### 7. Performance Characteristics

#### Compute Units

| Instruction | Estimated CU | Max Accounts |
|-------------|--------------|--------------|
| Initialize Position | ~50,000 | 15 |
| Crank Distribute (per page) | ~150,000 | 32 + (2 × investors) |
| Update Policy | ~10,000 | 3 |
| Set Pause State | ~8,000 | 3 |

#### Pagination Strategy

```
For 150 investors:

Page 1: Investors 0-49   (50 investors)
Page 2: Investors 50-99  (50 investors)
Page 3: Investors 100-149 (50 investors)

Each page can be called independently within same day.
Progress PDA tracks processed investors to prevent double-payment.
```

### 8. Error Handling Strategy

```
Error Recovery Flow:

Transaction Failure
      │
      ├─→ Check error code
      │   ├─ SystemPaused → Wait for unpause
      │   ├─ DistributionWindowNotElapsed → Wait
      │   ├─ BaseFeesDetected → Fix pool config
      │   ├─ InvalidPagination → Retry with correct data
      │   └─ MathOverflow → Investigate amounts
      │
      └─→ Retry with exponential backoff
          └─ Idempotent: safe to retry same page
```

### 9. Monitoring Architecture

```
Event Stream:

Program Events
      │
      ├─→ PositionInitializedEvent
      ├─→ DistributionEvent
      ├─→ PolicyUpdatedEvent
      └─→ (Errors logged via msg!())
            │
            ▼
      Event Listener
            │
            ├─→ Metrics Dashboard
            ├─→ Alerting System
            └─→ Audit Log
```

## Scalability Considerations

### Horizontal Scaling

- Multiple vaults can operate independently
- Each vault has its own PDA space
- No shared global state

### Vertical Scaling

- Pagination supports unlimited investors
- Progress PDA resets daily (bounded growth)
- Efficient account lookups via deterministic PDAs

## Future Enhancements

1. **Multi-Pool Support**: Allow one vault to manage multiple honorary positions
2. **Dynamic Fee Share**: Adjust investor share based on additional metrics
3. **Batch Claiming**: Claim from multiple positions in one transaction
4. **Automated Crank**: Clockwork/cron integration for automatic execution
5. **Analytics Dashboard**: Real-time distribution metrics and historical data

## Deployment Topology

### Development
```
Local Validator
  └─ Mock DAMM v2
  └─ Mock Streamflow
  └─ Fee Module (Under Test)
```

### Staging (Devnet)
```
Devnet
  └─ DAMM v2 Devnet Deployment
  └─ Streamflow Devnet Deployment
  └─ Fee Module (Integration Testing)
```

### Production (Mainnet)
```
Mainnet
  └─ DAMM v2 Production
  └─ Streamflow Production
  └─ Fee Module (Multi-sig controlled)
```

## Security Model

### Trust Assumptions

1. **Creator Wallet**: Trusted to not abuse policy updates
2. **DAMM v2 Program**: Trusted to correctly report fees
3. **Streamflow Program**: Trusted to accurately track vesting
4. **Crank Callers**: Untrusted (permissionless, validated)

### Attack Vectors & Mitigations

| Attack | Mitigation |
|--------|-----------|
| Double claiming same day | 24h time lock + progress tracking |
| Base fee injection | Deterministic validation, fail on base fees |
| Pagination replay | Hash-based page validation |
| Dust griefing | Minimum payout threshold |
| Account substitution | PDA derivation validation |
| Overflow attacks | Checked arithmetic everywhere |

## Conclusion

The Star DAMM Fee Module is designed as a lightweight, secure, and efficient bridge between DAMM v2 liquidity provision and Streamflow-based token vesting. Its modular architecture allows for easy integration, testing, and maintenance while maintaining strict security guarantees around quote-only fee distribution.