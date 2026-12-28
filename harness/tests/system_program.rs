use {
    mollusk_svm::{result::Check, Mollusk},
    solana_account::{Account, WritableAccount},
    solana_instruction_error::InstructionError,
    solana_pubkey::Pubkey,
    solana_system_program::system_processor::DEFAULT_COMPUTE_UNITS,
};

#[test]
fn test_transfer() {
    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let base_lamports = 100_000_000u64;
    let transfer_amount = 42_000u64;

    let instruction =
        solana_system_interface::instruction::transfer(&sender, &recipient, transfer_amount);
    let accounts = [
        (
            sender,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            recipient,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];
    let checks = vec![
        Check::success(),
        Check::compute_units(DEFAULT_COMPUTE_UNITS),
        Check::account(&sender)
            .lamports(base_lamports - transfer_amount)
            .build(),
        Check::account(&recipient)
            .lamports(base_lamports + transfer_amount)
            .build(),
    ];

    Mollusk::default().process_and_validate_instruction(&instruction, &accounts, &checks);
}

#[test]
fn test_transfer_account_ordering() {
    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let base_lamports = 100_000_000u64;
    let transfer_amount = 42_000u64;

    let instruction =
        solana_system_interface::instruction::transfer(&sender, &recipient, transfer_amount);

    // Ordering of provided accounts doesn't matter.
    let accounts = [
        (
            recipient,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            sender,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];
    let checks = vec![
        Check::success(),
        Check::compute_units(DEFAULT_COMPUTE_UNITS),
        Check::account(&sender)
            .lamports(base_lamports - transfer_amount)
            .build(),
        Check::account(&recipient)
            .lamports(base_lamports + transfer_amount)
            .build(),
    ];

    Mollusk::default().process_and_validate_instruction(&instruction, &accounts, &checks);
}

#[test]
fn test_transfer_closes_account_with_rent_epoch() {
    for rent_epoch in [0, u64::MAX] {
        let sender = Pubkey::new_unique();
        let recipient = Pubkey::new_unique();

        let base_lamports = 100_000_000u64;

        let instruction =
            solana_system_interface::instruction::transfer(&sender, &recipient, base_lamports);
        let accounts = [
            (
                sender,
                Account {
                    rent_epoch,
                    ..Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id())
                },
            ),
            (
                recipient,
                Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
            ),
        ];
        let checks = vec![Check::success(), Check::account(&sender).closed().build()];

        Mollusk::default().process_and_validate_instruction(&instruction, &accounts, &checks);
    }
}

#[test]
fn test_transfer_bad_owner() {
    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let base_lamports = 100_000_000u64;
    let transfer_amount = 42_000u64;

    let instruction =
        solana_system_interface::instruction::transfer(&sender, &recipient, transfer_amount);
    let accounts = [
        (
            sender,
            Account::new(base_lamports, 0, &Pubkey::new_unique()), // <-- Bad owner.
        ),
        (
            recipient,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];
    let checks = vec![
        Check::instruction_err(InstructionError::ExternalAccountLamportSpend),
        Check::compute_units(DEFAULT_COMPUTE_UNITS),
    ];

    Mollusk::default().process_and_validate_instruction(&instruction, &accounts, &checks);
}

#[test]
fn test_transfer_swap_program_account() {
    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let base_lamports = 100_000_000u64;
    let transfer_amount = 42_000u64;

    let instruction =
        solana_system_interface::instruction::transfer(&sender, &recipient, transfer_amount);

    // Provide a custom program account instead of letting it be stubbed.
    let mut program_account = Account::new(1_000_000, 0, &solana_sdk_ids::native_loader::id());
    program_account.set_executable(true);

    let accounts = [
        (
            sender,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            recipient,
            Account::new(base_lamports, 0, &solana_sdk_ids::system_program::id()),
        ),
        (solana_sdk_ids::system_program::id(), program_account),
    ];

    // The test verifies that providing a custom program account does not panic.
    // Before the fix, Mollusk would always stub the program account, ignoring the
    // provided one. Now it uses the provided account if available.
    let _result = Mollusk::default().process_instruction(&instruction, &accounts);
}

#[test]
fn test_nonce_account() {
    let mut mollusk = Mollusk::default();
    let nonce = Pubkey::new_unique();
    let lamports = mollusk.sysvars().rent.minimum_balance(80);

    let initialize = &solana_system_interface::instruction::create_nonce_account(
        &nonce, &nonce, &nonce, lamports,
    )[1];
    let advance = solana_system_interface::instruction::advance_nonce_account(&nonce, &nonce);

    let result = mollusk.process_and_validate_instruction(
        initialize,
        &[
            (
                nonce,
                Account::new(lamports, 80, &solana_sdk_ids::system_program::id()),
            ),
            mollusk
                .sysvars()
                .keyed_account_for_recent_blockhashes_sysvar(),
            mollusk.sysvars().keyed_account_for_rent_sysvar(),
        ],
        &[Check::success()],
    );
    let nonce_account = result.get_account(&nonce).unwrap().clone();

    mollusk.warp_to_slot(1);
    mollusk.process_and_validate_instruction(
        &advance,
        &[
            (nonce, nonce_account),
            mollusk
                .sysvars()
                .keyed_account_for_recent_blockhashes_sysvar(),
        ],
        &[Check::success()],
    );
}
