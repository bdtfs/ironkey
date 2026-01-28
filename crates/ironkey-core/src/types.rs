//! Common types used across the library

use serde::{Deserialize, Serialize};
use std::fmt;

/// Represents an amount of cryptocurrency in its smallest unit
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Amount {
    /// Value in smallest unit (wei, lamports, satoshi, etc.)
    pub value: u128,
    /// Number of decimal places
    pub decimals: u8,
}

impl Amount {
    pub fn new(value: u128, decimals: u8) -> Self {
        Self { value, decimals }
    }

    /// Create from raw value with specified decimals
    pub fn from_raw(value: u128, decimals: u8) -> Self {
        Self { value, decimals }
    }

    pub fn zero() -> Self {
        Self {
            value: 0,
            decimals: 0,
        }
    }

    /// Get the raw value in smallest units
    pub fn raw(&self) -> u128 {
        self.value
    }

    /// Create from a human-readable amount (e.g., "1.5" ETH)
    pub fn from_human(amount: &str, decimals: u8) -> Option<Self> {
        let parts: Vec<&str> = amount.split('.').collect();
        if parts.len() > 2 {
            return None;
        }

        let whole: u128 = parts[0].parse().ok()?;
        let frac_str = parts.get(1).unwrap_or(&"0");
        let frac_len = frac_str.len();

        if frac_len > decimals as usize {
            return None;
        }

        let frac: u128 = frac_str.parse().ok()?;
        let multiplier = 10u128.pow(decimals as u32);
        let frac_multiplier = 10u128.pow((decimals as usize - frac_len) as u32);

        let value = whole
            .checked_mul(multiplier)?
            .checked_add(frac.checked_mul(frac_multiplier)?)?;

        Some(Self { value, decimals })
    }

    /// Convert to human-readable format using the stored decimals
    pub fn to_human_default(&self) -> String {
        self.to_human(self.decimals)
    }

    /// Convert to human-readable format with specified decimals
    pub fn to_human(&self, decimals: u8) -> String {
        if decimals == 0 {
            return self.value.to_string();
        }

        let divisor = 10u128.pow(decimals as u32);
        let whole = self.value / divisor;
        let frac = self.value % divisor;

        if frac == 0 {
            whole.to_string()
        } else {
            let frac_str = format!("{:0>width$}", frac, width = decimals as usize);
            let trimmed = frac_str.trim_end_matches('0');
            format!("{}.{}", whole, trimmed)
        }
    }

    pub fn checked_add(&self, other: &Self) -> Option<Self> {
        if self.decimals != other.decimals {
            return None;
        }
        Some(Self {
            value: self.value.checked_add(other.value)?,
            decimals: self.decimals,
        })
    }

    pub fn checked_sub(&self, other: &Self) -> Option<Self> {
        if self.decimals != other.decimals {
            return None;
        }
        Some(Self {
            value: self.value.checked_sub(other.value)?,
            decimals: self.decimals,
        })
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_human_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_amount_from_human() {
        let amt = Amount::from_human("1.5", 18).unwrap();
        assert_eq!(amt.value, 1_500_000_000_000_000_000u128);
        assert_eq!(amt.decimals, 18);
    }

    #[test]
    fn test_amount_to_human() {
        let amt = Amount::new(1_500_000_000_000_000_000u128, 18);
        assert_eq!(amt.to_human(18), "1.5");
    }

    #[test]
    fn test_amount_zero() {
        let amt = Amount::zero();
        assert_eq!(amt.raw(), 0);
    }

    #[test]
    fn test_amount_arithmetic() {
        let a = Amount::new(100, 8);
        let b = Amount::new(50, 8);

        let sum = a.checked_add(&b).unwrap();
        assert_eq!(sum.value, 150);

        let diff = a.checked_sub(&b).unwrap();
        assert_eq!(diff.value, 50);
    }
}
