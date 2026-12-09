#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Created,
    Active,
    Suspended,
    Archived,
    Deleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Attached,
    Detached,
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCreationMode {
    Fresh,
    Resume,
    Fork,
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSessionTransition {
    pub from: SessionState,
    pub to: SessionState,
}

impl SessionState {
    pub const fn permits_new_work(self) -> bool {
        matches!(self, Self::Active)
    }
    pub const fn transition(self, next: Self) -> Result<Self, InvalidSessionTransition> {
        use SessionState::*;
        if matches!(
            (self, next),
            (Created, Active | Deleted)
                | (Active, Suspended | Archived | Deleted)
                | (Suspended, Active | Archived | Deleted)
                | (Archived, Active | Deleted)
        ) {
            Ok(next)
        } else {
            Err(InvalidSessionTransition {
                from: self,
                to: next,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SessionState::*;
    #[test]
    fn session_lifecycle() {
        assert_eq!(Created.transition(Active), Ok(Active));
        assert_eq!(Active.transition(Suspended), Ok(Suspended));
        assert_eq!(Suspended.transition(Active), Ok(Active));
        assert_eq!(Active.transition(Archived), Ok(Archived));
        assert_eq!(Archived.transition(Deleted), Ok(Deleted));
    }
    #[test]
    fn only_active_state_permits_work() {
        for state in [Created, Active, Suspended, Archived, Deleted] {
            assert_eq!(state.permits_new_work(), state == Active);
        }
    }
    #[test]
    fn deleted_session_cannot_be_reactivated() {
        for state in [Created, Active, Suspended, Archived, Deleted] {
            assert!(Deleted.transition(state).is_err());
        }
    }
}
