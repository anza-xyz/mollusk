use {
    crate::{
        error::{expect_owner, AccountError},
        lamports::Lamports,
    },
    solana_account::Account,
    solana_pubkey::Pubkey,
    solana_rent::Rent,
};

/// A System account.
pub struct System {
    address: Pubkey,
    data: Vec<u8>,
    lamports: Lamports,
}

impl System {
    /// A System account at `address`, holding no lamports and no data.
    pub fn new(address: Pubkey) -> Self {
        Self {
            address,
            lamports: Lamports::Exactly(0),
            data: Vec::new(),
        }
    }

    /// Resize the data to `space` bytes, truncating it or extending it with
    /// zeroes.
    pub fn space(mut self, space: usize) -> Self {
        self.data.resize(space, 0);
        self
    }

    pub fn data(mut self, data: Vec<u8>) -> Self {
        self.data = data;
        self
    }

    pub fn lamports(mut self, lamports: u64) -> Self {
        self.lamports = Lamports::Exactly(lamports);
        self
    }

    pub fn rent_exempt(self) -> Self {
        self.rent_exempt_with(&Rent::default())
    }

    pub fn rent_exempt_with(mut self, rent: &Rent) -> Self {
        self.lamports = Lamports::RentExempt(rent.clone());
        self
    }
}

impl From<System> for (Pubkey, Account) {
    fn from(
        System {
            address,
            data,
            lamports,
        }: System,
    ) -> Self {
        let mut account = Account::new(
            lamports.resolve(data.len()),
            data.len(),
            &solana_sdk_ids::system_program::id(),
        );
        account.data = data;
        (address, account)
    }
}

impl TryFrom<(Pubkey, Account)> for System {
    type Error = AccountError;

    fn try_from((address, account): (Pubkey, Account)) -> Result<Self, Self::Error> {
        expect_owner(&account, solana_sdk_ids::system_program::id())?;

        Ok(Self {
            address,
            data: account.data,
            lamports: Lamports::Exactly(account.lamports),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_trip_preserves_data() {
        // A nonce account is system-owned and carries its state in 80 bytes
        // of data, so a round trip must not zero it out.
        let address = Pubkey::new_unique();
        let data: Vec<u8> = (0..80u8).collect();
        let account = Account {
            lamports: 1_447_680,
            data,
            owner: solana_sdk_ids::system_program::id(),
            executable: false,
            rent_epoch: 0,
        };

        let round_tripped =
            <(Pubkey, Account)>::from(System::try_from((address, account.clone())).unwrap());

        assert_eq!(round_tripped, (address, account));
    }
}
