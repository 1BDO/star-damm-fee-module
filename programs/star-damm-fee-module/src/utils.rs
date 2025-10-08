// Small helpers used by the fee module. Keep minimal so build succeeds.

use anchor_lang::prelude::*;
use crate::error::FeeModuleError;

/// Safe checked addition for u64 returning Anchor Result with our error type.
pub fn checked_add_u64(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or(FeeModuleError::MathOverflow.into())
}

/// Safe checked subtraction for u64.
pub fn checked_sub_u64(a: u64, b: u64) -> Result<u64> {
    a.checked_sub(b).ok_or(FeeModuleError::MathOverflow.into())
}

