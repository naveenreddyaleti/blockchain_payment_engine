use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Represents the type of a transaction.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TransactionType {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

/// Represents a raw transaction record as read from the input CSV.
#[derive(Debug, Deserialize)]
pub struct TransactionRecord {
    #[serde(rename = "type")]
    pub tx_type: TransactionType,
    #[serde(rename = "client")]
    pub client: u16,
    #[serde(rename = "tx")]
    pub tx: u32,
    pub amount: Option<Decimal>,
}

/// Represents the state of a client's account.
#[derive(Debug)]
pub struct Account {
    pub client_id: u16,
    pub available: Decimal,
    pub held: Decimal,
    pub locked: bool,
}

impl Account {
    /// Creates a new account for a client with zero balances.
    pub fn new(client_id: u16) -> Self {
        Self {
            client_id,
            available: Decimal::new(0, 4),
            held: Decimal::new(0, 4),
            locked: false,
        }
    }

    /// Calculates the total funds (available + held).
    pub fn total(&self) -> Decimal {
        self.available + self.held
    }
}

/// Represents a transaction stored in the engine's history.
#[derive(Debug, PartialEq, Eq)]
pub struct StoredTransaction {
    pub client_id: u16,
    pub amount: Decimal,
    pub state: TransactionState,
}

/// Represents the lifecycle state of a transaction that can be disputed.
#[derive(Debug, PartialEq, Eq)]
pub enum TransactionState {
    Completed,
    Disputed,
    Resolved,
    ChargedBack,
}

/// Represents the final account state for CSV output.
#[derive(Debug, Serialize)]
pub struct OutputAccount {
    pub client: u16,
    pub available: Decimal,
    pub held: Decimal,
    pub total: Decimal,
    pub locked: bool,
}

/// Converts an internal `Account` to a serializable `OutputAccount`.
impl From<&Account> for OutputAccount {
    fn from(account: &Account) -> Self {
        Self {
            client: account.client_id,
            // Ensure output precision matches specification
            available: account.available.round_dp(4),
            held: account.held.round_dp(4),
            total: account.total().round_dp(4),
            locked: account.locked,
        }
    }
}
