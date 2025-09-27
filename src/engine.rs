use crate::error::{Error, Result};
use crate::models::{
    Account, OutputAccount, StoredTransaction, TransactionRecord, TransactionState, TransactionType,
};
use csv::{ReaderBuilder, Trim};
use rust_decimal::Decimal;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;

/// The main processing engine.
/// Holds the state of all client accounts and transaction history.
pub struct Engine {
    accounts: HashMap<u16, Account>,
    transactions: HashMap<u32, StoredTransaction>,
}

impl Engine {
    /// Creates a new, empty engine.
    pub fn new() -> Self {
        Self {
            accounts: HashMap::new(),
            transactions: HashMap::new(),
        }
    }

    /// Processes all transactions from a CSV file at the given path.
    pub fn process_transactions_from_file(&mut self, file_path: &str) -> Result<()> {
        let file = File::open(file_path).map_err(Error::from)?;
        let mut rdr = ReaderBuilder::new()
            .trim(Trim::All) // Handle whitespaces
            .from_reader(file);

        for result in rdr.deserialize::<TransactionRecord>() {
            match result {
                Ok(record) => self.process_transaction(record),
                Err(e) => {
                    log::error!("Failed to parse CSV record: {}", e);
                }
            }
        }
        Ok(())
    }

    /// Processes a single transaction record, updating the engine's state.
    fn process_transaction(&mut self, record: TransactionRecord) {
        // Dispatch to the correct handler based on transaction type
        match record.tx_type {
            TransactionType::Deposit => self.handle_deposit(record),
            TransactionType::Withdrawal => self.handle_withdrawal(record),
            TransactionType::Dispute => self.handle_dispute(record),
            TransactionType::Resolve => self.handle_resolve(record),
            TransactionType::Chargeback => self.handle_chargeback(record),
        }
    }

    /// Handles a deposit transaction.
    fn handle_deposit(&mut self, record: TransactionRecord) {
        let account = self
            .accounts
            .entry(record.client)
            .or_insert_with(|| Account::new(record.client));

        if account.locked {
            log::warn!("Ignoring deposit for locked client {}", record.client);
            return;
        }

        if let Some(amount) = record.amount {
            if amount > Decimal::ZERO {
                account.available += amount;
                self.transactions.insert(
                    record.tx,
                    StoredTransaction {
                        client_id: record.client,
                        amount,
                        state: TransactionState::Completed,
                    },
                );
            } else {
                log::warn!(
                    "Deposit tx {} for client {} has non-positive amount. Ignoring.",
                    record.tx,
                    record.client
                );
            }
        } else {
            log::warn!(
                "Deposit tx {} for client {} is missing amount. Ignoring.",
                record.tx,
                record.client
            );
        }
    }

    /// Handles a withdrawal transaction.
    fn handle_withdrawal(&mut self, record: TransactionRecord) {
        let account = self
            .accounts
            .entry(record.client)
            .or_insert_with(|| Account::new(record.client));

        if account.locked {
            log::warn!("Ignoring withdrawal for locked client {}", record.client);
            return;
        }

        if let Some(amount) = record.amount {
            if amount <= Decimal::ZERO {
                log::warn!(
                    "Withdrawal tx {} for client {} has non-positive amount. Ignoring.",
                    record.tx,
                    record.client
                );
                return;
            }
            if account.available >= amount {
                account.available -= amount;
            } else {
                log::warn!(
                    "Insufficient funds for withdrawal tx {} for client {}. Ignoring.",
                    record.tx,
                    record.client
                );
            }
        } else {
            log::warn!(
                "Withdrawal tx {} for client {} is missing amount. Ignoring.",
                record.tx,
                record.client
            );
        }
    }

    /// Handles a dispute.
    fn handle_dispute(&mut self, record: TransactionRecord) {
        if let Some(disputed_tx) = self.transactions.get_mut(&record.tx) {
            // Ensure the transaction belongs to the disputing client and is not already disputed
            if disputed_tx.client_id == record.client
                && disputed_tx.state == TransactionState::Completed
            {
                if let Some(account) = self.accounts.get_mut(&record.client) {
                    let amount = disputed_tx.amount;
                    if account.available >= amount {
                        account.available -= amount;
                        account.held += amount;
                        disputed_tx.state = TransactionState::Disputed;
                    } else {
                        log::warn!("Dispute tx {} references a deposit larger than available funds for client {}. Ignoring.", record.tx, record.client);
                    }
                }
            } else {
                log::warn!("Dispute for tx {} is invalid (already disputed, or client mismatch). Ignoring.", record.tx);
            }
        } else {
            log::warn!(
                "Dispute references non-existent tx {}. Ignoring.",
                record.tx
            );
        }
    }

    /// Handles a dispute resolution.
    fn handle_resolve(&mut self, record: TransactionRecord) {
        if let Some(disputed_tx) = self.transactions.get_mut(&record.tx) {
            // Ensure the transaction is under dispute and belongs to the resolving client
            if disputed_tx.client_id == record.client
                && disputed_tx.state == TransactionState::Disputed
            {
                if let Some(account) = self.accounts.get_mut(&record.client) {
                    let amount = disputed_tx.amount;
                    if account.held >= amount {
                        account.held -= amount;
                        account.available += amount;
                        disputed_tx.state = TransactionState::Resolved;
                    }
                }
            } else {
                log::warn!("Resolve for tx {} is invalid (not under dispute or client mismatch). Ignoring.", record.tx);
            }
        } else {
            log::warn!(
                "Resolve references non-existent tx {}. Ignoring.",
                record.tx
            );
        }
    }

    /// Handles a chargeback.
    fn handle_chargeback(&mut self, record: TransactionRecord) {
        if let Some(disputed_tx) = self.transactions.get_mut(&record.tx) {
            // Ensure the transaction is under dispute and belongs to the client
            if disputed_tx.client_id == record.client
                && disputed_tx.state == TransactionState::Disputed
            {
                if let Some(account) = self.accounts.get_mut(&record.client) {
                    let amount = disputed_tx.amount;
                    if account.held >= amount {
                        account.held -= amount;
                        account.locked = true;
                        disputed_tx.state = TransactionState::ChargedBack;
                    }
                }
            } else {
                log::warn!("Chargeback for tx {} is invalid (not under dispute or client mismatch). Ignoring.", record.tx);
            }
        } else {
            log::warn!(
                "Chargeback references non-existent tx {}. Ignoring.",
                record.tx
            );
        }
    }

    /// Writes the final state of all accounts to a CSV via the provided writer.
    pub fn write_accounts<W: Write>(&self, writer: &mut csv::Writer<W>) -> Result<()> {
        for account in self.accounts.values() {
            let output_account = OutputAccount::from(account);
            writer.serialize(output_account)?;
        }
        writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn process_records(records: Vec<TransactionRecord>) -> Engine {
        let mut engine = Engine::new();
        for record in records {
            engine.process_transaction(record);
        }
        engine
    }

    #[test]
    fn test_deposit_and_withdrawal() {
        let records = vec![
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 1,
                amount: Some(dec!(100.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 2,
                amount: Some(dec!(50.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Withdrawal,
                client: 1,
                tx: 3,
                amount: Some(dec!(30.0)),
            },
        ];
        let engine = process_records(records);
        let account = engine.accounts.get(&1).unwrap();

        assert_eq!(account.available, dec!(120.0));
        assert_eq!(account.held, dec!(0.0));
        assert_eq!(account.total(), dec!(120.0));
        assert!(!account.locked);
    }

    #[test]
    fn test_insufficient_funds_withdrawal() {
        let records = vec![
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 1,
                amount: Some(dec!(50.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Withdrawal,
                client: 1,
                tx: 2,
                amount: Some(dec!(100.0)),
            },
        ];
        let engine = process_records(records);
        let account = engine.accounts.get(&1).unwrap();

        assert_eq!(account.available, dec!(50.0));
        assert_eq!(account.total(), dec!(50.0));
    }

    #[test]
    fn test_dispute_resolve_cycle() {
        let records = vec![
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 1,
                amount: Some(dec!(100.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Dispute,
                client: 1,
                tx: 1,
                amount: None,
            },
        ];
        let mut engine = process_records(records);

        let account_after_dispute = engine.accounts.get(&1).unwrap();
        assert_eq!(account_after_dispute.available, dec!(0.0));
        assert_eq!(account_after_dispute.held, dec!(100.0));
        assert_eq!(account_after_dispute.total(), dec!(100.0));

        let resolve_record = TransactionRecord {
            tx_type: TransactionType::Resolve,
            client: 1,
            tx: 1,
            amount: None,
        };
        engine.process_transaction(resolve_record);

        let account_after_resolve = engine.accounts.get(&1).unwrap();
        assert_eq!(account_after_resolve.available, dec!(100.0));
        assert_eq!(account_after_resolve.held, dec!(0.0));
        assert_eq!(account_after_resolve.total(), dec!(100.0));
        assert!(!account_after_resolve.locked);
    }

    #[test]
    fn test_dispute_chargeback_cycle() {
        let records = vec![
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 1,
                amount: Some(dec!(100.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Dispute,
                client: 1,
                tx: 1,
                amount: None,
            },
        ];
        let mut engine = process_records(records);

        let chargeback_record = TransactionRecord {
            tx_type: TransactionType::Chargeback,
            client: 1,
            tx: 1,
            amount: None,
        };
        engine.process_transaction(chargeback_record);

        let account_after_chargeback = engine.accounts.get(&1).unwrap();
        assert_eq!(account_after_chargeback.available, dec!(0.0));
        assert_eq!(account_after_chargeback.held, dec!(0.0));
        assert_eq!(account_after_chargeback.total(), dec!(0.0));
        assert!(account_after_chargeback.locked);
    }

    #[test]
    fn test_ignore_invalid_dispute_non_existent_tx() {
        let records = vec![
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 1,
                amount: Some(dec!(100.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Dispute,
                client: 1,
                tx: 99,
                amount: None,
            }, // tx 99 does not exist
        ];
        let engine = process_records(records);
        let account = engine.accounts.get(&1).unwrap();

        // State should be unchanged by the invalid dispute
        assert_eq!(account.available, dec!(100.0));
        assert_eq!(account.held, dec!(0.0));
    }

    #[test]
    fn test_ignore_invalid_resolve_not_disputed_tx() {
        let records = vec![
            TransactionRecord {
                tx_type: TransactionType::Deposit,
                client: 1,
                tx: 1,
                amount: Some(dec!(100.0)),
            },
            TransactionRecord {
                tx_type: TransactionType::Resolve,
                client: 1,
                tx: 1,
                amount: None,
            }, // tx 1 is not disputed
        ];
        let engine = process_records(records);
        let account = engine.accounts.get(&1).unwrap();

        // State should be unchanged
        assert_eq!(account.available, dec!(100.0));
        assert_eq!(account.held, dec!(0.0));
    }
}
