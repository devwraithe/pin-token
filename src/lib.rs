use borsh::BorshDeserialize;
use pinocchio::{
    ProgramResult,
    account_info::AccountInfo,
    entrypoint,
    program_error::ProgramError,
    pubkey::Pubkey,
    sysvars::{Sysvar, rent::Rent},
};
use pinocchio_system::instructions::CreateAccount;
use pinocchio_token::{instructions::InitializeMint2, state::Mint};

// Error codes as constants
const ERROR_NOT_ENNOUGH_ACCOUNTS: u64 = 1;
const ERROR_INVALID_INSTRUCTION_DATA: u64 = 2;

/// [4 (extension discriminator) + 32 (update_authority) + 32 (metadata)]
const METADATA_POINTER_SIZE: usize = 4 + 32 + 32;
/// [4 (extension discriminator) + 32 (update_authority) + 32 (mint) + 4 (size of name ) + 4 (size of symbol) + 4 (size of uri) + 4 (size of additional_metadata)]
const METADATA_EXTENSION_BASE_SIZE: usize = 4 + 32 + 32 + 4 + 4 + 4 + 4;
/// Padding used so that Mint and Account extensions start at the same index
const EXTENSIONS_PADDING_AND_OFFSET: usize = 84;

entrypoint!(process_instruction);

pub fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8], // raw bytes
) -> ProgramResult {
    let [
        mint_account,
        mint_authority,
        payer,
        token_program,
        _system_program,
    ] = accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    let args = CreateTokenArgs::try_from_slice(instruction_data)
        .map_err(|_| ProgramError::InvalidInstructionData)?;

    let extension_size = METADATA_POINTER_SIZE
        + METADATA_EXTENSION_BASE_SIZE
        + args.name.len()
        + args.symbol.len()
        + args.uri.len();

    let total_mint_size = Mint::LEN + EXTENSIONS_PADDING_AND_OFFSET + extension_size;

    let rent = Rent::get()?;

    // Create the account for the Mint
    CreateAccount {
        from: payer,
        to: mint_account,
        owner: token_program.key(),
        lamports: rent.minimum_balance(Mint::LEN),
        space: Mint::LEN as u64,
    }
    .invoke()?;

    // Initialize MetadataPointer extension pointing to the Mint account
    InitializeMetadataPointer {
        mint: mint_account,
        authority: Some(*payer.key()),
        metadata_address: Some(*mint_account.key()),
    }
    .invoke()?;

    // Now initialize that account as a Token2022 Mint
    InitializeMint2 {
        mint: mint_account,
        decimals: args.decimals,
        mint_authority: mint_authority.key(),
        freeze_authority: None,
    }
    .invoke(TokenProgramVariant::Token2022)?;

    // Set the metadata within the Mint account
    InitializeTokenMetadata {
        metadata: mint_account,
        update_authority: payer,
        mint: mint_account,
        mint_authority: payer,
        name: &args.name,
        symbol: &args.symbol,
        urri: &args.uri,
    }
    .invoke()?;

    Ok(())
}

#[derive(BorshDeserialize, Debug)]
pub struct CreateTokenArgs {
    pub name: String,
    pub symbol: String,
    pub uri: String,
    pub decimals: u8,
}
