# Toy Payments Engine

This project is a simple, high-performance transaction processing engine written in **Rust**. It's designed to read a series of financial transactions from a CSV file, process them against client accounts, and output the final, reconciled state of all accounts to a new CSV file.

---

## Design and Architecture

The engine is engineered for **correctness, robustness, and efficiency**.

### Correctness and Precision 💰

To eliminate the floating-point inaccuracies inherent in standard `f32`/`f64` types, all financial calculations utilize the **`rust_decimal` crate**. This provides a fixed-precision decimal implementation, ensuring the integrity of all monetary figures. The core logic is encapsulated within an `Engine` struct, managing state consistently and safely.

### Efficiency and Scalability 🚀

The solution processes the input CSV as a **stream**. It reads and processes one record at a time, immediately updating the in-memory state, and then discards the record. This crucial design choice ensures that **memory usage scales only with the number of unique clients and transactions**, not the size of the input file, making it highly scalable for very large transaction logs.

### State Management (O(1) Access)

* **Client Accounts:** Stored in a `HashMap<u16, Account>`, enabling near-instantaneous **$O(1)$ average time complexity** for lookups and updates.
* **Transaction History:** Necessary for handling disputes, resolves, and chargebacks, it's stored in a `HashMap<u32, StoredTransaction>`, also providing **$O(1)$ average time complexity** for retrieving transaction details by ID.

### Error Handling

The application uses a custom `Error` enum and Rust's `Result` type for graceful error propagation. As per the specification, **logical errors originating from the partner** (e.g., disputing a non-existent transaction, resolving a non-disputed transaction) are **silently ignored** to keep the processor running without halting.

---

## Assumptions

* **Dispute Validity:** Disputes, resolves, and chargebacks are only considered valid for previous **deposit** transactions. Any attempt to dispute a withdrawal or a non-deposit transaction is ignored.
* **Single Dispute:** A transaction can only be disputed once. Subsequent disputes on the same transaction ID are ignored.
* **Non-Halting Processor:** The engine continues processing even when encountering invalid operations (e.g., a withdrawal with insufficient funds, an invalid dispute). It may log warnings (if configured) but will not crash.

---

## How to Build and Run

### 1. Build the Project

Use Cargo to build a release-optimized binary:

```bash
cargo build --release
```

### Run the engine:

The program takes one command-line argument: the path to the input CSV file. It writes the resulting account summary CSV to standard output.

```bash
cargo run --release -- transactions.csv > accounts.csv
```
```bash
[~/payment_engine]$ cargo run --release -- transactions.csv
    Finished release [optimized] target(s) in 0.15s
     Running `target/release/payment_engine transactions.csv`
client,available,held,total,locked
1,79.5,0.0,79.5,true
2,50.0,0.0000,50.0,false
```

## Testing

The project includes a suite of unit tests to verify the correctness of the transaction processing logic. These tests cover all transaction types, including edge cases like insufficient funds, invalid disputes, and chargebacks.

To run the tests:

```bash
cargo test
```