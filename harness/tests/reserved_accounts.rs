//! Tests for the protocol-reserved accounts, which may never be write-locked.

use {
    mollusk_svm::{result::Check, Mollusk},
    solana_account::Account,
    solana_instruction_error::InstructionError,
    solana_pubkey::Pubkey,
    solana_system_interface::instruction::transfer,
};

fn payer_account() -> Account {
    Account::new(1_000_000_000, 0, &solana_sdk_ids::system_program::id())
}

#[test]
fn test_cannot_transfer_to_a_sysvar() {
    let mollusk = Mollusk::default();
    let payer = Pubkey::new_unique();

    // Agave demotes every sysvar to read-only, so the system program cannot
    // credit one, even when the caller marks it writable.
    let instruction = transfer(&payer, &solana_sdk_ids::sysvar::clock::id(), 1);
    let accounts = [
        (payer, payer_account()),
        mollusk.sysvars().keyed_account_for_clock_sysvar(),
    ];

    mollusk.process_and_validate_instruction(
        &instruction,
        &accounts,
        &[Check::instruction_err(
            InstructionError::ReadonlyLamportChange,
        )],
    );
}

#[test]
fn test_cannot_transfer_to_a_native_program() {
    let mollusk = Mollusk::default();
    let payer = Pubkey::new_unique();

    // Native program IDs are reserved too, as long as the program is not the
    // one being invoked.
    let instruction = transfer(&payer, &solana_sdk_ids::vote::id(), 1);
    let accounts = [
        (payer, payer_account()),
        (
            solana_sdk_ids::vote::id(),
            Account::new(1_000_000_000, 0, &solana_sdk_ids::native_loader::id()),
        ),
    ];

    mollusk.process_and_validate_instruction(
        &instruction,
        &accounts,
        &[Check::instruction_err(
            InstructionError::ReadonlyLamportChange,
        )],
    );
}

#[test]
fn test_can_still_transfer_to_an_ordinary_account() {
    let mollusk = Mollusk::default();
    let payer = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let instruction = transfer(&payer, &recipient, 1);
    let accounts = [
        (payer, payer_account()),
        (
            recipient,
            Account::new(1_000_000_000, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];

    mollusk.process_and_validate_instruction(
        &instruction,
        &accounts,
        &[
            Check::success(),
            Check::account(&recipient).lamports(1_000_000_001).build(),
        ],
    );
}
