//! Instruction <-> Transaction account compilation, with key deduplication,
//! privilege handling, and program account stubbing.

use {
    agave_reserved_account_keys::ReservedAccountKeys,
    mollusk_svm_error::error::{MolluskError, MolluskPanic},
    solana_account::{Account, AccountSharedData, WritableAccount},
    solana_instruction::Instruction,
    solana_message::{LegacyMessage, Message, SanitizedMessage},
    solana_pubkey::Pubkey,
    std::{collections::HashSet, sync::LazyLock},
};

/// The keys the protocol reserves, which can never be write-locked. Built once,
/// since accounts are compiled for every instruction.
static RESERVED_ACCOUNT_KEYS: LazyLock<HashSet<Pubkey>> =
    LazyLock::new(|| ReservedAccountKeys::default().active);

pub fn compile_accounts<'a>(
    instructions: &[Instruction],
    accounts: impl Iterator<Item = &'a (Pubkey, Account)>,
    fallback_accounts: &[(Pubkey, Account)],
) -> (SanitizedMessage, Vec<(Pubkey, AccountSharedData)>) {
    compile_accounts_with_payer(instructions, accounts, fallback_accounts, None)
}

pub fn compile_accounts_with_payer<'a>(
    instructions: &[Instruction],
    accounts: impl Iterator<Item = &'a (Pubkey, Account)>,
    fallback_accounts: &[(Pubkey, Account)],
    payer: Option<&Pubkey>,
) -> (SanitizedMessage, Vec<(Pubkey, AccountSharedData)>) {
    let message = Message::new(instructions, payer);
    let sanitized_message =
        SanitizedMessage::Legacy(LegacyMessage::new(message, &RESERVED_ACCOUNT_KEYS));

    let mut accounts: Vec<_> = accounts.collect();

    let payer_account = payer
        .filter(|payer| !accounts.iter().any(|(key, _)| key == *payer))
        .map(|payer| (*payer, Account::default()));

    if let Some(payer_account) = payer_account.as_ref() {
        accounts.insert(0, payer_account);
    }

    let transaction_accounts = build_transaction_accounts(
        &sanitized_message,
        &accounts,
        instructions,
        fallback_accounts,
    );

    (sanitized_message, transaction_accounts)
}

fn build_transaction_accounts(
    message: &SanitizedMessage,
    accounts: &[&(Pubkey, Account)],
    all_instructions: &[Instruction],
    fallback_accounts: &[(Pubkey, Account)],
) -> Vec<(Pubkey, AccountSharedData)> {
    message
        .account_keys()
        .iter()
        .map(|key| {
            if all_instructions.iter().any(|ix| ix.program_id == *key) {
                if let Some(provided_account) = accounts.iter().find(|(k, _)| k == key) {
                    return (*key, AccountSharedData::from(provided_account.1.clone()));
                }
                if let Some((_, fallback)) = fallback_accounts.iter().find(|(k, _)| k == key) {
                    return (*key, AccountSharedData::from(fallback.clone()));
                }
                // This shouldn't happen if fallbacks are set up correctly.
                let mut program_account = Account::default();
                program_account.set_executable(true);
                return (*key, program_account.into());
            }

            if *key == solana_instructions_sysvar::ID {
                if let Some((_, provided_account)) = accounts.iter().find(|(k, _)| k == key) {
                    return (*key, AccountSharedData::from(provided_account.clone()));
                }
                // We will never have a fallback for the Instructions sysvar.
                let (_, account) = crate::instructions_sysvar::keyed_account(message);
                return (*key, account.into());
            }

            let account = accounts
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, a)| AccountSharedData::from(a.clone()))
                .or_else(|| {
                    fallback_accounts
                        .iter()
                        .find(|(k, _)| k == key)
                        .map(|(_, a)| AccountSharedData::from(a.clone()))
                })
                .or_panic_with(MolluskError::AccountMissing(key));

            (*key, account)
        })
        .collect()
}
