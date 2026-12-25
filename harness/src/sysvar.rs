//! Module for working with Solana sysvars.
#![allow(deprecated)]
use {
    mollusk_svm_error::error::{MolluskError, MolluskPanic},
    solana_account::{Account, ReadableAccount},
    solana_clock::{Clock, Slot},
    solana_epoch_rewards::EpochRewards,
    solana_epoch_schedule::EpochSchedule,
    solana_hash::Hash,
    solana_program_runtime::sysvar_cache::SysvarCache,
    solana_pubkey::Pubkey,
    solana_rent::{Rent, DEFAULT_LAMPORTS_PER_BYTE},
    solana_sdk_ids::sysvar::stake_history,
    solana_slot_hashes::{SlotHash, SlotHashes, MAX_ENTRIES as SLOT_HASHES_MAX_ENTRIES},
    solana_stake_history::{
        StakeHistory, StakeHistoryEntry, MAX_ENTRIES as STAKE_HISTORY_MAX_ENTRIES,
        SIZE as STAKE_HISTORY_SIZE,
    },
    solana_sysvar::{
        self, last_restart_slot::LastRestartSlot, recent_blockhashes::RecentBlockhashes,
    },
    solana_sysvar_id::SysvarId,
    std::collections::HashSet,
};

/// The stake history entry added for each epoch before the current one.
///
/// Activating and deactivating stake are below the warmup/cooldown rate, so
/// any stake fully activates or deactivates in one epoch.
pub const DEFAULT_STAKE_HISTORY_ENTRY: StakeHistoryEntry = StakeHistoryEntry {
    effective: 100,
    activating: 1,
    deactivating: 1,
};

// Agave's sysvar cache is difficult to work with, so Mollusk offers a wrapper
// around it for modifying its contents.
/// Mollusk sysvars.
pub struct Sysvars {
    pub clock: Clock,
    pub epoch_rewards: EpochRewards,
    pub epoch_schedule: EpochSchedule,
    pub last_restart_slot: LastRestartSlot,
    pub rent: Rent,
    pub slot_hashes: SlotHashes,
    pub stake_history: StakeHistory,
    pub recent_blockhashes: RecentBlockhashes,
}

impl Default for Sysvars {
    fn default() -> Self {
        let clock = Clock::default();
        let epoch_rewards = EpochRewards::default();
        let epoch_schedule = EpochSchedule::without_warmup();
        let last_restart_slot = LastRestartSlot::default();
        let rent = Rent::with_lamports_per_byte(DEFAULT_LAMPORTS_PER_BYTE);

        let slot_hashes = {
            let mut default_slot_hashes = vec![SlotHash::default(); SLOT_HASHES_MAX_ENTRIES];
            default_slot_hashes[0].slot = clock.slot;
            SlotHashes::new(&default_slot_hashes)
        };

        Self {
            clock,
            epoch_rewards,
            epoch_schedule,
            last_restart_slot,
            rent,
            slot_hashes,
            stake_history: StakeHistory::default(),
            recent_blockhashes: RecentBlockhashes::default(),
        }
    }
}

impl Sysvars {
    fn sysvar_account(&self, pubkey: Pubkey, data: Vec<u8>) -> (Pubkey, Account) {
        let space = data.len();
        let lamports = self.rent.minimum_balance(space);
        let account = Account {
            lamports,
            data,
            owner: solana_sdk_ids::sysvar::id(),
            executable: false,
            ..Default::default()
        };
        (pubkey, account)
    }

    fn stake_history_data(&self) -> Vec<u8> {
        let mut data = wincode::serialize(&self.stake_history).unwrap();
        // The bank allocates this account at its maximum size.
        data.resize(STAKE_HISTORY_SIZE, 0);
        data
    }

    fn fill_stake_history(&mut self) {
        let current_epoch = self.clock.epoch;
        let oldest_epoch = current_epoch.saturating_sub(STAKE_HISTORY_MAX_ENTRIES as u64);
        let existing_epochs = self
            .stake_history
            .iter()
            .map(|item| item.epoch)
            .collect::<HashSet<_>>();

        for epoch in oldest_epoch..current_epoch {
            if !existing_epochs.contains(&epoch) {
                self.stake_history.add(epoch, DEFAULT_STAKE_HISTORY_ENTRY);
            }
        }
    }

    pub(crate) fn maybe_create_sysvar_account(&self, pubkey: &Pubkey) -> Option<Account> {
        if pubkey.eq(&Clock::id()) {
            Some(
                self.sysvar_account(Clock::id(), wincode::serialize(&self.clock).unwrap())
                    .1,
            )
        } else if pubkey.eq(&EpochRewards::id()) {
            Some(
                self.sysvar_account(
                    EpochRewards::id(),
                    wincode::serialize(&self.epoch_rewards).unwrap(),
                )
                .1,
            )
        } else if pubkey.eq(&EpochSchedule::id()) {
            Some(
                self.sysvar_account(
                    EpochSchedule::id(),
                    wincode::serialize(&self.epoch_schedule).unwrap(),
                )
                .1,
            )
        } else if pubkey.eq(&LastRestartSlot::id()) {
            Some(
                self.sysvar_account(
                    LastRestartSlot::id(),
                    wincode::serialize(&self.last_restart_slot).unwrap(),
                )
                .1,
            )
        } else if pubkey.eq(&Rent::id()) {
            Some(
                self.sysvar_account(Rent::id(), wincode::serialize(&self.rent).unwrap())
                    .1,
            )
        } else if pubkey.eq(&SlotHashes::id()) {
            Some(
                self.sysvar_account(
                    SlotHashes::id(),
                    wincode::serialize(&self.slot_hashes).unwrap(),
                )
                .1,
            )
        } else if pubkey.eq(&stake_history::id()) {
            Some(
                self.sysvar_account(stake_history::id(), self.stake_history_data())
                    .1,
            )
        } else if pubkey.eq(&RecentBlockhashes::id()) {
            Some(
                self.sysvar_account(
                    RecentBlockhashes::id(),
                    wincode::serialize(&self.recent_blockhashes).unwrap(),
                )
                .1,
            )
        } else {
            None
        }
    }

    /// Get the key and account for the clock sysvar.
    pub fn keyed_account_for_clock_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(Clock::id(), wincode::serialize(&self.clock).unwrap())
    }

    /// Get the key and account for the epoch rewards sysvar.
    pub fn keyed_account_for_epoch_rewards_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(
            EpochRewards::id(),
            wincode::serialize(&self.epoch_rewards).unwrap(),
        )
    }

    /// Get the key and account for the epoch schedule sysvar.
    pub fn keyed_account_for_epoch_schedule_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(
            EpochSchedule::id(),
            wincode::serialize(&self.epoch_schedule).unwrap(),
        )
    }

    /// Get the key and account for the last restart slot sysvar.
    pub fn keyed_account_for_last_restart_slot_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(
            LastRestartSlot::id(),
            wincode::serialize(&self.last_restart_slot).unwrap(),
        )
    }

    /// Get the key and account for the rent sysvar.
    pub fn keyed_account_for_rent_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(Rent::id(), wincode::serialize(&self.rent).unwrap())
    }

    /// Get the key and account for the slot hashes sysvar.
    pub fn keyed_account_for_slot_hashes_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(
            SlotHashes::id(),
            wincode::serialize(&self.slot_hashes).unwrap(),
        )
    }

    /// Get the key and account for the stake history sysvar.
    pub fn keyed_account_for_stake_history_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(stake_history::id(), self.stake_history_data())
    }

    /// Get the key and account for the recent blockhashes sysvar.
    pub fn keyed_account_for_recent_blockhashes_sysvar(&self) -> (Pubkey, Account) {
        self.sysvar_account(
            RecentBlockhashes::id(),
            wincode::serialize(&self.recent_blockhashes).unwrap(),
        )
    }

    pub fn get_all_keyed_sysvar_accounts(&self) -> Vec<(Pubkey, Account)> {
        vec![
            self.keyed_account_for_clock_sysvar(),
            self.keyed_account_for_epoch_rewards_sysvar(),
            self.keyed_account_for_epoch_schedule_sysvar(),
            self.keyed_account_for_last_restart_slot_sysvar(),
            self.keyed_account_for_rent_sysvar(),
            self.keyed_account_for_slot_hashes_sysvar(),
            self.keyed_account_for_stake_history_sysvar(),
            self.keyed_account_for_recent_blockhashes_sysvar(),
        ]
    }

    /// Warp the test environment to a slot by updating sysvars.
    pub fn warp_to_slot(&mut self, slot: Slot) {
        let slot_delta = slot
            .checked_sub(self.clock.slot)
            .or_panic_with(MolluskError::WarpBackwards(self.clock.slot, slot));

        // First update `Clock`.
        let epoch = self.epoch_schedule.get_epoch(slot);
        let leader_schedule_epoch = self.epoch_schedule.get_leader_schedule_epoch(slot);
        self.clock = Clock {
            slot,
            epoch,
            leader_schedule_epoch,
            ..self.clock
        };

        // Then update `StakeHistory`.
        self.fill_stake_history();

        // Then update `SlotHashes`.
        if slot_delta > SLOT_HASHES_MAX_ENTRIES as u64 {
            let final_hash_slot = slot - SLOT_HASHES_MAX_ENTRIES as u64;

            let slot_hash_entries = (final_hash_slot..slot)
                .rev()
                .map(|slot| SlotHash {
                    slot,
                    hash: Hash::default(),
                })
                .collect::<Vec<_>>();

            self.slot_hashes = SlotHashes::new(&slot_hash_entries);
        } else {
            let oldest = slot.saturating_sub(SLOT_HASHES_MAX_ENTRIES as u64);
            let first_missing = self
                .slot_hashes
                .first()
                .map_or(0, |entry| entry.slot.saturating_add(1));
            // Don't include the target slot, since it will become the "current"
            // slot.
            for slot in first_missing.max(oldest)..slot {
                self.slot_hashes.add(slot, Hash::default());
            }
        }
    }

    pub(crate) fn setup_sysvar_cache(&self, accounts: &[(Pubkey, Account)]) -> SysvarCache {
        let mut sysvar_cache = SysvarCache::default();

        // First fill any sysvar cache entries from the provided accounts.
        sysvar_cache.fill_missing_entries(|pubkey, set_sysvar| {
            if let Some((_, account)) = accounts.iter().find(|(key, _)| key == pubkey) {
                set_sysvar(account.data())
            }
        });

        // Then fill the rest with the entries from `self`.
        sysvar_cache.fill_missing_entries(|pubkey, set_sysvar| {
            if pubkey.eq(&Clock::id()) {
                set_sysvar(&wincode::serialize(&self.clock).unwrap());
            }
            if pubkey.eq(&EpochRewards::id()) {
                set_sysvar(&wincode::serialize(&self.epoch_rewards).unwrap());
            }
            if pubkey.eq(&EpochSchedule::id()) {
                set_sysvar(&wincode::serialize(&self.epoch_schedule).unwrap());
            }
            if pubkey.eq(&LastRestartSlot::id()) {
                set_sysvar(&wincode::serialize(&self.last_restart_slot).unwrap());
            }
            if pubkey.eq(&Rent::id()) {
                set_sysvar(&wincode::serialize(&self.rent).unwrap());
            }
            if pubkey.eq(&SlotHashes::id()) {
                set_sysvar(&wincode::serialize(&self.slot_hashes).unwrap());
            }
            if pubkey.eq(&stake_history::id()) {
                set_sysvar(&self.stake_history_data());
            }
            if pubkey.eq(&RecentBlockhashes::id()) {
                set_sysvar(&wincode::serialize(&self.recent_blockhashes).unwrap());
            }
        });

        sysvar_cache
    }
}

/// Whether `accounts` contains any sysvar the runtime's sysvar cache reads.
/// Their data takes precedence over [`Sysvars`] when building the cache.
pub(crate) fn contains_sysvar_account(accounts: &[(Pubkey, Account)]) -> bool {
    // Let the sysvar cache ask for each sysvar it reads, so this matches
    // exactly the accounts `setup_sysvar_cache` would use.
    let mut found = false;
    SysvarCache::default().fill_missing_entries(|pubkey, _| {
        found |= accounts.iter().any(|(key, _)| key == pubkey);
    });
    found
}

impl From<&Sysvars> for SysvarCache {
    fn from(mollusk_cache: &Sysvars) -> Self {
        let mut sysvar_cache = SysvarCache::default();
        sysvar_cache.fill_missing_entries(|pubkey, set_sysvar| {
            if pubkey.eq(&Clock::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.clock).unwrap());
            }
            if pubkey.eq(&EpochRewards::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.epoch_rewards).unwrap());
            }
            if pubkey.eq(&EpochSchedule::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.epoch_schedule).unwrap());
            }
            if pubkey.eq(&LastRestartSlot::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.last_restart_slot).unwrap());
            }
            if pubkey.eq(&Rent::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.rent).unwrap());
            }
            if pubkey.eq(&SlotHashes::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.slot_hashes).unwrap());
            }
            if pubkey.eq(&stake_history::id()) {
                set_sysvar(&mollusk_cache.stake_history_data());
            }
            if pubkey.eq(&RecentBlockhashes::id()) {
                set_sysvar(&wincode::serialize(&mollusk_cache.recent_blockhashes).unwrap());
            }
        });
        sysvar_cache
    }
}

#[cfg(test)]
mod tests {
    use {super::*, std::ops::Deref};

    #[test]
    fn test_warp_to_slot() {
        let mut sysvars = Sysvars::default();

        let slot = 0;
        assert_eq!(sysvars.clock.slot, slot);
        assert_eq!(sysvars.clock.epoch, sysvars.epoch_schedule.get_epoch(slot));
        assert_eq!(
            sysvars.slot_hashes.as_slice(),
            vec![SlotHash::from((slot, Hash::default())); SLOT_HASHES_MAX_ENTRIES].as_slice()
        );
        assert_eq!(sysvars.slot_hashes.len(), SLOT_HASHES_MAX_ENTRIES);

        sysvars.clock.epoch_start_timestamp = 1;
        sysvars.clock.unix_timestamp = 2;

        let mut warp_and_check = |slot: Slot| {
            sysvars.warp_to_slot(slot);
            assert_eq!(sysvars.clock.slot, slot);
            assert_eq!(sysvars.clock.epoch, sysvars.epoch_schedule.get_epoch(slot));
            assert_eq!(sysvars.clock.epoch_start_timestamp, 1);
            assert_eq!(sysvars.clock.unix_timestamp, 2);
            assert_eq!(
                sysvars.slot_hashes.first(),
                Some(&SlotHash::from((slot - 1, Hash::default()))),
            );
            assert_eq!(sysvars.slot_hashes.len(), SLOT_HASHES_MAX_ENTRIES);
        };

        warp_and_check(200);
        warp_and_check(4_000);
        warp_and_check(800_000);
    }

    #[test]
    fn test_warp_to_slot_keeps_existing_slot_hashes() {
        let hash = Hash::new_from_array([7; 32]);
        let mut sysvars = Sysvars::default();
        sysvars.clock.slot = 101;
        sysvars.slot_hashes = SlotHashes::new(&[SlotHash::from((100, hash))]);

        sysvars.warp_to_slot(102);

        assert_eq!(sysvars.slot_hashes.get(&100), Some(&hash));
        assert_eq!(sysvars.slot_hashes.get(&101), Some(&Hash::default()));
    }

    #[test]
    fn test_warp_to_slot_after_setting_clock() {
        let slot = 380_000_000;
        let mut sysvars = Sysvars::default();
        sysvars.clock.slot = slot;

        sysvars.warp_to_slot(slot + 1);

        assert_eq!(sysvars.slot_hashes.len(), SLOT_HASHES_MAX_ENTRIES);
        assert_eq!(
            sysvars.slot_hashes.first(),
            Some(&SlotHash::from((slot, Hash::default()))),
        );
        assert_eq!(
            sysvars.slot_hashes.last().map(|entry| entry.slot),
            Some(slot + 1 - SLOT_HASHES_MAX_ENTRIES as u64),
        );
    }

    #[test]
    #[should_panic(expected = "Cannot warp backwards from slot 200 to slot 199")]
    fn test_warp_to_slot_backwards() {
        let mut sysvars = Sysvars::default();
        sysvars.warp_to_slot(200);
        sysvars.warp_to_slot(200);
        sysvars.warp_to_slot(199);
    }

    #[test]
    fn test_stake_history() {
        let mut sysvars = Sysvars::default();
        let slots_per_epoch = sysvars.epoch_schedule.slots_per_epoch;

        assert!(sysvars.stake_history.is_empty());
        assert_eq!(sysvars.stake_history_data().len(), STAKE_HISTORY_SIZE);

        let custom_entry = StakeHistoryEntry {
            effective: 1,
            activating: 2,
            deactivating: 3,
        };
        sysvars.stake_history.add(1, custom_entry.clone());
        sysvars.warp_to_slot(slots_per_epoch * 3);
        assert_eq!(sysvars.clock.epoch, 3);
        assert_eq!(
            sysvars
                .stake_history
                .iter()
                .map(|item| (item.epoch, item.entry.clone()))
                .collect::<Vec<_>>(),
            vec![
                (2, DEFAULT_STAKE_HISTORY_ENTRY),
                (1, custom_entry),
                (0, DEFAULT_STAKE_HISTORY_ENTRY),
            ],
        );

        sysvars.warp_to_slot(slots_per_epoch * 3 + 1);
        assert_eq!(sysvars.stake_history.len(), 3);

        sysvars.warp_to_slot(slots_per_epoch * 4);
        assert_eq!(sysvars.stake_history.len(), 4);
        assert_eq!(sysvars.stake_history.first().unwrap().epoch, 3);

        sysvars.warp_to_slot(slots_per_epoch * 6);
        assert_eq!(sysvars.stake_history.len(), 6);
        assert_eq!(sysvars.stake_history.first().unwrap().epoch, 5);

        sysvars.warp_to_slot(slots_per_epoch * 1_000);
        assert_eq!(sysvars.stake_history.len(), STAKE_HISTORY_MAX_ENTRIES);
        assert_eq!(sysvars.stake_history.first().unwrap().epoch, 999);
        assert_eq!(sysvars.stake_history.last().unwrap().epoch, 488);
        assert_eq!(sysvars.stake_history_data().len(), STAKE_HISTORY_SIZE);
    }

    #[test]
    fn test_wincode_encoding_matches_bincode() {
        // Sysvars are serialized with wincode, which must produce the same
        // bytes as bincode (what the runtime and programs expect).
        let hashes = [1u8, 2, 3].map(|i| Hash::new_from_array([i; 32]));
        let recent_blockhashes = hashes
            .iter()
            .enumerate()
            .map(|(i, hash)| solana_sysvar::recent_blockhashes::IterItem(i as u64, hash, 5_000))
            .collect::<RecentBlockhashes>();
        let mut sysvars = Sysvars {
            recent_blockhashes,
            ..Default::default()
        };
        sysvars.warp_to_slot(1_000_000);
        sysvars.epoch_rewards.total_rewards = 4;
        sysvars.epoch_rewards.active = true;
        sysvars.last_restart_slot.last_restart_slot = 6;
        sysvars.stake_history.add(
            9,
            StakeHistoryEntry {
                effective: 10,
                activating: 11,
                deactivating: 12,
            },
        );

        macro_rules! check {
            ($($sysvar:expr),* $(,)?) => {$(
                assert_eq!(
                    wincode::serialize(&$sysvar).unwrap(),
                    bincode::serialize(&$sysvar).unwrap(),
                    "{}",
                    stringify!($sysvar),
                );
            )*};
        }
        check!(
            sysvars.clock,
            sysvars.epoch_rewards,
            sysvars.epoch_schedule,
            sysvars.last_restart_slot,
            sysvars.rent,
            sysvars.slot_hashes,
            sysvars.stake_history,
            sysvars.recent_blockhashes,
        );
    }

    #[test]
    fn test_to_sysvar_cache() {
        let clock = Clock {
            slot: 1,
            epoch: 2,
            leader_schedule_epoch: 3,
            ..Default::default()
        };
        let epoch_rewards = EpochRewards {
            total_rewards: 4,
            ..Default::default()
        };
        let epoch_schedule = EpochSchedule {
            slots_per_epoch: 5,
            ..Default::default()
        };
        let last_restart_slot = LastRestartSlot {
            last_restart_slot: 6,
        };
        let rent = Rent {
            lamports_per_byte: 7,
            ..Default::default()
        };
        let slot_hashes = SlotHashes::new(&[(8, Hash::default()).into()]);
        let stake_history = {
            let mut stake_history = StakeHistory::default();
            stake_history.add(9, StakeHistoryEntry::default());
            stake_history
        };

        let sysvars = Sysvars {
            clock,
            epoch_rewards,
            epoch_schedule,
            last_restart_slot,
            rent,
            slot_hashes,
            stake_history,
            recent_blockhashes: RecentBlockhashes::default(),
        };

        let sysvar_cache: SysvarCache = (&sysvars).into();
        assert_eq!(sysvar_cache.get_clock().unwrap().deref(), &sysvars.clock);
        assert_eq!(
            sysvar_cache.get_epoch_rewards().unwrap().deref(),
            &sysvars.epoch_rewards
        );
        assert_eq!(
            sysvar_cache.get_epoch_schedule().unwrap().deref(),
            &sysvars.epoch_schedule
        );
        assert_eq!(
            sysvar_cache.get_last_restart_slot().unwrap().deref(),
            &sysvars.last_restart_slot
        );
        assert_eq!(sysvar_cache.get_rent().unwrap().deref(), &sysvars.rent);
        assert_eq!(
            sysvar_cache.get_slot_hashes().unwrap().deref(),
            &sysvars.slot_hashes
        );
        // TODO: Once Agave's SysvarCache uses solana-stake-history,
        //       this can go back to a direct comparison.
        assert_eq!(
            bincode::serialize(sysvar_cache.get_stake_history().unwrap().deref()).unwrap(),
            bincode::serialize(&sysvars.stake_history).unwrap(),
        );
    }
}
