//! Compare system for comparing two instruction results.

use {
    crate::{
        config::{compare, throw, Config},
        types::InstructionResult,
    },
    solana_account::{Account, ReadableAccount},
    solana_pubkey::Pubkey,
};

/// Checks to run between two `InstructionResult` instances.
///
/// Similar to `Check`, this allows a developer to dictate the type of checks
/// to run on two results. This is useful for comparing the results of two
/// instructions, or for comparing the result of an instruction against a
/// fixture.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum Compare {
    /// Validate compute units consumed.
    ComputeUnits,
    /// Validate execution time.
    ExecutionTime,
    /// Validate the program result.
    ProgramResult,
    /// Validate the return data.
    ReturnData,
    /// Validate all resulting accounts.
    AllResultingAccounts {
        /// Whether or not to validate each account's data.
        data: bool,
        /// Whether or not to validate each account's executable.
        executable: bool,
        /// Whether or not to validate each account's lamports.
        lamports: bool,
        /// Whether or not to validate each account's owner.
        owner: bool,
        /// Whether or not to validate each account's space.
        space: bool,
    },
    /// Validate the resulting accounts at certain addresses.
    ///
    /// Fails if either result has no account at one of the addresses.
    OnlyResultingAccounts {
        /// The addresses on which to apply the validation.
        addresses: Vec<Pubkey>,
        /// Whether or not to validate each account's data.
        data: bool,
        /// Whether or not to validate each account's executable.
        executable: bool,
        /// Whether or not to validate each account's lamports.
        lamports: bool,
        /// Whether or not to validate each account's owner.
        owner: bool,
        /// Whether or not to validate each account's space.
        space: bool,
    },
    /// Validate all of the resulting accounts _except_ the provided addresses.
    AllResultingAccountsExcept {
        /// The addresses on which to _not_ apply the validation.
        ignore_addresses: Vec<Pubkey>,
        /// On non-ignored accounts, whether or not to validate each account's
        /// data.
        data: bool,
        /// On non-ignored accounts, whether or not to validate each account's
        /// executable.
        executable: bool,
        /// On non-ignored accounts, whether or not to validate each account's
        /// lamports.
        lamports: bool,
        /// On non-ignored accounts, whether or not to validate each account's
        /// owner.
        owner: bool,
        /// On non-ignored accounts, whether or not to validate each account's
        /// space.
        space: bool,
    },
}

impl Compare {
    /// Validate all possible checks for all resulting accounts.
    ///
    /// Note: To omit certain checks, use the variant directly, ie.
    /// `Compare::AllResultingAccounts { data: false, .. }`.
    pub const fn all_resulting_accounts() -> Self {
        Self::AllResultingAccounts {
            data: true,
            executable: true,
            lamports: true,
            owner: true,
            space: true,
        }
    }

    /// Validate all possible checks for only the resulting accounts at certain
    /// addresses.
    ///
    /// Note: To omit certain checks, use the variant directly, ie.
    /// `Compare::OnlyResultingAccounts { data: false, .. }`.
    pub fn only_resulting_accounts(addresses: &[Pubkey]) -> Self {
        Self::OnlyResultingAccounts {
            addresses: addresses.to_vec(),
            data: true,
            executable: true,
            lamports: true,
            owner: true,
            space: true,
        }
    }

    /// Validate all possible checks for all of the resulting accounts _except_
    /// the provided addresses.
    ///
    /// Note: To omit certain checks, use the variant directly, ie.
    /// `Compare::AllResultingAccountsExcept { data: false, .. }`.
    pub fn all_resulting_accounts_except(ignore_addresses: &[Pubkey]) -> Self {
        Self::AllResultingAccountsExcept {
            ignore_addresses: ignore_addresses.to_vec(),
            data: true,
            executable: true,
            lamports: true,
            owner: true,
            space: true,
        }
    }

    /// Validate everything but compute unit consumption.
    pub fn everything_but_cus() -> Vec<Self> {
        vec![
            // Self::ExecutionTime, // TODO: Intentionally omitted for now...
            Self::ProgramResult,
            Self::ReturnData,
            Self::all_resulting_accounts(),
        ]
    }

    /// Validate everything.
    pub fn everything() -> Vec<Self> {
        vec![
            Self::ComputeUnits,
            // Self::ExecutionTime, // TODO: Intentionally omitted for now...
            Self::ProgramResult,
            Self::ReturnData,
            Self::all_resulting_accounts(),
        ]
    }
}

struct CompareAccountFields {
    data: bool,
    executable: bool,
    lamports: bool,
    owner: bool,
    space: bool,
}

impl InstructionResult {
    /// The addresses of all resulting accounts in either result, without
    /// duplicates.
    fn all_resulting_addresses(&self, b: &Self) -> Vec<Pubkey> {
        let mut addresses = Vec::new();
        for (address, _) in self.resulting_accounts.iter().chain(&b.resulting_accounts) {
            if !addresses.contains(address) {
                addresses.push(*address);
            }
        }
        addresses
    }

    fn compare_resulting_accounts(
        &self,
        b: &Self,
        addresses: &[Pubkey],
        fields: CompareAccountFields,
        config: &Config,
    ) -> bool {
        let c = config;
        let mut pass = true;
        for address in addresses {
            let is_match = |(key, _): &&(Pubkey, Account)| key == address;
            let mut a_accounts = self.resulting_accounts.iter().filter(is_match).peekable();
            let mut b_accounts = b.resulting_accounts.iter().filter(is_match).peekable();

            if a_accounts.peek().is_none() {
                pass &= throw!(
                    c,
                    "Account not found in expected resulting accounts: {}",
                    address
                );
                continue;
            }
            if b_accounts.peek().is_none() {
                pass &= throw!(
                    c,
                    "Account not found in actual resulting accounts: {}",
                    address
                );
                continue;
            }

            // An address can be listed more than once, so pair up the entries in
            // order.
            for ((_, a), (_, b)) in a_accounts.zip(b_accounts) {
                if fields.data {
                    pass &= compare!(c, "resulting_account_data", a.data(), b.data());
                }
                if fields.executable {
                    pass &= compare!(
                        c,
                        "resulting_account_executable",
                        a.executable(),
                        b.executable()
                    );
                }
                if fields.lamports {
                    pass &= compare!(c, "resulting_account_lamports", a.lamports(), b.lamports());
                }
                if fields.owner {
                    pass &= compare!(c, "resulting_account_owner", a.owner(), b.owner());
                }
                if fields.space {
                    pass &= compare!(c, "resulting_account_space", a.data().len(), b.data().len());
                }
            }
        }
        pass
    }

    /// Compare an `InstructionResult` against another `InstructionResult`.
    pub fn compare_with_config(&self, b: &Self, checks: &[Compare], config: &Config) -> bool {
        let c = config;
        let mut pass = true;
        for check in checks {
            match check {
                Compare::ComputeUnits => {
                    pass &= compare!(
                        c,
                        "compute_units_consumed",
                        self.compute_units_consumed,
                        b.compute_units_consumed
                    );
                }
                Compare::ExecutionTime => {
                    pass &= compare!(c, "execution_time", self.execution_time, b.execution_time);
                }
                Compare::ProgramResult => {
                    pass &= compare!(c, "program_result", self.program_result, b.program_result);
                }
                Compare::ReturnData => {
                    pass &= compare!(c, "return_data", self.return_data, b.return_data);
                }
                Compare::AllResultingAccounts {
                    data,
                    executable,
                    lamports,
                    owner,
                    space,
                } => {
                    pass &= compare!(
                        c,
                        "resulting_accounts_length",
                        self.resulting_accounts.len(),
                        b.resulting_accounts.len()
                    );
                    pass &= self.compare_resulting_accounts(
                        b,
                        &self.all_resulting_addresses(b),
                        CompareAccountFields {
                            data: *data,
                            executable: *executable,
                            lamports: *lamports,
                            owner: *owner,
                            space: *space,
                        },
                        c,
                    );
                }
                Compare::OnlyResultingAccounts {
                    addresses,
                    data,
                    executable,
                    lamports,
                    owner,
                    space,
                } => {
                    pass &= self.compare_resulting_accounts(
                        b,
                        addresses,
                        CompareAccountFields {
                            data: *data,
                            executable: *executable,
                            lamports: *lamports,
                            owner: *owner,
                            space: *space,
                        },
                        c,
                    );
                }
                Compare::AllResultingAccountsExcept {
                    ignore_addresses,
                    data,
                    executable,
                    lamports,
                    owner,
                    space,
                } => {
                    let mut addresses = self.all_resulting_addresses(b);
                    addresses.retain(|address| !ignore_addresses.contains(address));
                    pass &= self.compare_resulting_accounts(
                        b,
                        &addresses,
                        CompareAccountFields {
                            data: *data,
                            executable: *executable,
                            lamports: *lamports,
                            owner: *owner,
                            space: *space,
                        },
                        c,
                    );
                }
            }
        }
        pass
    }

    /// Compare an `InstructionResult` against another `InstructionResult`,
    /// panicking on any mismatches.
    pub fn compare(&self, b: &Self) {
        self.compare_with_config(
            b,
            &Compare::everything(),
            &Config {
                panic: true,
                verbose: true,
                rent_exempt_checks: true,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: Pubkey = Pubkey::new_from_array([1; 32]);
    const BOB: Pubkey = Pubkey::new_from_array([2; 32]);
    const CAROL: Pubkey = Pubkey::new_from_array([3; 32]);

    fn result(accounts: &[(Pubkey, u64)]) -> InstructionResult {
        InstructionResult {
            resulting_accounts: accounts
                .iter()
                .map(|(address, lamports)| (*address, Account::new(*lamports, 0, &CAROL)))
                .collect(),
            ..Default::default()
        }
    }

    fn passes(a: &[(Pubkey, u64)], b: &[(Pubkey, u64)], check: Compare) -> bool {
        let config = Config {
            panic: false,
            ..Config::default()
        };
        result(a).compare_with_config(&result(b), &[check], &config)
    }

    #[test]
    fn accounts_are_matched_by_address() {
        let a = [(ALICE, 1), (BOB, 2)];
        let reordered = [(BOB, 2), (ALICE, 1)];
        let swapped = [(BOB, 1), (ALICE, 2)];

        assert!(passes(&a, &reordered, Compare::all_resulting_accounts()));
        assert!(!passes(&a, &swapped, Compare::all_resulting_accounts()));

        let only_alice = || Compare::only_resulting_accounts(&[ALICE]);
        assert!(passes(&a, &reordered, only_alice()));
        assert!(!passes(&a, &swapped, only_alice()));

        let except_bob = || Compare::all_resulting_accounts_except(&[BOB]);
        assert!(passes(&a, &reordered, except_bob()));
        assert!(!passes(&a, &swapped, except_bob()));
    }

    #[test]
    fn missing_accounts_fail() {
        let both = [(ALICE, 1), (BOB, 2)];
        let alice = [(ALICE, 1)];
        let bob = [(BOB, 1)];

        // Same state at a different address.
        assert!(!passes(&alice, &bob, Compare::all_resulting_accounts()));

        // Missing from either result, or from both.
        let only_bob = || Compare::only_resulting_accounts(&[BOB]);
        assert!(!passes(&both, &alice, only_bob()));
        assert!(!passes(&alice, &both, only_bob()));
        assert!(!passes(&alice, &alice, only_bob()));

        let except_carol = || Compare::all_resulting_accounts_except(&[CAROL]);
        assert!(!passes(&both, &alice, except_carol()));
        assert!(!passes(&alice, &both, except_carol()));

        // Ignored accounts can be missing.
        let except_bob = || Compare::all_resulting_accounts_except(&[BOB]);
        assert!(passes(&both, &alice, except_bob()));
        assert!(passes(&alice, &both, except_bob()));
    }

    #[test]
    fn repeated_addresses_are_paired_in_order() {
        let a = [(ALICE, 1), (BOB, 2), (ALICE, 3)];
        let changed = [(ALICE, 1), (BOB, 2), (ALICE, 4)];

        assert!(passes(&a, &a, Compare::all_resulting_accounts()));
        assert!(!passes(&a, &changed, Compare::all_resulting_accounts()));
    }

    #[test]
    #[should_panic(expected = "Account not found in actual resulting accounts: ")]
    fn missing_account_panics() {
        result(&[(ALICE, 1)]).compare_with_config(
            &result(&[(BOB, 1)]),
            &[Compare::all_resulting_accounts()],
            &Config::default(),
        );
    }
}
