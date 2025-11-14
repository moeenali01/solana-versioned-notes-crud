use anchor_lang::prelude::*;

declare_id!("7hkbP92iRSbnqaemKJky4CXJ5E5kMvn63198LqbtMuxG");

#[program]
pub mod versioned_notes {
    use super::*;

    pub fn create_note(ctx:Context<CreateNote>, note_id: String,title: String,content: String)->Result<()> {
        let note= &mut ctx.accounts.note;
        let note_version= &mut ctx.accounts.note_version;
        let clock= Clock::get()?;

        require!(
            title.len()<=NoteAccount::MAX_TITLE_LENGTH,
            ErrorCode::TitleTooLong
        );
        
        require!(
            content.len()<=NoteAccount::MAX_CONTENT_LENGTH,
            ErrorCode::ContentTooLong
        );

        require!(
            !title.is_empty() && !content.is_empty(),
            ErrorCode::EmptyFields
        );
        
        note.authority= ctx.accounts.owner.key();
        note.title= title;
        note.content= content;
        note.version= 1;
        note.previous_version= None;
        note.is_latest= true;
        note.created_at= clock.unix_timestamp;
        note.updated_at= clock.unix_timestamp;
        note.bump= ctx.bumps.note;

        note_version.authority= ctx.accounts.owner.key();
        note_version.note_id= note_id.clone();
        note_version.latest_version= note.key();
        note_version.total_versions= 1;
        note_version.bump= ctx.bumps.note_version;

        emit!(NoteCreatedEvent {
            note_address: note.key(),
            authority: ctx.accounts.owner.key(),
            version: 1,
            timestamp: clock.unix_timestamp,
        });
        msg!("Note created with ID: {}", note_id);
        Ok(())
    }


    pub fn update_note(ctx:Context<UpdateNote>, note_id: String, title: String, content: String)->Result<()> {
        let old_note= &mut ctx.accounts.old_note;
        let new_note= &mut ctx.accounts.new_note;
        let note_version= &mut ctx.accounts.pointer;
        let clock= Clock::get()?;

        require!(
            title.len()<=NoteAccount::MAX_TITLE_LENGTH,
            ErrorCode::TitleTooLong
        );
        require!(
            content.len()<=NoteAccount::MAX_CONTENT_LENGTH,
            ErrorCode::ContentTooLong
        );
        require!(
            !title.is_empty() && !content.is_empty(),
            ErrorCode::EmptyFields
        );

        old_note.is_latest= false;

        new_note.authority= old_note.authority;
        new_note.title= title;
        new_note.content= content;
        new_note.version= old_note.version.checked_add(1).ok_or(ErrorCode::VersionOverflow)?;
        new_note.previous_version= Some(old_note.key());
        new_note.is_latest= true;
        new_note.created_at= old_note.created_at;
        new_note.updated_at= clock.unix_timestamp;
        new_note.bump= ctx.bumps.new_note;

        note_version.latest_version= new_note.key();
        note_version.total_versions= note_version.total_versions.checked_add(1).ok_or(ErrorCode::VersionOverflow)?;

        emit!(NoteUpdatedEvent {
            note_address: new_note.key(),
            authority: ctx.accounts.authority.key(),
            version: new_note.version,
            timestamp: clock.unix_timestamp,
        });
        msg!("Note updated with ID: {}", note_id);
        Ok(())

        
    }

    pub fn rollback_to_version(ctx:Context<RollbackNote>)->Result<()> {
        let target_note= &ctx.accounts.target_note;
        let current_note= &mut ctx.accounts.current_note;
        let new_note= &mut ctx.accounts.new_note;
        let pointer= &mut ctx.accounts.pointer;
        let clock= Clock::get()?;

        require!(
            target_note.version<current_note.version,
            ErrorCode::InvalidRollbackVersion
        );

        require!(
            target_note.authority==current_note.authority,
            ErrorCode::AuthorityMismatch
        );

        current_note.is_latest= false;
        new_note.authority= target_note.authority;
        new_note.title= target_note.title.clone();
        new_note.content= target_note.content.clone();
        new_note.version= target_note.version;
        new_note.previous_version= Some(current_note.key());
        new_note.is_latest= true;
        new_note.created_at= target_note.created_at;
        new_note.updated_at= clock.unix_timestamp;
        new_note.bump= ctx.bumps.new_note;


        pointer.total_versions= pointer.total_versions.checked_add(1).ok_or(ErrorCode::VersionOverflow)?;
        pointer.latest_version= new_note.key();



        // emit!(NoteRolledBackEvent {
        //     note_address: new_note.key(),
        //     authority: ctx.accounts.owner.key(),
        //     version: new_note.version,
        //     rolled_back_to: target_note.version,
        //     new_version: new_note.version,
        //     timestamp: clock.unix_timestamp,
        // });
        msg!("Note rolled back to version {}", target_note.version);
        Ok(())
    
}

    pub fn delete_note(ctx:Context<DeleteNote>)->Result<()> {
        let noteversion= &ctx.accounts.pointer;
        let clock= Clock::get()?;

        emit!(NoteDeletedEvent {
            authority: ctx.accounts.authority.key(),
            note_id: noteversion.note_id.clone(),
            timestamp: clock.unix_timestamp,
        });
        msg!("Note deleted with ID: {}", noteversion.note_id);
        Ok(())
    }
}



#[account]
#[derive(InitSpace)]
pub struct NoteAccount {
    pub authority: Pubkey,
    #[max_len(100)]
    pub title: String,
    #[max_len(1000)]
    pub content: String,
    pub version: u64,
    pub previous_version: Option<Pubkey>,
    pub is_latest: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub bump: u8,
}

impl NoteAccount {
    pub const MAX_TITLE_LENGTH: usize = 100;
    pub const MAX_CONTENT_LENGTH: usize = 1000;
}


#[account]
#[derive(InitSpace)]
pub struct NoteVersionAccount {
    pub authority: Pubkey,
    #[max_len(50)]
    pub note_id:String,
    pub latest_version: Pubkey,
    pub total_versions: u64,
    pub bump: u8,

}






#[derive(Accounts)]
#[instruction(note_id: String)]
pub struct CreateNote<'info> {
    #[account(
        init,
        payer= owner,
        space= 8 + NoteVersionAccount::INIT_SPACE,
        seeds=[b"note_version", owner.key().as_ref(), note_id.as_bytes()],
        bump,
    )]
    pub note_version: Account<'info, NoteVersionAccount>,
    #[account(
        init,
        payer= owner,
        space= 8 + NoteAccount::INIT_SPACE,
        seeds=[b"note", owner.key().as_ref(), note_id.as_bytes(), &note_version.total_versions.to_le_bytes()],
        bump,
    )]
    pub note: Account<'info, NoteAccount>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}


#[derive(Accounts)]
#[instruction(note_id: String)]
pub struct UpdateNote<'info> {
    #[account(
        mut,
        seeds = [
            b"note",
            authority.key().as_ref(),
            note_id.as_bytes(),
            &pointer.total_versions.to_le_bytes()
        ],
        bump = old_note.bump,
        has_one = authority @ ErrorCode::Unauthorized,
        constraint = old_note.is_latest == true @ ErrorCode::NotLatestVersion
        
    )]
    pub old_note: Account<'info, NoteAccount>,
    
    #[account(
        init,
        payer = authority,
        space = 8 + NoteAccount::INIT_SPACE,
        seeds = [
            b"note",
            authority.key().as_ref(),
            note_id.as_bytes(),
            &(pointer.total_versions + 1).to_le_bytes()
        ],
        bump
    )]
    pub new_note: Account<'info, NoteAccount>,
    
    #[account(
        mut,
        seeds = [
            b"pointer",
            authority.key().as_ref(),
            note_id.as_bytes()
        ],
        bump = pointer.bump,
        has_one = authority @ ErrorCode::Unauthorized
    )]
    pub pointer: Account<'info, NoteVersionAccount>,
    
    #[account(mut)]
    pub authority: Signer<'info>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(note_id: String, target_version: u64)]
pub struct RollbackNote<'info> {
    #[account(
        mut,
        seeds = [
            b"note",
            authority.key().as_ref(),
            note_id.as_bytes(),
            &target_note.version.to_le_bytes()
        ],
        bump = target_note.bump,
        has_one = authority @ ErrorCode::Unauthorized
    )]
    pub target_note: Account<'info, NoteAccount>,

    #[account(
        mut,
        seeds = [
            b"note_version",
            authority.key().as_ref(),
            note_id.as_bytes()
        ],
        bump = pointer.bump,
        has_one = authority @ ErrorCode::Unauthorized
    )]
    pub pointer: Account<'info, NoteVersionAccount>,

    #[account(
        mut,
        seeds = [
            b"note",
            authority.key().as_ref(),
            note_id.as_bytes(),
            &pointer.total_versions.to_le_bytes()
        ],
        bump = current_note.bump,
        has_one = authority @ ErrorCode::Unauthorized,
        constraint = current_note.is_latest == true @ ErrorCode::NotLatestVersion
    )]
    pub current_note: Account<'info, NoteAccount>,

    #[account(
        init,
        payer = authority,
        space = 8 + NoteAccount::INIT_SPACE,
        seeds = [
            b"note",
            authority.key().as_ref(),
            note_id.as_bytes(),
            &(pointer.total_versions + 1).to_le_bytes()
        ],
        bump
    )]
    pub new_note: Account<'info, NoteAccount>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(note_id: String)]
pub struct DeleteNote<'info> {
    #[account(
        mut,
        close = authority,
        seeds = [
            b"pointer",
            authority.key().as_ref(),
            note_id.as_bytes()    
        ],
        bump = pointer.bump,
        has_one = authority @ ErrorCode::Unauthorized
    )]
    pub pointer: Account<'info, NoteVersionAccount>,
    #[account(mut)]
    pub authority: Signer<'info>,
}

// ============================================================================
// Events
// ============================================================================

#[event]
pub struct NoteCreatedEvent {
    pub note_address: Pubkey,
    pub authority: Pubkey,
    pub version: u64,
    pub timestamp: i64,
}

#[event]
pub struct NoteUpdatedEvent {
    pub note_address: Pubkey,
    pub authority: Pubkey,
    pub version: u64,
    pub timestamp: i64,
}

#[event]
pub struct NoteRolledBackEvent {
    pub note_address: Pubkey,
    pub authority: Pubkey,
    pub rolled_back_to: u64,
    pub new_version: u64,
    pub timestamp: i64,
}

#[event]
pub struct NoteDeletedEvent {
    pub authority: Pubkey,
    pub note_id: String,
    pub timestamp: i64,
}

#[event]
pub struct VersionClosedEvent {
    pub note_address: Pubkey,
    pub version: u64,
    pub timestamp: i64,
}

// ============================================================================
// Error Codes
// ============================================================================

#[error_code]
pub enum ErrorCode {
    #[msg("Unauthorized: You are not the authority of this note")]
    Unauthorized,
    
    #[msg("This is not the latest version of the note")]
    NotLatestVersion,
    
    #[msg("Invalid rollback version: Target version must be older than current")]
    InvalidRollbackVersion,
    
    #[msg("Title exceeds maximum length of 100 characters")]
    TitleTooLong,
    
    #[msg("Content exceeds maximum length of 1000 characters")]
    ContentTooLong,
    
    #[msg("Note ID exceeds maximum length of 50 characters")]
    NoteIdTooLong,
    
    #[msg("Title and content cannot be empty")]
    EmptyFields,
    
    #[msg("Version number overflow")]
    VersionOverflow,
    
    #[msg("Cannot close the latest version of a note")]
    CannotCloseLatestVersion,
    
    #[msg("Authority mismatch between versions")]
    AuthorityMismatch,
}
